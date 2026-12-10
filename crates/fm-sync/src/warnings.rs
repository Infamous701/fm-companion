//! What a scan tells the user when part of it could not be done: a plain sentence for the app, and the technical
//! reason for the log (and the command line). A warning never stops the scan.

/// Something that did not stop the scan but that the user should know about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanWarning {
    /// A plain sentence for the app: what is missing or may be wrong, and what it affects. No addresses or field names.
    pub text: String,
    /// The technical reason, for the log and bug reports.
    pub detail: Option<String>,
}

impl ScanWarning {
    fn new(text: impl Into<String>, detail: impl Into<String>) -> Self {
        let detail = detail.into();
        ScanWarning { text: text.into(), detail: (!detail.is_empty()).then_some(detail) }
    }

    /// The line for the log: the sentence, then the reason.
    pub fn log_line(&self) -> String {
        match &self.detail {
            Some(d) => format!("{} [{d}]", self.text),
            None => self.text.clone(),
        }
    }
}

/// The in-game date could not be read (`problems` from the clock). Only the current date matters to the user: when
/// it was read (`date_read`), the clock's other problems (the save's start date, which nothing stores) are for the
/// log alone, so there is no warning; none either when there are no problems (a layout without a clock).
pub fn game_date(date_read: bool, problems: &[String]) -> Option<ScanWarning> {
    (!date_read && !problems.is_empty()).then(|| {
        ScanWarning::new(
            "The in-game date could not be read, so ages, contract lengths and season figures may be a little off.",
            problems.join("; "),
        )
    })
}

/// The save's name or its Cloud/Local flag could not be read.
pub fn save_name(problems: &[String]) -> ScanWarning {
    ScanWarning::new(
        "The save's name could not be read, so this scan was matched to your career by your manager's name.",
        problems.join("; "),
    )
}

/// The manager chosen in the settings is not in this save (`found`: the human managers that are).
pub fn manager_not_found(name: &str, used: &str) -> ScanWarning {
    ScanWarning::new(
        format!("No manager called \"{name}\" is in this save, so it was read as {used}'s, the only human manager with a club."),
        format!("chosen manager {name:?} not found; used {used:?}"),
    )
}

/// A save that had no name was given one (an older scan's career, now known by its name).
pub fn save_adopted(manager: &str, save_name: &str) -> ScanWarning {
    ScanWarning::new(
        format!(
            "The career of {manager} is now known by its save name, \"{save_name}\"; its shortlists, notes and history stay with it. If this is a different career, they can be moved back later."
        ),
        "",
    )
}

/// The season statistics could not be read.
pub fn season_stats(reason: &str) -> ScanWarning {
    ScanWarning::new(
        "Season statistics could not be read this time, so Top Performers and the season columns are empty until the next scan.",
        reason,
    )
}

/// The tactic was read but could not be stored.
pub fn tactic_not_stored(reason: &str) -> ScanWarning {
    ScanWarning::new("Your tactic could not be saved, so the Squad screen may show an older one.", reason)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Vec<ScanWarning> {
        vec![
            game_date(false, &["clock.current: cannot read X + 0x10".into()]).unwrap(),
            save_name(&["save.name: cannot read the string at X + 0x28".into()]),
            manager_not_found("Jo", "Ann"),
            save_adopted("Ann", "My career"),
            season_stats("cannot read C:\\x.cmt: not found"),
            tactic_not_stored("database is locked"),
        ]
    }

    #[test]
    fn every_warning_is_a_plain_sentence() {
        for w in all() {
            let t = &w.text;
            assert!(t.starts_with(|c: char| c.is_ascii_uppercase()), "{t}");
            assert!(t.ends_with('.'), "{t}");
            assert!(!t.contains("0x") && !t.contains('_') && !t.contains("::"), "jargon in {t}");
        }
    }

    #[test]
    fn a_clock_problem_warns_only_when_the_date_is_missing() {
        let p = vec![".?AVGAME_RULE_GROUP_MANAGER@@ + 0x164 holds 0x01000100, which is not a date".to_string()];
        // FM 27.2: the save's start date moved, the current date did not. Nothing the user sees depends on it.
        assert_eq!(game_date(true, &p), None);
        assert_eq!(game_date(true, &[]), None);
        // A layout without a clock section: the date is unknown, not unreadable.
        assert_eq!(game_date(false, &[]), None);
        assert_eq!(game_date(false, &p).and_then(|w| w.detail), Some(p[0].clone()));
    }

    #[test]
    fn the_reason_goes_to_the_log() {
        let w = season_stats("cannot read C:\\x.cmt: not found");
        assert_eq!(w.detail.as_deref(), Some("cannot read C:\\x.cmt: not found"));
        assert!(w.log_line().ends_with("[cannot read C:\\x.cmt: not found]"));
        let a = save_adopted("Ann", "My career");
        assert_eq!(a.detail, None);
        assert_eq!(a.log_line(), a.text);
    }
}
