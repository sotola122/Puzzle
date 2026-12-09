//! Which build to run next. Pure: no clock, no threads.
//!
//! The debouncer already folds a burst of file events into one change; this
//! folds changes that arrive while a build runs. At most one build runs and at
//! most one waits, so the cost of a slow build is one extra build, not a queue.

/// A build someone asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Request {
    /// The workspace files changed: read them again before building.
    pub reload_config: bool,
}

impl Request {
    pub fn merge(self, other: Request) -> Request {
        Request {
            reload_config: self.reload_config || other.reload_config,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Scheduler {
    #[default]
    Idle,
    Running {
        pending: Option<Request>,
    },
}

impl Scheduler {
    /// Something changed. `Some` means: start this build now.
    pub fn request(&mut self, request: Request) -> Option<Request> {
        match self {
            Scheduler::Idle => {
                *self = Scheduler::Running { pending: None };
                Some(request)
            }
            Scheduler::Running { pending } => {
                *pending = Some(pending.map_or(request, |p| p.merge(request)));
                None
            }
        }
    }

    /// The running build ended. `Some` means: start the waiting build now.
    pub fn finished(&mut self) -> Option<Request> {
        match *self {
            Scheduler::Idle => None,
            Scheduler::Running { pending: None } => {
                *self = Scheduler::Idle;
                None
            }
            Scheduler::Running {
                pending: Some(next),
            } => {
                *self = Scheduler::Running { pending: None };
                Some(next)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: Request = Request {
        reload_config: false,
    };
    const CONFIG: Request = Request {
        reload_config: true,
    };

    #[test]
    fn first_request_starts_a_build() {
        let mut s = Scheduler::default();
        assert_eq!(s.request(SOURCE), Some(SOURCE));
        assert_eq!(s.finished(), None);
        assert_eq!(s, Scheduler::Idle);
    }

    #[test]
    fn requests_during_a_build_coalesce_into_one() {
        let mut s = Scheduler::default();
        assert_eq!(s.request(SOURCE), Some(SOURCE));
        assert_eq!(s.request(SOURCE), None);
        assert_eq!(s.request(SOURCE), None);
        assert_eq!(s.request(SOURCE), None);
        assert_eq!(s.finished(), Some(SOURCE));
        // The waiting build is now the running one and nothing else waits.
        assert_eq!(s.finished(), None);
        assert_eq!(s, Scheduler::Idle);
    }

    #[test]
    fn a_config_change_is_never_lost_in_the_merge() {
        for order in [[CONFIG, SOURCE], [SOURCE, CONFIG]] {
            let mut s = Scheduler::default();
            s.request(SOURCE);
            s.request(order[0]);
            s.request(order[1]);
            assert_eq!(s.finished(), Some(CONFIG));
        }
    }

    #[test]
    fn a_request_during_the_second_build_waits_for_a_third() {
        let mut s = Scheduler::default();
        s.request(SOURCE);
        s.request(SOURCE);
        assert_eq!(s.finished(), Some(SOURCE));
        assert_eq!(s.request(CONFIG), None);
        assert_eq!(s.finished(), Some(CONFIG));
        assert_eq!(s.finished(), None);
    }

    #[test]
    fn finishing_while_idle_does_nothing() {
        let mut s = Scheduler::default();
        assert_eq!(s.finished(), None);
        assert_eq!(s, Scheduler::Idle);
    }
}
