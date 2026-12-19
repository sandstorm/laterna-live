//! A new routing, in two steps over all MEs, and the retry of failed outputs asked of every ME.

use std::sync::mpsc::{channel, Sender};
use std::time::Duration;

use laterna_core::show::config::MeName;
use laterna_core::show::route::Route;

use crate::me::handle::Cmd;

/// The two steps of a new routing, each sent to every ME and waited for: first every ME closes the outputs it
/// no longer has (so a device can move to another ME), then every ME opens the ones it lacks.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum RoutePhase {
    Close,
    Open,
    /// no new routing: the failed outputs are tried again now, not after the wait
    Retry,
}

/// Applies a routing to running MEs: (name, command sender) per ME. Errors of single outputs are collected;
/// the MEs keep running with what opened.
pub fn apply_routes(mes: &[(MeName, Sender<Cmd>)], routes: &[Route]) -> Result<(), String> {
    laterna_core::show::route::check(routes, &mes.iter().map(|b| b.0.clone()).collect::<Vec<_>>())?;
    // (one that is switched off is closed as one that is gone)
    let open: Vec<Route> = routes.iter().filter(|r| r.open).cloned().collect();
    send_routes(mes, &open, &[RoutePhase::Close, RoutePhase::Open])
}

/// Every ME tries its failed outputs again now (it does so by itself every few seconds); returns at once.
pub fn retry_outputs(mes: &[(MeName, Sender<Cmd>)]) -> Result<(), String> {
    send_routes(mes, &[], &[RoutePhase::Retry])
}

fn send_routes(mes: &[(MeName, Sender<Cmd>)], routes: &[Route], phases: &[RoutePhase]) -> Result<(), String> {
    let mut errors = vec![];
    for &phase in phases {
        let acks: Vec<_> = mes
            .iter()
            .map(|(_, tx)| {
                let (atx, arx) = channel();
                let _ = tx.send(Cmd::Route(routes.to_vec(), phase, atx));
                arx
            })
            .collect();
        for (a, (name, _)) in acks.into_iter().zip(mes) {
            match a.recv_timeout(Duration::from_secs(10)) {
                Ok(Ok(())) => {}
                Ok(Err(e)) => errors.push(e),
                Err(_) => errors.push(format!("ME {}: no answer", name)),
            }
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}
