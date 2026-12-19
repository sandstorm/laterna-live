//! Where the built editor (cables_ui) and its cables checkout are: `.deps/editor`.

use std::path::PathBuf;

/// Where the built editor and the cables checkout are.
pub struct EditorDeps {
    /// cables_ui/dist
    pub ui_dist: PathBuf,
    /// cables/src (ops)
    pub cables_src: PathBuf,
    /// cables/build/corelibs
    pub corelibs: PathBuf,
    /// talker.js UMD build for host.html
    pub talker: PathBuf,
}

impl EditorDeps {
    /// Finds `.deps` in the working directory or above it (run from the repo or a folder below it).
    pub fn find() -> Result<EditorDeps, String> {
        let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
        for dir in cwd.ancestors() {
            let deps = dir.join(".deps");
            let editor = deps.join("editor");
            if editor.join("cables_ui").join("dist").join("index.html").is_file() {
                return Ok(EditorDeps {
                    ui_dist: editor.join("cables_ui").join("dist"),
                    cables_src: editor.join("cables").join("src"),
                    corelibs: editor.join("cables").join("build").join("corelibs"),
                    talker: editor.join("shared").join("client").join("node_modules").join("talker.js").join("dist").join("umd").join("talker.min.js"),
                });
            }
        }
        Err("the cables editor is not built: run `mise run editor:setup` (builds .deps/editor)".into())
    }
}
