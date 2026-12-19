//! `startable`: a show.json that would not start, told before it is written.

use std::path::Path;

use laterna_core::show::route::{self, Sink};

use super::parse::parse;

/// What `parse` refuses, and a DeckLink output that sends another size than its ME has.
pub(super) fn startable(dir: &Path, json: &serde_json::Value) -> Result<(), String> {
    let show = parse(dir, json)?;
    for me in &show.mes {
        let (Some(width), Some(height)) = (me.config.width, me.config.height) else { continue };
        for route in me.routes.iter().filter(|r| r.open) {
            let Sink::DeckLink(spec) = &route.sink else { continue };
            let Some((columns, lines)) = decklink_size(spec) else { continue };
            if (columns, lines) != (width, height) {
                return Err(format!("{} is {}x{}, but its output {} sends {}x{}: switch that output off or remove it first", me.name, width, height, route::describe(route), columns, lines));
            }
        }
    }
    Ok(())
}

/// The picture size of a DeckLink spec's mode ("0:1080p50:fill" → 1920x1080); None for a mode not known here.
fn decklink_size(spec: &str) -> Option<(i32, i32)> {
    let mode = spec.split(':').nth(1).unwrap_or("1080p50");
    let lines: i32 = mode.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(0);
    match lines {
        720 => Some((1280, 720)),
        1080 => Some((1920, 1080)),
        2160 => Some((3840, 2160)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::show_json::edit_mes::{edit_mes, tests::me_show};
    use serde_json::json;

    #[test]
    fn size_and_dsks_checked() {
        // the card sends 1920x1080
        let (v, _) = edit_mes(&me_show(), &json!([{"was": "STAGE", "name": "STAGE", "width": 1280, "height": 720}])).unwrap();
        assert!(startable(Path::new("/x"), &v).unwrap_err().contains("sends 1920x1080"));
        let (v, _) = edit_mes(&me_show(), &json!([{"was": "LED", "name": "LED", "width": 768, "height": 256, "dsks": 99}])).unwrap();
        assert!(startable(Path::new("/x"), &v).unwrap_err().contains("at most"));
    }
}
