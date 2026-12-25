use std::collections::HashSet;
use std::path::Path;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use laterna_core::api::command::InternalCommand;
use laterna_core::api::snapshot::ParamValue;
use parking_lot::Mutex;
use serde_json::{json, Value};

use crate::backend::Ctx;
use crate::deps::EditorDeps;
use crate::http::{percent_decode, query, read_below};
use crate::ops::OpCatalog;
use crate::patch_file::{get_patch, save_patch};
use crate::talker::talker;

/// zlib stream with one stored (uncompressed) block, as pako would wrap data
fn zlib_stored(data: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x01, 0x01];
    let n = data.len() as u16;
    out.extend_from_slice(&n.to_le_bytes());
    out.extend_from_slice(&(!n).to_le_bytes());
    out.extend_from_slice(data);
    let (mut a, mut b) = (1u32, 0u32);
    for &x in data {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    out.extend_from_slice(&((b << 16) | a).to_be_bytes());
    out
}

/// Needs the built editor (.deps/editor): skipped without it.
fn ctx(root: &Path) -> Option<(Ctx, laterna_core::api::handle::CommandInbox)> {
    let deps = EditorDeps::find().ok()?;
    let ops = OpCatalog::load(&deps.cables_src, HashSet::from(["Ops.Math.Sum".to_string()])).unwrap();
    let (show, owner) = laterna_core::api::handle::pair();
    Some((Ctx { root: root.to_path_buf(), deps, ops, core_bundle: String::new(), show, settings: Mutex::new(json!({})), settings_file: None }, owner))
}

#[test]
fn patch_roundtrip() {
    let root = std::env::temp_dir().join(format!("cables-editor-test-{}", std::process::id()));
    let dir = root.join("scene");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("patch.json"), r#"{"ops":[{"id":"op1","objName":"Ops.Math.Sum","portsIn":[{"name":"number1","value":2}]}],"settings":{}}"#).unwrap();
    let Some((ctx, saved)) = ctx(&root) else {
        return eprintln!("editor not built, skipped");
    };
    assert!(ctx.ops.len() > 1000, "{} ops", ctx.ops.len());

    // getPatch: the editor finds ops by id
    let p = get_patch(&ctx, "scene");
    let sum_id = ctx.ops.id_of("Ops.Math.Sum").unwrap();
    assert_eq!(p["ops"][0]["opId"], json!(sum_id));
    assert_eq!(p["success"], json!(true));
    assert!(get_patch(&ctx, "../x").get("error").is_some());

    // savePatch: deflated ops from the editor (opId only) come back with objName
    let q = json!({"ops": [{"id": "op1", "opId": sum_id, "portsIn": [{"name": "number1", "value": 5}]}], "ui": {"zoom": 1}});
    let b64 = STANDARD.encode(zlib_stored(q.to_string().as_bytes()));
    let r = save_patch(&ctx, "scene", &json!({"dataB64": b64}));
    assert_eq!(r["msg"], json!("PROJECT_SAVED"), "{}", r);
    assert_eq!(saved.commands().collect::<Vec<_>>(), [InternalCommand::SceneSaved("scene".into()).into()]);
    // a value edited in the editor
    talker(&ctx, "nativeValue", "scene", json!({"op": "op1", "port": "number1", "value": 7}));
    assert_eq!(saved.commands().collect::<Vec<_>>(), [InternalCommand::Live { scene: "scene".into(), param: "port/op1/number1".into(), value: ParamValue::Float(7.0) }.into()]);
    assert!(talker(&ctx, "nativeValue", "scene", json!({"op": "op1", "port": "number1", "value": null})).get("error").is_some(), "no value");
    let written: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("patch.json")).unwrap()).unwrap();
    assert_eq!(written["ops"][0]["objName"], json!("Ops.Math.Sum"));
    assert_eq!(written["ops"][0]["portsIn"][0]["value"], json!(5));
    assert_eq!(written["settings"], json!({}));

    // docs and op info
    let docs = talker(&ctx, "getOpDocsAll", "scene", json!({}));
    let all = docs["opDocs"].as_array().unwrap();
    assert!(all.iter().any(|d| d["name"] == json!("Ops.Math.Sum") && d["nativeSupport"] == json!(true)));
    assert!(!all.iter().any(|d| d["name"] == json!("Ops.Gl.Texture")), "old versions are not listed");
    let info = talker(&ctx, "getOpInfo", "scene", json!({"opName": "Ops.Math.Sum"}));
    assert_eq!(info["warns"], json!([]));
    let _ = std::fs::remove_dir_all(&root);
}

/// CABLES_EDITOR_DUMP=<file> cargo test dump_core_bundle -- --ignored: writes ops.core.js to check it with node --check
#[test]
#[ignore]
fn dump_core_bundle() {
    let Some((ctx, _)) = ctx(Path::new(".")) else {
        return;
    };
    std::fs::write(std::env::var("CABLES_EDITOR_DUMP").unwrap(), ctx.ops.core_bundle()).unwrap();
}

#[test]
fn paths_stay_inside() {
    let root = std::env::temp_dir().join(format!("cn-paths-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let base = root.join("base");
    std::fs::create_dir_all(base.join("a")).unwrap();
    std::fs::write(root.join("secret"), "secret").unwrap();
    std::fs::write(base.join("a/b c+d.png"), "png").unwrap();
    let get = |url: &str| read_below(&base, &percent_decode(url)).map(|d| String::from_utf8(d).unwrap());
    for url in ["a/b%20c+d.png", "a%2fb%20c%2Bd.png", "/a/b%20c+d.png"] {
        assert_eq!(get(url).as_deref(), Some("png"), "{}", url);
    }
    let absolute = root.join("secret").to_string_lossy().replace('/', "%2f");
    for url in ["../secret", "a/../../secret", "%2e%2e/secret", "a/%2E%2e/%2e./secret", "..%2fsecret", "a%2f..%2f..%2fsecret", &absolute, "a", "", "none"] {
        assert_eq!(get(url), None, "{}", url);
    }
    // a link inside is followed, one that leads out is not
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("a/b c+d.png", base.join("in")).unwrap();
        std::os::unix::fs::symlink(root.join("secret"), base.join("out")).unwrap();
        std::os::unix::fs::symlink(&root, base.join("up")).unwrap();
        assert_eq!(get("in").as_deref(), Some("png"));
        assert_eq!(get("out"), None);
        assert_eq!(get("up/secret"), None);
    }
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(query("/a?patch=my%20show&x=1+2%2B3", "patch").as_deref(), Some("my show"));
    assert_eq!(query("/a?patch=my%20show&x=1+2%2B3", "x").as_deref(), Some("1 2+3"));
}
