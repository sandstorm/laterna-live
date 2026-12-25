//! A new routing, in two steps over all presenting threads, and the retry of failed outputs asked of each.

use std::sync::mpsc::channel;
use std::time::Duration;

use laterna_show_types::ids::MeName;
use laterna_core::show::routing::route::Route;

use super::presenter::{OutputsCmd, Presenter};

/// The two steps of a new routing, each sent to every thread and waited for: first every thread closes the outputs it
/// no longer has (so a device can move to another ME), then every one opens those it lacks.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum RoutePhase {
    Close,
    Open,
    /// no new routing: the failed outputs are tried again now, not after the wait
    Retry,
}

/// Applies a routing to the running show. Errors of single outputs are collected; the threads go on with what opened.
pub fn apply_routes(presenters: &[Presenter], routes: &[Route]) -> Result<(), String> {
    let mes: Vec<MeName> = presenters.iter().filter_map(|presenter| presenter.me.clone()).collect();
    laterna_core::show::routing::route::check(routes, &mes)?;
    // (one that is switched off is closed as one that is gone)
    let open: Vec<Route> = routes.iter().filter(|r| r.open.0).cloned().collect();
    send_routes(presenters, &open, &[RoutePhase::Close, RoutePhase::Open])
}

/// Every thread tries its failed outputs again now (it does so by itself every few seconds); returns at once.
pub fn retry_outputs(presenters: &[Presenter]) -> Result<(), String> {
    send_routes(presenters, &[], &[RoutePhase::Retry])
}

fn send_routes(presenters: &[Presenter], routes: &[Route], phases: &[RoutePhase]) -> Result<(), String> {
    let mut errors = vec![];
    for &phase in phases {
        let ask = |presenter: &Presenter| {
            let (ack, answer) = channel();
            let _ = presenter.commands.send(OutputsCmd::Route(routes.to_vec(), phase, ack));
            answer
        };
        let answers: Vec<_> = presenters.iter().map(ask).collect();
        for (answer, presenter) in answers.into_iter().zip(presenters) {
            match answer.recv_timeout(Duration::from_secs(10)) {
                Ok(Ok(())) => {}
                Ok(Err(e)) => errors.push(e),
                Err(_) => errors.push(format!("{}: no answer", presenter.name())),
            }
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}
