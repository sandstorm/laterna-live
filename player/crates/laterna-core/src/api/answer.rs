//! Answers come out the way everything else does: in the `Snapshot`. A command that has an answer (a routing, a
//! retry, a folder of scenes added, a new timeline, a step of the DeckLink setup) carries a `RequestId` its sender chose; whatever plays the show
//! puts the outcome in `Snapshot::answers` with that id, and every controller sees it. Only the latest answer per kind
//! is kept: enough while one operator at a time routes or runs the setup (an answer replaces the one
//! before it of the same kind, read or not).

use std::sync::atomic::{AtomicU64, Ordering};

use crate::api::command::RouteAnswer;

/// Names a request, so that its answer can be found in the snapshot.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct RequestId(pub u64);

impl RequestId {
    /// An id no other request of this process has.
    pub fn fresh() -> RequestId {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        RequestId(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

/// The answer to request `id`.
#[derive(Clone, PartialEq, Debug)]
pub struct Answered<T> {
    pub id: RequestId,
    pub answer: T,
}

/// The latest answer of each kind (None: none asked yet).
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Answers {
    /// `OutputCommand::Route`
    pub route: Option<Answered<RouteAnswer>>,
    /// `OutputCommand::Retry`: Err when an output still fails
    pub retry: Option<Answered<Result<(), String>>>,
    /// `ShowCommand::AddGroup`
    pub group: Option<Answered<Result<(), String>>>,
    /// `ShowCommand::NewTimeline`: Ok once it is among the scenes
    pub timeline: Option<Answered<Result<(), String>>>,
    /// `OutputCommand::Setup`: Err when the setup could not do it (start twice, built without DeckLink); what it
    /// shows is `OutputsView::setup`
    pub setup: Option<Answered<Result<(), String>>>,
}

impl Answers {
    pub fn with_route(self, id: RequestId, answer: RouteAnswer) -> Answers {
        Answers { route: Some(Answered { id, answer }), ..self }
    }

    pub fn with_retry(self, id: RequestId, answer: Result<(), String>) -> Answers {
        Answers { retry: Some(Answered { id, answer }), ..self }
    }

    pub fn with_group(self, id: RequestId, answer: Result<(), String>) -> Answers {
        Answers { group: Some(Answered { id, answer }), ..self }
    }

    pub fn with_timeline(self, id: RequestId, answer: Result<(), String>) -> Answers {
        Answers { timeline: Some(Answered { id, answer }), ..self }
    }

    pub fn with_setup(self, id: RequestId, answer: Result<(), String>) -> Answers {
        Answers { setup: Some(Answered { id, answer }), ..self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_latest_per_kind() {
        let (a, b) = (RequestId::fresh(), RequestId::fresh());
        assert_ne!(a, b);
        let answers = Answers::default().with_group(a, Ok(())).with_group(b, Err("no".into())).with_retry(a, Ok(()));
        assert_eq!(answers.group, Some(Answered { id: b, answer: Err("no".into()) }));
        assert_eq!(answers.retry.map(|r| r.id), Some(a));
        assert_eq!(answers.route, None);
    }
}
