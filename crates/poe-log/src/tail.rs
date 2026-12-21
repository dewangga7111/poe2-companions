use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

/// Follows a growing log file and returns complete new lines.
///
/// The file is reopened on every [`Tailer::poll`], so the game can keep writing and
/// the log can be deleted or truncated without breaking the tailer.
#[derive(Debug)]
pub struct Tailer {
    path: PathBuf,
    offset: u64,
    /// Bytes after the last newline, kept until the line is complete.
    partial: Vec<u8>,
    /// Started mid-file: drop everything up to the first newline.
    skip_to_newline: bool,
}

impl Tailer {
    /// Start at the current end of the file: only lines written from now on.
    /// A missing file is fine; it is read from the start once it appears.
    pub fn from_end(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let offset = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        Self {
            path,
            offset,
            partial: Vec::new(),
            skip_to_newline: false,
        }
    }

    /// Start at the beginning: replay the whole file.
    pub fn from_start(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            offset: 0,
            partial: Vec::new(),
            skip_to_newline: false,
        }
    }

    /// Start `max_bytes` before the end, so the first [`Tailer::poll`] returns recent
    /// history (whole lines only). Used to restore state without reading a huge log.
    pub fn with_backlog(path: impl Into<PathBuf>, max_bytes: u64) -> Self {
        let path = path.into();
        let len = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let offset = len.saturating_sub(max_bytes);
        Self {
            path,
            offset,
            partial: Vec::new(),
            skip_to_newline: offset > 0,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Byte position read up to (including an unfinished last line).
    pub fn offset(&self) -> u64 {
        self.offset
    }

    /// Read lines added since the last call. Line endings are stripped.
    pub fn poll(&mut self) -> io::Result<Vec<String>> {
        let mut file = match File::open(&self.path) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e),
        };
        let len = file.metadata()?.len();
        if len < self.offset {
            // truncated or replaced: start over
            self.offset = 0;
            self.partial.clear();
            self.skip_to_newline = false;
        }
        if len == self.offset {
            return Ok(Vec::new());
        }

        file.seek(SeekFrom::Start(self.offset))?;
        let mut buf = Vec::with_capacity((len - self.offset) as usize);
        let read = file.read_to_end(&mut buf)?;
        self.offset += read as u64;
        self.partial.extend_from_slice(&buf);
        if self.skip_to_newline {
            let Some(first_newline) = self.partial.iter().position(|&b| b == b'\n') else {
                self.partial.clear();
                return Ok(Vec::new());
            };
            self.partial.drain(..=first_newline);
            self.skip_to_newline = false;
        }

        let Some(last_newline) = self.partial.iter().rposition(|&b| b == b'\n') else {
            return Ok(Vec::new());
        };
        let rest = self.partial.split_off(last_newline + 1);
        let complete = std::mem::replace(&mut self.partial, rest);

        Ok(complete
            .split(|&b| b == b'\n')
            .map(|l| String::from_utf8_lossy(l.strip_suffix(b"\r").unwrap_or(l)).into_owned())
            .filter(|l| !l.is_empty())
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, io::Write};

    fn temp_file(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("poe-log-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        let _ = fs::remove_file(&path);
        path
    }

    fn append(path: &Path, text: &str) {
        let mut f = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .unwrap();
        f.write_all(text.as_bytes()).unwrap();
    }

    #[test]
    fn from_end_skips_existing_lines() {
        let path = temp_file("end.txt");
        append(&path, "old 1\nold 2\n");
        let mut t = Tailer::from_end(&path);
        assert!(t.poll().unwrap().is_empty());
        append(&path, "new 1\r\nnew 2\n");
        assert_eq!(t.poll().unwrap(), ["new 1", "new 2"]);
        assert!(t.poll().unwrap().is_empty());
    }

    #[test]
    fn from_start_replays_file() {
        let path = temp_file("start.txt");
        append(&path, "a\nb\n");
        let mut t = Tailer::from_start(&path);
        assert_eq!(t.poll().unwrap(), ["a", "b"]);
    }

    #[test]
    fn backlog_returns_only_whole_recent_lines() {
        let path = temp_file("backlog.txt");
        append(&path, "aaaa\nbbbb\ncccc\n");
        // 7 bytes before the end lands inside "bbbb": that partial line is dropped
        let mut t = Tailer::with_backlog(&path, 7);
        assert_eq!(t.poll().unwrap(), ["cccc"]);
        append(&path, "dddd\n");
        assert_eq!(t.poll().unwrap(), ["dddd"]);

        let mut whole = Tailer::with_backlog(&path, 1_000);
        assert_eq!(whole.poll().unwrap(), ["aaaa", "bbbb", "cccc", "dddd"]);
    }

    #[test]
    fn holds_partial_line_until_complete() {
        let path = temp_file("partial.txt");
        let mut t = Tailer::from_start(&path);
        append(&path, "first\nsec");
        assert_eq!(t.poll().unwrap(), ["first"]);
        append(&path, "ond\n");
        assert_eq!(t.poll().unwrap(), ["second"]);
    }

    #[test]
    fn restarts_after_truncation() {
        let path = temp_file("trunc.txt");
        append(&path, "line one is long\n");
        let mut t = Tailer::from_start(&path);
        assert_eq!(t.poll().unwrap().len(), 1);
        fs::write(&path, "fresh\n").unwrap();
        assert_eq!(t.poll().unwrap(), ["fresh"]);
    }

    #[test]
    fn missing_file_is_not_an_error() {
        let path = temp_file("missing.txt");
        let mut t = Tailer::from_end(&path);
        assert!(t.poll().unwrap().is_empty());
        append(&path, "appeared\n");
        assert_eq!(t.poll().unwrap(), ["appeared"]);
    }

    #[test]
    fn invalid_utf8_is_replaced_not_fatal() {
        let path = temp_file("bytes.txt");
        fs::write(&path, b"ok \xff\n").unwrap();
        let mut t = Tailer::from_start(&path);
        assert_eq!(t.poll().unwrap(), ["ok \u{fffd}"]);
    }
}
