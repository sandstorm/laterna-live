//! One op's code as cables' build wraps it: its libraries, its namespaces, a class with its attachments, the
//! CABLES.OPS entry.

use std::path::Path;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use serde_json::{json, Value};

use super::names::namespaces;
use super::OpCatalog;

/// An op's `att_*` files as the class sees them.
#[derive(Default)]
struct Attachments {
    /// `"name":"text"` entries of `op.attachments`
    texts: Vec<String>,
    /// `"name":"base64"` entries of `staticAttachments` (att_bin_*)
    binaries: Vec<String>,
    /// att_inc_* files, pasted into the constructor before the op's code
    includes: String,
}

impl OpCatalog {
    /// One op as cables' build wraps it (shared/builder build_util getOpFullCode).
    pub fn op_code(&self, name: &str) -> Option<String> {
        let dir = self.dirs.get(name)?;
        let body = self.source(name)?;
        let attachments = self.attachments(name, dir);
        let mut out = commonjs_libs(self.meta.get(name), dir);
        out += &namespaces(name);
        out += &format!("{}=class extends CABLES.Op{{\n", name);
        if !attachments.binaries.is_empty() {
            out += &format!("static staticAttachments={{{}}};\n", attachments.binaries.join(","));
        }
        out += "constructor(){super(...arguments);const op=this;\n";
        if !attachments.binaries.is_empty() {
            out += "const staticAttachments=this.constructor.staticAttachments;\n";
        }
        if !attachments.texts.is_empty() {
            out += &format!("const attachments=op.attachments={{{}}};\n", attachments.texts.join(","));
        }
        out += &attachments.includes;
        out += "\n";
        out += &body;
        out += "\n}};\n";
        if let Some(id) = self.id_of(name) {
            out += &format!("CABLES.OPS[{}]={{f:{},objName:{}}};\n", json!(id), name, json!(name));
        }
        Some(out)
    }

    fn attachments(&self, name: &str, dir: &Path) -> Attachments {
        let mut attachments = Attachments::default();
        for file in self.attachment_files(name) {
            let path = dir.join(&file);
            if let Some(rest) = file.strip_prefix("att_bin_") {
                let bytes = std::fs::read(&path).unwrap_or_default();
                attachments.binaries.push(format!("{}:{}", json!(rest.replace('.', "_")), json!(STANDARD.encode(&bytes))));
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            if file.starts_with("att_inc_") {
                attachments.includes += &text;
            }
            let key = file["att_".len()..].replace('.', "_");
            attachments.texts.push(format!("{}:{}", json!(key), json!(text)));
        }
        attachments
    }
}

/// The op's commonjs dependencies ("./lib.js" in its folder), each followed by a newline.
fn commonjs_libs(meta: Option<&Value>, dir: &Path) -> String {
    let mut libs = String::new();
    let Some(deps) = meta.and_then(|m| m.get("dependencies")).and_then(|d| d.as_array()) else {
        return libs;
    };
    for dep in deps {
        let kind = dep.get("type").and_then(|v| v.as_str());
        let src = dep.get("src").and_then(|v| v.as_str());
        let (Some("commonjs"), Some(src)) = (kind, src) else { continue };
        let Some(rel) = src.strip_prefix("./") else { continue };
        if let Ok(code) = std::fs::read_to_string(dir.join(rel)) {
            libs += &code;
            libs += "\n";
        }
    }
    libs
}
