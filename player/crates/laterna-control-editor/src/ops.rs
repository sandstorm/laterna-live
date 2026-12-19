//! The op catalog the editor needs, read from the pinned cables checkout (`.deps/cables/src/ops/base`):
//! op docs (what cables' doc_util builds from `<op>.json` + `<op>.md`) and op code wrapped the way
//! cables' build does (`Ops.X.Y = class extends CABLES.Op {...}` + its `CABLES.OPS` entry), the same as
//! conformance/lib/opbuilder.ts does for the reference page.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};

pub struct OpCatalog {
    /// op name -> its folder
    dirs: BTreeMap<String, PathBuf>,
    /// op name -> its json (id, layout, docs, ...)
    meta: HashMap<String, Value>,
    pub id_to_name: HashMap<String, String>,
    native: HashSet<String>,
}

/// "_v3" suffix of the last name part, 0 when there is none
pub fn version_of(name: &str) -> u32 {
    let last = name.rsplit('.').next().unwrap_or("");
    match last.split_once("_v") {
        Some((_, v)) => v.parse().unwrap_or(0),
        None => 0,
    }
}

pub fn name_without_version(name: &str) -> &str {
    match version_of(name) {
        0 => name,
        v => &name[..name.len() - format!("_v{}", v).len()],
    }
}

