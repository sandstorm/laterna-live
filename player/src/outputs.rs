//! The outputs of an ME's routes, opened for the switcher (its `OutputFactory`): DeckLink, Syphon, PNG sequences.

use laterna_core::ports::{Output, OutputError};

use crate::png_sequence;

/// The outputs of a live ME's routes (no windows), in their order; the DeckLink ones open together (one playback
/// group: they start on the same frame).
#[cfg(feature = "live")]
pub fn me_outputs(routes: &[laterna_core::show::route::Route]) -> Result<Vec<Box<dyn Output>>, OutputError> {
    use laterna_core::show::route::Sink;
    let mut out: Vec<Option<Box<dyn Output>>> = routes.iter().map(|_| None).collect();
    #[allow(unused_variables)]
    let specs: Vec<(usize, &str)> = routes
        .iter()
        .enumerate()
        .filter_map(|(i, route)| match &route.sink {
            Sink::DeckLink(spec) => Some((i, spec.as_str())),
            _ => None,
        })
        .collect();
    #[cfg(all(any(target_os = "macos", target_os = "linux"), feature = "decklink"))]
    if !specs.is_empty() {
        let opened = laterna_io_decklink::DeckLinkOutput::open_all(&specs.iter().map(|s| s.1).collect::<Vec<_>>())?;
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
                    out[i] = Some(Box::new(laterna_io_syphon::SyphonServer::new(name)?));
                }
                #[cfg(not(all(target_os = "macos", feature = "syphon")))]
                return Err(OutputError::GiveUp(format!("syphon {}: Syphon needs macOS and the \"syphon\" feature", name)));
            }
            Sink::Png(dir, frames) => {
                std::fs::create_dir_all(dir).map_err(|e| format!("{}: {}", dir, e))?;
                out[i] = Some(Box::new(png_sequence::PngSequence { dir: dir.clone(), frames: frames.clone() }));
            }
            Sink::Window => return Err(OutputError::GiveUp("a window is not opened as an output".into())),
        }
    }
    Ok(out.into_iter().map(|o| o.expect("every route opened")).collect())
}
