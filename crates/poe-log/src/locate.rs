//! Find `Client.txt` for standalone and Steam installs of Path of Exile 2.

use std::path::{Path, PathBuf};

const GAME_DIR: &str = "Path of Exile 2";

/// `<game dir>/logs/Client.txt`, joined per component so separators stay native.
fn log_in(game_dir: PathBuf) -> PathBuf {
    game_dir.join("logs").join("Client.txt")
}

/// Steam library roots listed in `steamapps/libraryfolders.vdf`.
///
/// The file has lines such as `"path"  "F:\\SteamLibrary"`.
pub fn steam_libraries(vdf: &str) -> Vec<PathBuf> {
    vdf.lines()
        .filter_map(|line| {
            let rest = line.trim().strip_prefix("\"path\"")?.trim();
            let value = rest.strip_prefix('"')?.strip_suffix('"')?;
            Some(PathBuf::from(value.replace("\\\\", "\\")))
        })
        .collect()
}

/// Every place the log may be, given the Program Files folders and the Steam root.
pub fn candidates_in(program_files: &[PathBuf], steam_root: Option<&Path>) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = program_files
        .iter()
        .map(|pf| log_in(pf.join("Grinding Gear Games").join(GAME_DIR)))
        .collect();

    if let Some(steam) = steam_root {
        let mut libraries = vec![steam.to_path_buf()];
        if let Ok(vdf) = std::fs::read_to_string(steam.join("steamapps").join("libraryfolders.vdf"))
        {
            libraries.extend(steam_libraries(&vdf));
        }
        for lib in libraries {
            let path = log_in(lib.join("steamapps").join("common").join(GAME_DIR));
            if !out.contains(&path) {
                out.push(path);
            }
        }
    }
    out
}

/// Candidate paths on this machine.
pub fn candidates() -> Vec<PathBuf> {
    let program_files: Vec<PathBuf> = ["ProgramFiles(x86)", "ProgramFiles"]
        .iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .collect();
    let steam_root =
        std::env::var_os("ProgramFiles(x86)").map(|pf| PathBuf::from(pf).join("Steam"));
    candidates_in(&program_files, steam_root.as_deref())
}

/// The existing log written most recently, if any.
pub fn find() -> Option<PathBuf> {
    newest_existing(candidates())
}

fn newest_existing(paths: Vec<PathBuf>) -> Option<PathBuf> {
    paths
        .into_iter()
        .filter_map(|p| {
            let modified = std::fs::metadata(&p).and_then(|m| m.modified()).ok()?;
            Some((modified, p))
        })
        .max_by_key(|(modified, _)| *modified)
        .map(|(_, p)| p)
}

#[cfg(test)]
mod tests {
    use super::*;

    const VDF: &str = r#""libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
		"label"		""
		"apps"
		{
			"228980"		"0"
		}
	}
	"1"
	{
		"path"		"F:\\SteamLibrary"
	}
}"#;

    #[test]
    fn parses_steam_library_folders() {
        assert_eq!(
            steam_libraries(VDF),
            [
                PathBuf::from(r"C:\Program Files (x86)\Steam"),
                PathBuf::from(r"F:\SteamLibrary"),
            ]
        );
    }

    #[test]
    fn candidates_cover_standalone_and_steam() {
        let dir = std::env::temp_dir().join(format!("poe-log-locate-{}", std::process::id()));
        let steam = dir.join("Steam");
        std::fs::create_dir_all(steam.join("steamapps")).unwrap();
        std::fs::write(
            steam.join("steamapps/libraryfolders.vdf"),
            "\"path\"\t\t\"G:\\\\Games\"\n",
        )
        .unwrap();

        let got = candidates_in(&[PathBuf::from("PF")], Some(&steam));
        let under = |root: PathBuf, parts: &[&str]| parts.iter().fold(root, |p, c| p.join(c));
        let steam_log = [
            "steamapps",
            "common",
            "Path of Exile 2",
            "logs",
            "Client.txt",
        ];
        assert_eq!(
            got,
            [
                under(
                    PathBuf::from("PF"),
                    &[
                        "Grinding Gear Games",
                        "Path of Exile 2",
                        "logs",
                        "Client.txt"
                    ]
                ),
                under(steam.clone(), &steam_log),
                under(PathBuf::from(r"G:\Games"), &steam_log),
            ]
        );
    }

    #[test]
    fn newest_existing_ignores_missing() {
        let dir = std::env::temp_dir().join(format!("poe-log-newest-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let real = dir.join("Client.txt");
        std::fs::write(&real, "x").unwrap();
        assert_eq!(
            newest_existing(vec![dir.join("nope.txt"), real.clone()]),
            Some(real)
        );
        assert_eq!(newest_existing(vec![dir.join("nope.txt")]), None);
    }
}
