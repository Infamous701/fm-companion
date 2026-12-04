//! Asking before the window closes, so a stray click on the X or Alt+F4 does not shut the app. The window turns the
//! guard on once it can show the question (and the user has not turned it off in Settings); a close it cannot answer
//! within `ANSWER_WITHIN` (a page that has hung) goes ahead, so the app can never be held open.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

/// How long the window has to say it is asking, before the close goes ahead anyway.
pub const ANSWER_WITHIN: Duration = Duration::from_secs(2);

/// The event the window listens for: the user asked to close it.
pub const CLOSE_EVENT: &str = "close-requested";

#[derive(Debug, Default)]
pub struct CloseGuard {
    /// The window asks before closing (it is listening, and the setting is on).
    armed: AtomicBool,
    /// The user said yes (or the window did not answer): the next close is not held.
    closing: AtomicBool,
    /// Counts close requests, so an answer is matched to the request it is for.
    asked: AtomicU64,
    /// The last request the window said it is asking about.
    answered: AtomicU64,
}

/// What to do with a close request.
#[derive(Debug, PartialEq, Eq)]
pub enum OnClose {
    /// Let the window close.
    Allow,
    /// Hold it and ask; the number identifies this request.
    Ask(u64),
}

impl CloseGuard {
    pub fn set_armed(&self, on: bool) {
        self.armed.store(on, Ordering::SeqCst);
    }

    pub fn on_close_requested(&self) -> OnClose {
        if !self.armed.load(Ordering::SeqCst) || self.closing.load(Ordering::SeqCst) {
            return OnClose::Allow;
        }
        OnClose::Ask(self.asked.fetch_add(1, Ordering::SeqCst) + 1)
    }

    /// The window shows the question for the latest request.
    pub fn answered(&self) {
        self.answered.store(self.asked.load(Ordering::SeqCst), Ordering::SeqCst);
    }

    /// After `ANSWER_WITHIN`: the window never said it was asking about request `n`, so close.
    pub fn unanswered(&self, n: u64) -> bool {
        self.answered.load(Ordering::SeqCst) < n
    }

    /// The user said close (or nobody answered): let the next close through.
    pub fn confirm(&self) {
        self.closing.store(true, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closes_straight_away_until_the_window_turns_it_on() {
        let g = CloseGuard::default();
        assert_eq!(g.on_close_requested(), OnClose::Allow);
        g.set_armed(true);
        assert_eq!(g.on_close_requested(), OnClose::Ask(1));
        g.set_armed(false);
        assert_eq!(g.on_close_requested(), OnClose::Allow, "turned off in Settings");
    }

    #[test]
    fn an_answered_request_waits_for_the_user_and_an_unanswered_one_closes() {
        let g = CloseGuard::default();
        g.set_armed(true);
        let OnClose::Ask(n) = g.on_close_requested() else { panic!() };
        assert!(g.unanswered(n), "the window has not said it is asking");
        g.answered();
        assert!(!g.unanswered(n));
        // a second click on the X while the question is up is a new request, answered again
        let OnClose::Ask(m) = g.on_close_requested() else { panic!() };
        assert!(m > n && g.unanswered(m));
        g.answered();
        assert!(!g.unanswered(m));
    }

    #[test]
    fn once_confirmed_the_close_goes_through() {
        let g = CloseGuard::default();
        g.set_armed(true);
        g.confirm();
        assert_eq!(g.on_close_requested(), OnClose::Allow);
    }
}
