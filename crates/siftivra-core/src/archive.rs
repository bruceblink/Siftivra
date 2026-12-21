//! Dynamic event paging. A stable identity and advancing cursor are NOT a snapshot.

use crate::refresh::{RefreshGate, Ticket};
use std::collections::HashSet;

pub const PAGE_LIMIT: usize = 30;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Identity {
    pub canonical_id: String,
    pub registered_at_ms: u64,
}

/// A raw row's key can be usable even when the remainder of that row is not.
/// The future wire adapter must validate the full row before setting visible.
#[derive(Clone, Debug)]
pub struct Row {
    pub key: Option<String>,
    pub visible: bool,
}

#[derive(Clone, Debug)]
pub struct Page {
    pub requested_event_id: String,
    pub identity: Identity,
    pub limit: usize,
    pub raw_count: usize,
    pub rows: Vec<Row>,
    pub next: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Request {
    ticket: Ticket,
    pub event_id: String,
    pub after: Option<String>,
}

#[derive(Debug, Eq, PartialEq)]
pub enum PageError {
    Stale,
    Invalid,
    IdentityChanged,
}

#[derive(Debug)]
pub struct Session {
    event_id: String,
    gate: RefreshGate,
    identity: Option<Identity>,
    after: Option<String>,
    complete: bool,
    busy: bool,
    visible: Vec<String>,
    seen: HashSet<String>,
}

fn key_valid(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 128
        && key
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

fn event_valid(key: &str) -> bool {
    key_valid(key) && !key.starts_with("candidate-")
}

impl Session {
    pub fn new(event_id: String) -> Option<Self> {
        event_valid(&event_id).then(|| Self {
            event_id,
            gate: RefreshGate::default(),
            identity: None,
            after: None,
            complete: false,
            busy: false,
            visible: Vec::new(),
            seen: HashSet::new(),
        })
    }

    pub fn start(&mut self) -> Option<Request> {
        if self.complete || self.busy {
            return None;
        }
        let ticket = self.gate.start()?;
        self.busy = true;
        Some(Request {
            ticket,
            event_id: self.event_id.clone(),
            after: self.after.clone(),
        })
    }

    /// A failed or cancelled request must not advance paging.
    pub fn fail(&mut self, request: &Request) -> bool {
        if self.gate.settle(request.ticket) {
            self.busy = false;
            true
        } else {
            false
        }
    }

    pub fn reload(&mut self) {
        self.gate.cancel();
        self.identity = None;
        self.after = None;
        self.complete = false;
        self.busy = false;
        self.visible.clear();
        self.seen.clear();
    }

    pub fn visible_keys(&self) -> &[String] {
        &self.visible
    }

    pub fn is_complete(&self) -> bool {
        self.complete
    }

    /// Returns the stable event identity established by the first valid page.
    /// Callers use it when constructing the next HTTP request so the wire
    /// decoder can reject an identity change before it reaches the session.
    pub fn identity(&self) -> Option<&Identity> {
        self.identity.as_ref()
    }

    /// Validate the whole page before mutating the visible list or cursor.
    pub fn apply(&mut self, request: &Request, page: Page) -> Result<(), PageError> {
        if !self.fail(request) {
            return Err(PageError::Stale);
        }
        if request.event_id != self.event_id
            || request.after != self.after
            || page.requested_event_id != self.event_id
            || !event_valid(&page.identity.canonical_id)
            || page.identity.registered_at_ms == 0
            || page.limit != PAGE_LIMIT
            || page.raw_count != page.rows.len()
            || page.raw_count > PAGE_LIMIT
            || page.next.as_ref().is_some_and(|next| {
                !key_valid(next)
                    || self.after.as_ref().is_some_and(|after| next <= after)
                    || page.rows.iter().any(|row| {
                        row.key
                            .as_ref()
                            .is_some_and(|key| key_valid(key) && key > next)
                    })
            })
        {
            return Err(PageError::Invalid);
        }
        if self
            .identity
            .as_ref()
            .is_some_and(|id| id != &page.identity)
        {
            return Err(PageError::IdentityChanged);
        }
        self.identity = Some(page.identity);
        for row in page.rows {
            if let Some(key) = row.key.filter(|key| row.visible && key_valid(key))
                && self.seen.insert(key.clone())
            {
                self.visible.push(key);
            }
        }
        self.complete = page.next.is_none();
        self.after = page.next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(keys: &[&str], next: Option<&str>) -> Page {
        Page {
            requested_event_id: "event".into(),
            identity: Identity {
                canonical_id: "canonical".into(),
                registered_at_ms: 1_780_000_000_000,
            },
            limit: PAGE_LIMIT,
            raw_count: keys.len(),
            rows: keys
                .iter()
                .map(|key| Row {
                    key: Some((*key).into()),
                    visible: true,
                })
                .collect(),
            next: next.map(str::to_owned),
        }
    }

    #[test]
    fn valid_pages_deduplicate_and_finish() {
        let mut session = Session::new("event".into()).unwrap();
        let first = session.start().unwrap();
        assert!(session.start().is_none());
        session.apply(&first, page(&["b", "d"], Some("d"))).unwrap();
        let second = session.start().unwrap();
        assert_eq!(second.after.as_deref(), Some("d"));
        session.apply(&second, page(&["d", "h"], None)).unwrap();
        assert_eq!(session.visible_keys(), ["b", "d", "h"]);
        assert!(session.is_complete());
        assert!(session.start().is_none());
    }

    #[test]
    fn invalid_pages_leave_cursor_and_rows_unchanged() {
        let mut session = Session::new("event".into()).unwrap();
        let first = session.start().unwrap();
        session.apply(&first, page(&["b"], Some("b"))).unwrap();
        for invalid in [page(&["c"], Some("b")), page(&["d"], Some("c"))] {
            let request = session.start().unwrap();
            assert_eq!(session.apply(&request, invalid), Err(PageError::Invalid));
            assert_eq!(session.visible_keys(), ["b"]);
        }
        let retry = session.start().unwrap();
        assert_eq!(retry.after.as_deref(), Some("b"));
    }

    #[test]
    fn identity_change_is_rejected_without_losing_old_rows() {
        let mut session = Session::new("event".into()).unwrap();
        let first = session.start().unwrap();
        session.apply(&first, page(&["b"], Some("b"))).unwrap();
        let second = session.start().unwrap();
        let mut altered = page(&["c"], None);
        altered.identity.canonical_id = "other".into();
        assert_eq!(
            session.apply(&second, altered),
            Err(PageError::IdentityChanged)
        );
        assert_eq!(session.visible_keys(), ["b"]);
    }

    #[test]
    fn empty_visible_page_can_advance() {
        let mut session = Session::new("event".into()).unwrap();
        let first = session.start().unwrap();
        let mut hidden = page(&["b"], Some("b"));
        hidden.rows[0].visible = false;
        session.apply(&first, hidden).unwrap();
        assert!(session.visible_keys().is_empty());
        assert!(!session.is_complete());
        let second = session.start().unwrap();
        assert_eq!(second.after.as_deref(), Some("b"));
    }

    #[test]
    fn old_callback_after_reload_cannot_settle_new_request() {
        let mut session = Session::new("event".into()).unwrap();
        let old = session.start().unwrap();
        session.reload();
        let active = session.start().unwrap();
        assert_eq!(
            session.apply(&old, page(&["x"], None)),
            Err(PageError::Stale)
        );
        assert!(session.start().is_none());
        session.apply(&active, page(&["a"], None)).unwrap();
        assert_eq!(session.visible_keys(), ["a"]);
    }

    #[test]
    fn count_mismatch_and_candidate_event_are_rejected() {
        assert!(Session::new("candidate-123".into()).is_none());
        let mut session = Session::new("event".into()).unwrap();
        let request = session.start().unwrap();
        let mut invalid = page(&["a"], None);
        invalid.raw_count = 0;
        assert_eq!(session.apply(&request, invalid), Err(PageError::Invalid));
        assert!(session.visible_keys().is_empty());
        assert!(!session.is_complete());
    }

    #[test]
    fn failure_retries_same_cursor() {
        let mut session = Session::new("event".into()).unwrap();
        let first = session.start().unwrap();
        session.apply(&first, page(&["b"], Some("b"))).unwrap();
        let failed = session.start().unwrap();
        assert!(session.fail(&failed));
        let retry = session.start().unwrap();
        assert_eq!(retry.after.as_deref(), Some("b"));
        assert!(!session.fail(&failed));
        assert!(session.fail(&retry));
    }
}
