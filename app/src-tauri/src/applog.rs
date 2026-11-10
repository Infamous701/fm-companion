//! A small log of what the app itself does: start, a window being asked to close, exit, panics.
//! If the app ever closes unexpectedly, the last lines of this file say why (`app.log` in the app's
//! data folder; the path is shown in the app's summary screen).

use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// Above this size the file is started afresh when the app starts.
const MAX_BYTES: u64 = 256 * 1024;

#[derive(Debug, Clone)]
pub struct AppLog {
    path: PathBuf,
}

/// `yyyy-mm-dd hh:mm:ss` (UTC) for a Unix time in seconds.
pub fn format_utc(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // days since 1970-01-01 -> civil date (Howard Hinnant's algorithm)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}", rem / 3_600, rem % 3_600 / 60, rem % 60)
}

impl AppLog {
    /// A log in `dir` (created if needed). A file that has grown past the limit is started again.
    pub fn open(dir: &std::path::Path) -> AppLog {
        let _ = std::fs::create_dir_all(dir);
        let path = dir.join("app.log");
        if std::fs::metadata(&path).is_ok_and(|m| m.len() > MAX_BYTES) {
            let _ = std::fs::remove_file(&path);
        }
        AppLog { path }
    }

    pub fn path(&self) -> &std::path::Path {
        &self.path
    }

    /// Appends one line, stamped with the UTC time. Never fails the caller: a log that cannot be
    /// written is not a reason to stop the app.
    pub fn line(&self, msg: &str) {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let text = format!("{} UTC  {}\n", format_utc(now), msg.replace('\n', " | "));
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&self.path) {
            let _ = f.write_all(text.as_bytes());
        }
    }

    /// Logs panics (the message and where) before the default handler runs.
    pub fn log_panics(&self) {
        let log = self.clone();
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            log.line(&format!("PANIC: {info}"));
            previous(info);
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unix_time_formats_as_utc() {
        assert_eq!(format_utc(0), "1970-01-01 00:00:00");
        assert_eq!(format_utc(951_782_400), "2000-02-29 00:00:00"); // a leap day
        assert_eq!(format_utc(1_000_000_000), "2001-09-09 01:46:40");
        assert_eq!(format_utc(1_700_000_000), "2023-11-14 22:13:20");
        assert_eq!(format_utc(4_102_444_799), "2099-12-31 23:59:59");
    }

    #[test]
    fn lines_are_appended_with_a_timestamp_and_stay_on_one_line() {
        let d = std::env::temp_dir().join(format!("fm-applog-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let log = AppLog::open(&d);
        log.line("first");
        log.line("two\nlines");
        let text = std::fs::read_to_string(log.path()).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].ends_with("UTC  first"), "{}", lines[0]);
        assert!(lines[1].ends_with("two | lines"));
        assert_eq!(lines[0].len(), "2026-01-01 00:00:00 UTC  first".len());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn an_oversized_log_is_started_again() {
        let d = std::env::temp_dir().join(format!("fm-applog-big-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("app.log"), vec![b'x'; (MAX_BYTES + 1) as usize]).unwrap();
        let log = AppLog::open(&d);
        log.line("fresh");
        let text = std::fs::read_to_string(log.path()).unwrap();
        assert_eq!(text.lines().count(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn writing_to_an_unwritable_place_does_not_panic() {
        let log = AppLog { path: PathBuf::from("Z:\\no\\such\\folder\\app.log") };
        log.line("nowhere");
    }
}
