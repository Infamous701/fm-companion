//! "Copy diagnostics" and "Report a bug": a short plain-text report for a bug report (the app's version, the game's
//! version and how well the layout matched it, the database, the latest scan, the last lines of `app.log`), with what
//! could identify the person left out: their Windows user name and home folder, and the save's name.
//! Nothing is sent anywhere; the report is copied, and the person pastes it into the bug form themselves.

use fm_store::DbSummary;
use serde::Serialize;
use ts_rs::TS;

/// How many of the log's last lines go in the report.
pub const LOG_LINES: usize = 60;

/// The only address the app opens a browser at: the project's issues.
pub const ISSUES_URL: &str = "https://github.com/Infamous701/fm-companion/issues/";

#[derive(Debug, Clone, Serialize, TS)]
pub struct Diagnostics {
    /// The report, ready to paste.
    pub text: String,
    pub app_version: String,
    /// The game and its version as the latest scan read them ("FM27 27.1.1.0"); `None` before any scan.
    pub game_version: Option<String>,
}

/// Who to leave out of the report: the home folder (`C:\Users\name`) and the user name, each matched without regard
/// to case (Windows paths are not case-sensitive).
#[derive(Debug, Clone, Default)]
pub struct Private {
    pub home: Option<String>,
    pub user: Option<String>,
}

impl Private {
    pub fn from_env() -> Private {
        let keep = |v: Option<String>| v.filter(|s| s.trim().len() >= 2);
        Private { home: keep(std::env::var("USERPROFILE").ok()), user: keep(std::env::var("USERNAME").ok()) }
    }
}

/// Replaces every `needle` in `text` with `with`, ignoring case (ASCII and Unicode simple lowercase).
fn replace_ci(text: &str, needle: &str, with: &str) -> String {
    if needle.is_empty() {
        return text.to_string();
    }
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let needle: Vec<char> = needle.chars().flat_map(char::to_lowercase).collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let mut j = 0;
        let mut k = i;
        while j < needle.len() && k < chars.len() {
            let c: Vec<char> = chars[k].1.to_lowercase().collect();
            if c.len() != 1 || c[0] != needle[j] {
                break;
            }
            j += 1;
            k += 1;
        }
        if j == needle.len() {
            out.push_str(with);
            i = k;
        } else {
            out.push(chars[i].1);
            i += 1;
        }
    }
    out
}

/// One line with the person left out: the home folder becomes `%USERPROFILE%`, the user name `<user>`, and the
/// save's name (the scan's `save` line) `<save>`.
pub fn sanitize_line(line: &str, private: &Private) -> String {
    let mut s = line.to_string();
    if let Some(home) = &private.home {
        s = replace_ci(&s, home, "%USERPROFILE%");
    }
    if let Some(user) = &private.user {
        s = replace_ci(&s, user, "<user>");
    }
    // "scan: save         <save name> (<club>)": the save's name is the person's own
    if let Some(at) = s.find("scan: save ") {
        s.truncate(at + "scan: save ".len());
        s.push_str("<save>");
    }
    s
}

/// The last `n` lines of a log, each with the person left out.
pub fn log_tail(log: &str, n: usize, private: &Private) -> Vec<String> {
    let lines: Vec<&str> = log.lines().collect();
    lines[lines.len().saturating_sub(n)..].iter().map(|l| sanitize_line(l, private)).collect()
}

