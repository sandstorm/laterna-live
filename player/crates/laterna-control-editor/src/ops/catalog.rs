//! `OpCatalog`: the base ops of the cables checkout by name and id, their files and attachments.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::names::{name_without_version, version_of};

/// The base ops, read once.
pub struct OpCatalog {
    /// op name -> its folder
    pub(super) dirs: BTreeMap<String, PathBuf>,
    /// op name -> its json (id, layout, docs, ...)
    pub(super) meta: HashMap<String, Value>,
    pub id_to_name: HashMap<String, String>,
    pub(super) native: HashSet<String>,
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

    pub(super) fn newest_version(&self, name: &str) -> u32 {
        let base = name_without_version(name);
        self.dirs.keys().filter(|n| name_without_version(n) == base).map(|n| version_of(n)).max().unwrap_or(0)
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
