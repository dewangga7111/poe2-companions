//! Decide where the main window opens.
//!
//! Pure logic, no Tauri types, so it can be unit tested. Rules:
//! 1. A saved window rect is reused if its center is still on a connected monitor
//!    (and, when a start monitor is set, on that monitor).
//! 2. Otherwise the window is centered on the start monitor chosen in settings.
//! 3. With no choice, it goes to the largest non-primary monitor, so it stays off
//!    the screen the game usually runs on. Single-monitor setups use the primary.

use serde::{Deserialize, Serialize};

/// Default window size in logical pixels.
pub const DEFAULT_SIZE: (f64, f64) = (1200.0, 800.0);
/// The default window never covers more than this share of a monitor.
const MAX_SHARE: f64 = 0.9;

/// Rectangle in physical pixels, in virtual-desktop coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    fn center(&self) -> (i64, i64) {
        (
            i64::from(self.x) + i64::from(self.width) / 2,
            i64::from(self.y) + i64::from(self.height) / 2,
        )
    }

    fn contains(&self, (px, py): (i64, i64)) -> bool {
        let (x, y) = (i64::from(self.x), i64::from(self.y));
        px >= x && py >= y && px < x + i64::from(self.width) && py < y + i64::from(self.height)
    }

    fn area(&self) -> u64 {
        u64::from(self.width) * u64::from(self.height)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MonitorInfo {
    pub name: String,
    /// Full monitor bounds in physical pixels.
    pub rect: Rect,
    pub scale: f64,
    pub primary: bool,
}

/// Where to put the window: outer position and inner size, physical pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Placement {
    pub monitor: String,
    pub scale: f64,
    pub rect: Rect,
}

impl Placement {
    /// Position and size in logical pixels of the target monitor, for the window builder.
    pub fn logical(&self) -> (f64, f64, f64, f64) {
        let s = self.scale;
        (
            f64::from(self.rect.x) / s,
            f64::from(self.rect.y) / s,
            f64::from(self.rect.width) / s,
            f64::from(self.rect.height) / s,
        )
    }
}

pub fn choose(
    monitors: &[MonitorInfo],
    start_monitor: Option<&str>,
    last: Option<&Rect>,
) -> Option<Placement> {
    let preferred = start_monitor.and_then(|name| monitors.iter().find(|m| m.name == name));

    if let Some(last) = last
        && let Some(m) = monitors.iter().find(|m| m.rect.contains(last.center()))
        && preferred.is_none_or(|p| p.name == m.name)
    {
        return Some(Placement {
            monitor: m.name.clone(),
            scale: m.scale,
            rect: *last,
        });
    }

    let target = preferred.or_else(|| default_monitor(monitors))?;
    Some(centered_on(target))
}

/// Largest non-primary monitor, else the primary, else whatever exists.
pub fn default_monitor(monitors: &[MonitorInfo]) -> Option<&MonitorInfo> {
    monitors
        .iter()
        .filter(|m| !m.primary)
        .max_by_key(|m| m.rect.area())
        .or_else(|| monitors.iter().find(|m| m.primary))
        .or_else(|| monitors.first())
}

/// Default-size window centered on a monitor, shrunk to fit small screens.
pub fn centered_on(m: &MonitorInfo) -> Placement {
    let max_w = f64::from(m.rect.width) * MAX_SHARE;
    let max_h = f64::from(m.rect.height) * MAX_SHARE;
    let width = (DEFAULT_SIZE.0 * m.scale).min(max_w).round() as u32;
    let height = (DEFAULT_SIZE.1 * m.scale).min(max_h).round() as u32;
    let x = m.rect.x + ((m.rect.width - width) / 2) as i32;
    let y = m.rect.y + ((m.rect.height - height) / 2) as i32;
    Placement {
        monitor: m.name.clone(),
        scale: m.scale,
        rect: Rect {
            x,
            y,
            width,
            height,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mon(name: &str, x: i32, w: u32, h: u32, scale: f64, primary: bool) -> MonitorInfo {
        MonitorInfo {
            name: name.into(),
            rect: Rect {
                x,
                y: 0,
                width: w,
                height: h,
            },
            scale,
            primary,
        }
    }

    /// Same layout as the developer's desk: big primary, two smaller screens to the left.
    fn three() -> Vec<MonitorInfo> {
        vec![
            mon("DISPLAY1", 0, 2560, 1440, 1.0, true),
            mon("DISPLAY2", -3840, 1280, 720, 1.0, false),
            mon("DISPLAY3", -1920, 1920, 1080, 1.0, false),
        ]
    }

    #[test]
    fn defaults_to_largest_secondary_monitor() {
        let p = choose(&three(), None, None).unwrap();
        assert_eq!(p.monitor, "DISPLAY3");
        assert_eq!(
            p.rect,
            Rect {
                x: -1920 + 360,
                y: 140,
                width: 1200,
                height: 800
            }
        );
    }

    #[test]
    fn single_monitor_uses_primary() {
        let p = choose(&[mon("DISPLAY1", 0, 2560, 1440, 1.0, true)], None, None).unwrap();
        assert_eq!(p.monitor, "DISPLAY1");
    }

    #[test]
    fn no_monitors_gives_none() {
        assert_eq!(choose(&[], None, None), None);
    }

    #[test]
    fn start_monitor_setting_wins_over_default() {
        let p = choose(&three(), Some("DISPLAY2"), None).unwrap();
        assert_eq!(p.monitor, "DISPLAY2");
    }

    #[test]
    fn unknown_start_monitor_falls_back_to_default() {
        let p = choose(&three(), Some("UNPLUGGED"), None).unwrap();
        assert_eq!(p.monitor, "DISPLAY3");
    }

    #[test]
    fn restores_last_rect_when_still_on_screen() {
        let last = Rect {
            x: -3800,
            y: 20,
            width: 1000,
            height: 600,
        };
        let p = choose(&three(), None, Some(&last)).unwrap();
        assert_eq!(p.monitor, "DISPLAY2");
        assert_eq!(p.rect, last);
    }

    #[test]
    fn ignores_last_rect_on_disconnected_monitor() {
        let last = Rect {
            x: 5000,
            y: 0,
            width: 1000,
            height: 600,
        };
        let p = choose(&three(), None, Some(&last)).unwrap();
        assert_eq!(p.monitor, "DISPLAY3");
    }

    #[test]
    fn last_rect_on_other_monitor_than_start_monitor_is_ignored() {
        let on_primary = Rect {
            x: 100,
            y: 100,
            width: 1200,
            height: 800,
        };
        let p = choose(&three(), Some("DISPLAY3"), Some(&on_primary)).unwrap();
        assert_eq!(p.monitor, "DISPLAY3");
        assert_ne!(p.rect, on_primary);
    }

    #[test]
    fn shrinks_to_fit_small_monitor() {
        let small = mon("SMALL", 0, 1280, 720, 1.0, false);
        let p = centered_on(&small);
        assert_eq!((p.rect.width, p.rect.height), (1152, 648));
    }

    #[test]
    fn scales_size_and_converts_back_to_logical() {
        let hidpi = mon("HIDPI", 0, 3840, 2160, 1.5, false);
        let p = centered_on(&hidpi);
        assert_eq!((p.rect.width, p.rect.height), (1800, 1200));
        let (x, y, w, h) = p.logical();
        assert_eq!((w, h), DEFAULT_SIZE);
        assert_eq!((x, y), (680.0, 320.0));
    }
}
