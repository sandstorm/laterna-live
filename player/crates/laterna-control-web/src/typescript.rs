//! The UI's TypeScript types, generated from the Rust types of its JSON (`ui_state`, `messages`, and the types of
//! laterna-core and laterna-source in them) into src/ui/generated/, one file per type. They are committed:
//! `mise r ui:types` writes them, and a test fails when they are not those of the Rust types.

use std::path::{Path, PathBuf};

use ts_rs::{Config, TS};

use crate::messages::{IdentifyRequest, Message, MesRequest, OutputsRequest, Reply, RoutingReply, UploadReply, WizardRequest};
use crate::ui_state::{Outputs, UiState, WizardState};

/// Where the UI's sources import them from.
pub fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ui/generated")
}

/// Writes the types into `dir` (emptied first: a type that went leaves no file behind).
pub fn write(dir: &Path) -> Result<(), String> {
    if dir.exists() {
        std::fs::remove_dir_all(dir).map_err(|e| format!("{}: {}", dir.display(), e))?;
    }
    let cfg = Config::new().with_out_dir(dir).with_large_int("number").with_import_extension(Some("ts"));
    let wrong = |e: ts_rs::ExportError| e.to_string();
    // what the UI receives, what it sends, and the replies; each with every type it uses
    UiState::export_all(&cfg).map_err(wrong)?;
    Outputs::export_all(&cfg).map_err(wrong)?;
    WizardState::export_all(&cfg).map_err(wrong)?;
    Message::export_all(&cfg).map_err(wrong)?;
    OutputsRequest::export_all(&cfg).map_err(wrong)?;
    IdentifyRequest::export_all(&cfg).map_err(wrong)?;
    MesRequest::export_all(&cfg).map_err(wrong)?;
    WizardRequest::export_all(&cfg).map_err(wrong)?;
    Reply::export_all(&cfg).map_err(wrong)?;
    RoutingReply::export_all(&cfg).map_err(wrong)?;
    UploadReply::export_all(&cfg).map_err(wrong)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The files of `dir`: name and text.
    fn files(dir: &Path) -> Vec<(String, String)> {
        let mut out: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), std::fs::read_to_string(e.path()).unwrap_or_default())).collect();
        out.sort();
        out
    }

    #[test]
    fn generated_types_are_current() {
        let fresh = std::env::temp_dir().join(format!("laterna-ui-types-{}", std::process::id()));
        write(&fresh).unwrap();
        let (now, committed) = (files(&fresh), files(&folder()));
        let _ = std::fs::remove_dir_all(&fresh);
        let names = |f: &[(String, String)]| f.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>();
        assert_eq!(names(&committed), names(&now), "src/ui/generated is not up to date: mise r ui:types");
        for ((name, text), (_, before)) in now.iter().zip(&committed) {
            assert_eq!(before, text, "src/ui/generated/{name} is not up to date: mise r ui:types");
        }
    }
}
