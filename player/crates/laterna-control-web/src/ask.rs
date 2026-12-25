//! Setup's requests that have an answer (a routing, a retry, a folder of scenes, a new timeline, the DeckLink setup): the command goes out with
//! a fresh `RequestId`, and the HTTP request is answered once the snapshot carries that id.

use std::sync::Arc;
use std::time::{Duration, Instant};

use laterna_core::api::answer::{Answered, RequestId};
use laterna_core::api::command::Command;
use laterna_core::api::handle::SwitcherHandle;
use laterna_core::api::snapshot::Snapshot;

/// How long Setup waits for an answer that needs the MEs (a routing waits for each).
const ANSWER: Duration = Duration::from_secs(60);

/// How often the snapshot is looked at meanwhile.
const LOOK: Duration = Duration::from_millis(10);

/// Sends `command` and waits for its answer, found by `kind` in the snapshot; returns it and the snapshot it is in.
/// Another request of the same kind answered after this one replaces it there: this one then times out.
pub fn ask<T: Clone>(show: &SwitcherHandle, command: impl FnOnce(RequestId) -> Command, kind: impl Fn(&Snapshot) -> Option<&Answered<T>>) -> Result<(T, Arc<Snapshot>), String> {
    let id = RequestId::fresh();
    show.send(command(id));
    let end = Instant::now() + ANSWER;
    loop {
        let s = show.snapshot();
        if let Some(answer) = kind(&s).filter(|a| a.id == id).map(|a| a.answer.clone()) {
            return Ok((answer, s));
        }
        if Instant::now() >= end {
            return Err("the switcher did not answer".into());
        }
        std::thread::sleep(LOOK);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use laterna_core::api::answer::Answers;
    use laterna_core::api::command::{Inbound, OutputCommand};
    use laterna_core::api::handle::pair;

    #[test]
    fn waits_for_its_id() {
        let (h, owner) = pair();
        let side = std::thread::spawn(move || {
            let Some(Inbound::Command(Command::Outputs(OutputCommand::Retry(id)))) = owner.wait(Duration::from_secs(5)) else { panic!("no command") };
            // another request's answer first
            owner.publish(Snapshot { answers: Answers::default().with_retry(RequestId(0), Err("not this".into())), ..Default::default() });
            std::thread::sleep(Duration::from_millis(50));
            owner.publish(Snapshot { answers: Answers::default().with_retry(id, Ok(())), ..Default::default() });
            owner
        });
        let (answer, _) = ask(&h, |id| Command::Outputs(OutputCommand::Retry(id)), |s| s.answers.retry.as_ref()).unwrap();
        assert_eq!(answer, Ok(()));
        side.join().unwrap();
    }
}
