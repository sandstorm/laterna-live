//! The outputs of an ME's or the multiview's routes, opened for the switcher (its `OutputFactory`): DeckLink and Syphon.

use laterna_core::ports::{Output, OutputError};

/// What the outputs are opened with.
#[derive(Clone, Copy, Default)]
pub struct OutputSettings {
    #[cfg(all(any(target_os = "macos", target_os = "linux"), feature = "decklink"))]
    pub card_frames: laterna_io_decklink::CardFrames,
}

/// The outputs of these routes (no windows), in their order; the DeckLink ones open together (one playback
/// group: they start on the same frame).
#[allow(unused_variables)]
pub fn open(routes: &[laterna_core::show::routing::route::Route], settings: OutputSettings) -> Result<Vec<Box<dyn Output>>, OutputError> {
    use laterna_core::show::routing::decklink_spec::DeckLinkSpec;
    use laterna_core::show::routing::route::Sink;
    let mut out: Vec<Option<Box<dyn Output>>> = routes.iter().map(|_| None).collect();
    #[allow(unused_variables)]
    let specs: Vec<(usize, &DeckLinkSpec)> = routes
        .iter()
        .enumerate()
        .filter_map(|(i, route)| match &route.sink {
            Sink::DeckLink(spec) => Some((i, spec)),
            _ => None,
        })
        .collect();
    #[cfg(all(any(target_os = "macos", target_os = "linux"), feature = "decklink"))]
    if !specs.is_empty() {
        let opened = laterna_io_decklink::DeckLinkOutput::open_all(&specs.iter().map(|s| s.1).collect::<Vec<_>>(), settings.card_frames)?;
        for ((i, _), o) in specs.iter().zip(opened) {
            out[*i] = Some(Box::new(o));
        }
    }
    #[cfg(not(all(any(target_os = "macos", target_os = "linux"), feature = "decklink")))]
    if let Some((_, s)) = specs.first() {
        return Err(OutputError::GiveUp(format!("--decklink {}: built without the \"decklink\" feature", s)));
    }
    for (i, r) in routes.iter().enumerate() {
        match &r.sink {
            Sink::DeckLink(_) => {}
            #[allow(unused_variables)]
            Sink::Syphon(name) => {
                #[cfg(all(target_os = "macos", feature = "syphon"))]
                {
                    out[i] = Some(Box::new(laterna_io_syphon::SyphonServer::new(&name.0)?));
                }
                #[cfg(not(all(target_os = "macos", feature = "syphon")))]
                return Err(OutputError::GiveUp(format!("syphon {}: Syphon needs macOS and the \"syphon\" feature", name.0)));
            }
            Sink::Window(_) => return Err(OutputError::GiveUp("a window is not opened as an output".into())),
        }
    }
    Ok(out.into_iter().map(|o| o.expect("every route opened")).collect())
}
