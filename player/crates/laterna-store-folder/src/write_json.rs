//! `write_json`: a JSON file replaced in one step, never seen half written.

use std::io::Write;
use std::path::Path;

use serde_json::Value;

/// Writes a JSON file in one step (a new file beside it, then renamed over it): whoever reads it, also after a
/// crash in the middle, finds the old or the new one, never a half. A link stays a link: the file it names is
/// replaced. The file keeps its permissions (a new one: readable by all).
pub fn write_json(file: &Path, json: &Value) -> Result<(), String> {
    let file = file.canonicalize().unwrap_or_else(|_| file.to_path_buf());
    let error = |e: std::io::Error| format!("{}: {}", file.display(), e);
    let text = serde_json::to_string_pretty(json).map_err(|e| e.to_string())? + "\n";
    let dir = file.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let mut temporary = tempfile::Builder::new().prefix(".laterna-").suffix(".tmp").tempfile_in(dir).map_err(error)?;
    temporary.write_all(text.as_bytes()).map_err(error)?;
    if let Some(permissions) = permissions_to_keep(&file) {
        temporary.as_file().set_permissions(permissions).map_err(error)?;
    }
    temporary.persist(&file).map_err(|e| error(e.error))?;
    Ok(())
}

/// The file's permissions now; a new file's on unix: 0o644.
fn permissions_to_keep(file: &Path) -> Option<std::fs::Permissions> {
    let permissions = std::fs::metadata(file).map(|m| m.permissions()).ok();
    #[cfg(unix)]
    let permissions = permissions.or_else(|| Some(std::os::unix::fs::PermissionsExt::from_mode(0o644)));
    permissions
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use serde_json::json;
    use std::os::unix::fs::PermissionsExt;

    fn read(f: &Path) -> Value {
        serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
    }

    #[test]
    fn links_and_permissions_stay() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        std::fs::write(r.join("real.json"), "{}").unwrap();
        std::fs::set_permissions(r.join("real.json"), std::fs::Permissions::from_mode(0o640)).unwrap();
        std::os::unix::fs::symlink(r.join("real.json"), r.join("link.json")).unwrap();
        write_json(&r.join("link.json"), &json!({"a": 1})).unwrap();
        assert!(r.join("link.json").symlink_metadata().unwrap().file_type().is_symlink());
        assert_eq!(read(&r.join("real.json")), json!({"a": 1}));
        assert_eq!(std::fs::metadata(r.join("real.json")).unwrap().permissions().mode() & 0o777, 0o640);
        write_json(&r.join("new.json"), &json!({})).unwrap();
        assert_eq!(std::fs::metadata(r.join("new.json")).unwrap().permissions().mode() & 0o777, 0o644);
    }
}
