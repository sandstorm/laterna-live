//! An op's doc as the editor lists it (doc_util.buildOpDocs + makeImportable + makeReadable + addVersionInfoToOps).

use serde_json::{json, Map, Value};

use super::names::{name_without_version, version_of};
use super::OpCatalog;

impl OpCatalog {
    /// doc_util.buildOpDocs + makeImportable + makeReadable + addVersionInfoToOps for one op
    pub fn doc(&self, name: &str) -> Option<Value> {
        let meta = self.meta.get(name)?;
        let id = meta.get("id")?.clone();
        let parts: Vec<&str> = name.split('.').collect();
        let short = parts.last().copied().unwrap_or("");
        let namespace = parts[..parts.len() - 1].join(".");
        let mut doc = Map::new();
        doc.insert("name".into(), json!(name));
        let dir = &self.dirs[name];
        let md = std::fs::read_to_string(dir.join(format!("{}.md", name))).unwrap_or_default();
        doc.insert("content".into(), json!(md));
        doc.insert("attachmentFiles".into(), json!(self.attachment_files(name)));
        doc.insert("summary".into(), meta.get("summary").cloned().unwrap_or(json!("")));
        doc.insert("id".into(), id);
        for k in ["layout", "ports", "docs", "license", "credits", "coreLibs", "issues", "caniusequery", "cloneOf"] {
            if let Some(v) = meta.get(k) {
                doc.insert(k.into(), v.clone());
            }
        }
        doc.insert("authorName".into(), meta.get("authorName").cloned().unwrap_or(json!("unknown")));
        doc.insert("hasExample".into(), json!(meta.get("exampleProjectId").and_then(|v| v.as_str()).is_some_and(|s| !s.is_empty())));
        doc.insert("libs".into(), meta.get("libs").cloned().unwrap_or(json!([])));
        doc.insert("youtubeids".into(), meta.get("youtubeids").cloned().unwrap_or(json!([])));
        doc.insert("created".into(), meta.get("created").cloned().unwrap_or(Value::Null));
        doc.insert("exampleProjectId".into(), meta.get("exampleProjectId").cloned().unwrap_or(json!("")));
        if let Some(deps) = meta.get("dependencies").and_then(|v| v.as_array()).filter(|a| !a.is_empty()) {
            doc.insert("dependencies".into(), json!(deps));
        }
        for k in ["flags", "tags"] {
            if let Some(a) = meta.get(k).and_then(|v| v.as_array()).filter(|a| !a.is_empty()) {
                doc.insert(k.into(), json!(a));
            }
        }
        if let Some(released) = meta.get("isReleased") {
            doc.insert("isReleased".into(), released.clone());
        }
        let version = version_of(name);
        let old = self.newest_version(name) > version;
        let deprecated = name.contains(".Deprecated.");
        doc.insert("shortName".into(), json!(short));
        doc.insert("namespace".into(), json!(namespace));
        doc.insert("nameNoVersion".into(), json!(name_without_version(name)));
        doc.insert("shortNameDisplay".into(), json!(name_without_version(short)));
        if version > 0 {
            doc.insert("version".into(), json!(version));
        }
        doc.insert("hasPublicRepo".into(), json!(true));
        doc.insert("oldVersion".into(), json!(old));
        doc.insert("hidden".into(), json!(old || deprecated));
        let versions = self.versions(name);
        if let Some(newest) = versions.last() {
            if newest["name"] != json!(name) {
                doc.insert("newestVersion".into(), newest.clone());
            }
        }
        doc.insert("versions".into(), json!(versions));
        doc.insert("allowEdit".into(), json!(false));
        doc.insert("opDir".into(), json!({"dir": dir.display().to_string(), "type": "dev"}));
        doc.insert("nativeSupport".into(), json!(self.is_native(name)));
        Some(Value::Object(doc))
    }

    /// Every version of the op, oldest first, as {name, versionString, version}.
    fn versions(&self, name: &str) -> Vec<Value> {
        let base = name_without_version(name);
        let mut versions: Vec<(u32, &String)> =
            self.dirs.keys().filter(|n| name_without_version(n) == base).map(|n| (version_of(n), n)).collect();
        versions.sort();
        versions
            .iter()
            .map(|(v, n)| {
                let version_string = if *v == 0 { String::new() } else { format!("_v{}", v) };
                json!({"name": n, "versionString": version_string, "version": v})
            })
            .collect()
    }
}