impl OpCatalog {
    pub fn load(cables_src: &Path, native: HashSet<String>) -> Result<OpCatalog, String> {
        let base = cables_src.join("ops").join("base");
        let mut dirs = BTreeMap::new();
        let rd = std::fs::read_dir(&base).map_err(|e| format!("{}: {}", base.display(), e))?;
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("Ops.") && entry.path().is_dir() {
                dirs.insert(name, entry.path());
            }
        }
        let mut meta = HashMap::new();
        let mut id_to_name = HashMap::new();
        for (name, dir) in &dirs {
            let Ok(src) = std::fs::read_to_string(dir.join(format!("{}.json", name))) else { continue };
            let Ok(v) = serde_json::from_str::<Value>(&src) else { continue };
            if let Some(id) = v.get("id").and_then(|i| i.as_str()) {
                id_to_name.insert(id.to_string(), name.clone());
            }
            meta.insert(name.clone(), v);
        }
        Ok(OpCatalog { dirs, meta, id_to_name, native })
    }

    pub fn len(&self) -> usize {
        self.meta.len()
    }

    pub fn has(&self, name: &str) -> bool {
        self.dirs.contains_key(name)
    }

    pub fn is_native(&self, name: &str) -> bool {
        self.native.contains(name)
    }

    /// an op id or name -> the op name
    pub fn resolve(&self, ident: &str) -> Option<String> {
        if self.dirs.contains_key(ident) {
            return Some(ident.to_string());
        }
        self.id_to_name.get(ident).cloned()
    }

    pub fn id_of(&self, name: &str) -> Option<String> {
        self.meta.get(name)?.get("id")?.as_str().map(String::from)
    }

    fn newest_version(&self, name: &str) -> u32 {
        let base = name_without_version(name);
        self.dirs.keys().filter(|n| name_without_version(n) == base).map(|n| version_of(n)).max().unwrap_or(0)
    }

    /// doc_util.buildOpDocs + makeImportable + makeReadable + addVersionInfoToOps for one op
    pub fn doc(&self, name: &str) -> Option<Value> {
        let m = self.meta.get(name)?;
        let id = m.get("id")?.clone();
        let parts: Vec<&str> = name.split('.').collect();
        let short = parts.last().copied().unwrap_or("");
        let namespace = parts[..parts.len() - 1].join(".");
        let mut d = Map::new();
        d.insert("name".into(), json!(name));
        let dir = &self.dirs[name];
        let md = std::fs::read_to_string(dir.join(format!("{}.md", name))).unwrap_or_default();
        d.insert("content".into(), json!(md));
        d.insert("attachmentFiles".into(), json!(self.attachment_files(name)));
        d.insert("summary".into(), m.get("summary").cloned().unwrap_or(json!("")));
        d.insert("id".into(), id);
        for k in ["layout", "ports", "docs", "license", "credits", "coreLibs", "issues", "caniusequery", "cloneOf"] {
            if let Some(v) = m.get(k) {
                d.insert(k.into(), v.clone());
            }
        }
        d.insert("authorName".into(), m.get("authorName").cloned().unwrap_or(json!("unknown")));
        d.insert("hasExample".into(), json!(m.get("exampleProjectId").and_then(|v| v.as_str()).is_some_and(|s| !s.is_empty())));
        d.insert("libs".into(), m.get("libs").cloned().unwrap_or(json!([])));
        d.insert("youtubeids".into(), m.get("youtubeids").cloned().unwrap_or(json!([])));
        d.insert("created".into(), m.get("created").cloned().unwrap_or(Value::Null));
        d.insert("exampleProjectId".into(), m.get("exampleProjectId").cloned().unwrap_or(json!("")));
        if let Some(deps) = m.get("dependencies").and_then(|v| v.as_array()).filter(|a| !a.is_empty()) {
            d.insert("dependencies".into(), json!(deps));
        }
        for k in ["flags", "tags"] {
            if let Some(a) = m.get(k).and_then(|v| v.as_array()).filter(|a| !a.is_empty()) {
                d.insert(k.into(), json!(a));
            }
        }
        if let Some(r) = m.get("isReleased") {
            d.insert("isReleased".into(), r.clone());
        }
        let version = version_of(name);
        let old = self.newest_version(name) > version;
        let deprecated = name.contains(".Deprecated.");
        d.insert("shortName".into(), json!(short));
        d.insert("namespace".into(), json!(namespace));
        d.insert("nameNoVersion".into(), json!(name_without_version(name)));
        d.insert("shortNameDisplay".into(), json!(name_without_version(short)));
        if version > 0 {
            d.insert("version".into(), json!(version));
        }
        d.insert("hasPublicRepo".into(), json!(true));
        d.insert("oldVersion".into(), json!(old));
        d.insert("hidden".into(), json!(old || deprecated));
        let base = name_without_version(name);
        let mut versions: Vec<(u32, &String)> = self.dirs.keys().filter(|n| name_without_version(n) == base).map(|n| (version_of(n), n)).collect();
        versions.sort();
        let versions: Vec<Value> = versions
            .iter()
            .map(|(v, n)| json!({"name": n, "versionString": if *v == 0 { String::new() } else { format!("_v{}", v) }, "version": v}))
            .collect();
        if let Some(newest) = versions.last() {
            if newest["name"] != json!(name) {
                d.insert("newestVersion".into(), newest.clone());
            }
        }
        d.insert("versions".into(), json!(versions));
        d.insert("allowEdit".into(), json!(false));
        d.insert("opDir".into(), json!({"dir": dir.display().to_string(), "type": "dev"}));
        d.insert("nativeSupport".into(), json!(self.is_native(name)));
        Some(Value::Object(d))
    }

    /// All current (not old, not deprecated) op docs: what the op search lists.
    pub fn all_docs(&self) -> Vec<Value> {
        self.dirs
            .keys()
            .filter(|n| !n.contains(".Deprecated.") && self.newest_version(n) == version_of(n))
            .filter_map(|n| self.doc(n))
            .collect()
    }

    pub fn attachment_files(&self, name: &str) -> Vec<String> {
        let Some(dir) = self.dirs.get(name) else { return vec![] };
        let mut v: Vec<String> = std::fs::read_dir(dir)
            .map(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|f| f.starts_with("att_")).collect())
            .unwrap_or_default();
        v.sort();
        v
    }

    pub fn attachment(&self, name: &str, att: &str) -> Option<String> {
        let dir = self.dirs.get(name)?;
        let file = if att.starts_with("att_") { att.to_string() } else { format!("att_{}", att) };
        std::fs::read_to_string(dir.join(file)).ok()
    }

    /// the op's own source file
    pub fn source(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(self.dirs.get(name)?.join(format!("{}.js", name))).ok()
    }

    /// One op as cables' build wraps it (shared/builder build_util getOpFullCode).
    pub fn op_code(&self, name: &str) -> Option<String> {
        let dir = self.dirs.get(name)?;
        let body = self.source(name)?;
        let meta = self.meta.get(name);
        let mut attachments = vec![];
        let mut binaries = vec![];
        let mut includes = String::new();
        for file in self.attachment_files(name) {
            let path = dir.join(&file);
            if let Some(rest) = file.strip_prefix("att_bin_") {
                let bytes = std::fs::read(&path).unwrap_or_default();
                binaries.push(format!("{}:{}", json!(rest.replace('.', "_")), json!(base64(&bytes))));
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            if file.starts_with("att_inc_") {
                includes += &text;
            }
            attachments.push(format!("{}:{}", json!(file[4..].replace('.', "_")), json!(text)));
        }
        let mut libs = String::new();
        if let Some(deps) = meta.and_then(|m| m.get("dependencies")).and_then(|d| d.as_array()) {
            for d in deps {
                let (Some(t), Some(src)) = (d.get("type").and_then(|v| v.as_str()), d.get("src").and_then(|v| v.as_str())) else { continue };
                if t == "commonjs" {
                    if let Some(rel) = src.strip_prefix("./") {
                        if let Ok(code) = std::fs::read_to_string(dir.join(rel)) {
                            libs += &code;
                            libs += "\n";
                        }
                    }
                }
            }
        }
        let mut out = String::new();
        out += &libs;
        out += &namespaces(name);
        out += &format!("{}=class extends CABLES.Op{{\n", name);
        if !binaries.is_empty() {
            out += &format!("static staticAttachments={{{}}};\n", binaries.join(","));
        }
        out += "constructor(){super(...arguments);const op=this;\n";
        if !binaries.is_empty() {
            out += "const staticAttachments=this.constructor.staticAttachments;\n";
        }
        if !attachments.is_empty() {
            out += &format!("const attachments=op.attachments={{{}}};\n", attachments.join(","));
        }
        out += &includes;
        out += "\n";
        out += &body;
        out += "\n}};\n";
        if let Some(id) = self.id_of(name) {
            out += &format!("CABLES.OPS[{}]={{f:{},objName:{}}};\n", json!(id), name, json!(name));
        }
        Some(out)
    }

    /// ops.core.js: every base op
    pub fn core_bundle(&self) -> String {
        let mut out = String::from("window.Ops=window.Ops||{};var Ops=window.Ops;CABLES.OPS=CABLES.OPS||{};\n");
        for name in self.dirs.keys() {
            if let Some(code) = self.op_code(name) {
                out += &code;
            }
        }
        out
    }
}

fn namespaces(name: &str) -> String {
    let parts: Vec<&str> = name.split('.').collect();
    let mut s = String::new();
    for i in 2..parts.len() {
        let p = parts[..i].join(".");
        s += &format!("{}={}||{{}};\n", p, p);
    }
    s
}

pub fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert_eq!(version_of("Ops.Gl.Texture_v3"), 3);
        assert_eq!(version_of("Ops.Math.Sum"), 0);
        assert_eq!(name_without_version("Ops.Gl.Texture_v3"), "Ops.Gl.Texture");
        assert_eq!(base64(b"ab"), "YWI=");
        assert_eq!(base64(b"abc"), "YWJj");
    }
}
