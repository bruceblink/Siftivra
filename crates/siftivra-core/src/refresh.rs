//! One latest-wins lane per logical request scope. Not a reliable event queue.

/// A token is issued by a lane; use it only with that same lane instance.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Ticket(u64);

#[derive(Debug, Default)]
pub struct RefreshGate {
    sequence: u64,
    pending: Option<Ticket>,
}

impl RefreshGate {
    /// Starting a new attempt supersedes the previous one.
    /// Exhaustion fails closed rather than reusing an identity.
    pub fn start(&mut self) -> Option<Ticket> {
        self.sequence = self.sequence.checked_add(1)?;
        let ticket = Ticket(self.sequence);
        self.pending = Some(ticket);
        Some(ticket)
    }

    /// Apply an already validated result only if it belongs to the active attempt.
    pub fn settle(&mut self, ticket: Ticket) -> bool {
        if self.pending != Some(ticket) {
            return false;
        }
        self.pending = None;
        true
    }

    /// Invalidate callbacks when the query, account, node or lifetime changes.
    pub fn cancel(&mut self) {
        self.pending = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newer_attempt_wins_and_completes_once() {
        let mut gate = RefreshGate::default();
        let old = gate.start().unwrap();
        let new = gate.start().unwrap();
        assert!(!gate.settle(old));
        assert!(gate.settle(new));
        assert!(!gate.settle(new));
    }

    #[test]
    fn cancel_fences_late_response_even_after_restart() {
        let mut gate = RefreshGate::default();
        let old = gate.start().unwrap();
        gate.cancel();
        let new = gate.start().unwrap();
        assert!(!gate.settle(old));
        assert!(gate.settle(new));
        gate.cancel();
        assert!(!gate.settle(new));
    }

    #[test]
    fn sequence_exhaustion_does_not_reissue() {
        let mut gate = RefreshGate {
            sequence: u64::MAX,
            pending: None,
        };
        assert_eq!(gate.start(), None);
    }
}