/// The report. `summary` is `Err` when the database could not be opened (its reason goes in the report, sanitized).
pub fn report(
    app_version: &str,
    summary: Result<&DbSummary, &str>,
    db_size_mb: Option<f64>,
    log: &str,
    private: &Private,
) -> Diagnostics {
    let mut t = String::new();
    let mut line = |s: String| {
        t.push_str(&s);
        t.push('\n');
    };
    line(format!("FM Companion {app_version} ({} {})", std::env::consts::OS, std::env::consts::ARCH));
    let mut game_version = None;
    match summary {
        Err(why) => line(format!("Database: not opened: {}", sanitize_line(why, private))),
        Ok(s) => {
            match &s.latest_scan {
                None => line("Game: no scan yet".into()),
                Some(scan) => {
                    let v = format!("{} {}", scan.game, scan.game_version);
                    line(format!(
                        "Game: {v}, layout {} ({})",
                        scan.layout_id,
                        if scan.layout_verified { "exact match" } else { "nearest match, not checked with this version" }
                    ));
                    line(format!(
                        "Latest scan: {} UTC, in-game date {}, took {}",
                        scan.scanned_at,
                        scan.game_date.as_deref().unwrap_or("not read"),
                        scan.duration_ms.map(|ms| format!("{:.1}s", ms as f64 / 1000.0)).unwrap_or_else(|| "?".into())
                    ));
                    if scan.warnings.is_empty() {
                        line("Scan warnings: none".into());
                    } else {
                        line("Scan warnings:".into());
                        for w in &scan.warnings {
                            line(format!("  - {}", sanitize_line(w, private)));
                        }
                    }
                    game_version = Some(v);
                }
            }
            line(format!(
                "Database: schema version {}, {} scans, {} players, {} staff, {} clubs{}",
                s.schema_version,
                s.scans,
                s.players,
                s.staff,
                s.clubs,
                db_size_mb.map(|mb| format!(", {mb:.0} MB")).unwrap_or_default()
            ));
        }
    }
    let tail = log_tail(log, LOG_LINES, private);
    line(String::new());
    line(format!("Last {} lines of app.log:", tail.len()));
    for l in tail {
        line(l);
    }
    Diagnostics { text: t, app_version: app_version.to_string(), game_version }
}

/// True for an address the app may open in the browser: the project's issues, over https, with nothing that a shell
/// could read as more than one argument.
pub fn may_open(url: &str) -> bool {
    url.starts_with(ISSUES_URL) && !url.chars().any(|c| c.is_whitespace() || c == '"' || c.is_control())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn private() -> Private {
        Private { home: Some(r"C:\Users\Manu".into()), user: Some("Manu".into()) }
    }

    #[test]
    fn the_home_folder_and_the_user_name_are_left_out_whatever_their_case() {
        let p = private();
        assert_eq!(
            sanitize_line(r"graphics (photos): c:\users\MANU\Documents\Sports Interactive\graphics (Auto)", &p),
            r"graphics (photos): %USERPROFILE%\Documents\Sports Interactive\graphics (Auto)"
        );
        assert_eq!(sanitize_line(r"D:\OneDrive - Manu\fm\fm-companion.db", &p), r"D:\OneDrive - <user>\fm\fm-companion.db");
        assert_eq!(sanitize_line("nothing personal here", &p), "nothing personal here");
    }

    #[test]
    fn the_save_name_is_left_out() {
        let p = Private::default();
        assert_eq!(
            sanitize_line("2026-12-09 04:12:54 UTC  scan: save         My Career (Manchester United)", &p),
            "2026-12-09 04:12:54 UTC  scan: save <save>"
        );
    }

    #[test]
    fn the_tail_is_the_last_lines() {
        let log = (1..=100).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n");
        let tail = log_tail(&log, 3, &Private::default());
        assert_eq!(tail, vec!["line 98", "line 99", "line 100"]);
        assert_eq!(log_tail("a\nb", 60, &Private::default()), vec!["a", "b"]);
        assert!(log_tail("", 60, &Private::default()).is_empty());
    }

    #[test]
    fn a_report_without_a_database_says_why() {
        let d = report("0.1.0", Err(r"cannot open C:\Users\Manu\x.db"), None, "start", &private());
        assert!(d.text.starts_with("FM Companion 0.1.0 ("), "{}", d.text);
        assert!(d.text.contains(r"Database: not opened: cannot open %USERPROFILE%\x.db"), "{}", d.text);
        assert!(d.text.contains("Last 1 lines of app.log:\nstart\n"), "{}", d.text);
        assert_eq!(d.game_version, None);
        assert!(!d.text.contains("Manu"));
    }

    #[test]
    fn only_the_projects_issues_may_be_opened() {
        assert!(may_open("https://github.com/Infamous701/fm-companion/issues/new?template=bug_report.yml&app_version=0.1.0"));
        assert!(!may_open("https://example.com/"));
        assert!(!may_open("https://github.com/Infamous701/fm-companion/issues/new\" & calc"));
        assert!(!may_open("http://github.com/Infamous701/fm-companion/issues/"));
    }
}
