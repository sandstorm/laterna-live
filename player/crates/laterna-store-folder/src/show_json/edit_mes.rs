//! `edit_mes`: show.json with the MEs asked for. What else an ME has stays; its outputs, its surfaces and the reference
//! follow a new name; those of a removed ME go.

use serde_json::{json, Map, Value};
use laterna_core::show::config::MeName;

const MAX_MES: usize = 8;
const SIZES: std::ops::RangeInclusive<u64> = 16..=8192;
const MAX_NAME: usize = 24;

/// An ME as asked for, and the name it has in show.json now (None: a new one).
struct Renaming {
    was: Option<String>,
    name: String,
}

/// show.json with these MEs (`[{"was": its name now or null, "name", "width", "height", "dsks", "frameRate"}]`; null: not
/// set), and the renamed ones (old, new).
pub(super) fn edit_mes(show: &Value, mes: &Value) -> Result<(Value, Vec<(MeName, MeName)>), String> {
    let old_mes = show["mes"].as_array().cloned().unwrap_or_default();
    let asked = mes.as_array().filter(|m| !m.is_empty()).ok_or("at least one ME")?;
    if asked.len() > MAX_MES {
        return Err(format!("at most {} MEs", MAX_MES));
    }
    let mut new_mes: Vec<Value> = vec![];
    let mut renamings: Vec<Renaming> = vec![];
    for me in asked {
        let renaming = check_name(me, &renamings)?;
        new_mes.push(Value::Object(edited_me(me, &renaming, &old_mes)?));
        renamings.push(renaming);
    }
    let mut edited = show.clone();
    edited["mes"] = Value::Array(new_mes);
    follow_outputs(&mut edited, &old_mes, &renamings);
    follow_surfaces(&mut edited, &renamings);
    follow_reference(&mut edited, &renamings);
    let renamed = renamings.into_iter().filter_map(|r| r.was.filter(|was| *was != r.name).map(|was| (MeName(was), MeName(r.name)))).collect();
    Ok((edited, renamed))
}

/// The ME's name, trimmed: 1 to `MAX_NAME` characters, not a word show.json reserves, not taken.
fn check_name(me: &Value, taken: &[Renaming]) -> Result<Renaming, String> {
    let name = me["name"].as_str().unwrap_or_default().trim().to_string();
    if name.is_empty() || name.chars().count() > MAX_NAME || name == "*" || name == "internal" {
        return Err(format!("\"{}\": an ME's name has 1 to {} characters", name, MAX_NAME));
    }
    if taken.iter().any(|r| r.name == name) {
        return Err(format!("two MEs are called {}", name));
    }
    Ok(Renaming { was: me["was"].as_str().map(String::from), name })
}

/// The ME's object in show.json: the old one (if it was there) with the new name, size, DSKs and frame rate.
fn edited_me(me: &Value, renaming: &Renaming, old_mes: &[Value]) -> Result<Map<String, Value>, String> {
    let mut fields = match &renaming.was {
        Some(was) => old_mes.iter().find(|o| name_of(o) == *was).and_then(|o| o.as_object().cloned()).ok_or(format!("there is no ME {} any more", was))?,
        None => Map::new(),
    };
    fields.insert("name".into(), json!(renaming.name));
    for key in ["width", "height"] {
        let size = me[key].as_u64().filter(|v| SIZES.contains(v)).ok_or(format!("{}: {} is {} to {}", renaming.name, key, SIZES.start(), SIZES.end()))?;
        fields.insert(key.into(), json!(size));
    }
    for key in ["dsks", "frameRate"] {
        match &me[key] {
            Value::Null => fields.remove(key),
            value => fields.insert(key.into(), value.clone()),
        };
    }
    Ok(fields)
}

fn name_of(me: &Value) -> String {
    me["name"].as_str().unwrap_or_default().to_string()
}

/// The new name of the ME called `old` (None: removed).
fn new_name(renamings: &[Renaming], old: &str) -> Option<String> {
    renamings.iter().find(|r| r.was.as_deref() == Some(old)).map(|r| r.name.clone())
}

/// The outputs on the ME's new name; those of a removed ME go, the multiview's stay. One without an "me" was the only ME's.
fn follow_outputs(show: &mut Value, old_mes: &[Value], renamings: &[Renaming]) {
    let Some(outputs) = show["outputs"].as_array_mut() else { return };
    let only_me = (old_mes.len() == 1).then(|| name_of(&old_mes[0]));
    outputs.retain_mut(|output| {
        if output["multiview"] == json!(true) {
            return true;
        }
        let me = output["me"].as_str().map(String::from).or(only_me.clone());
        match me.and_then(|me| new_name(renamings, &me)) {
            Some(name) => {
                output["me"] = json!(name);
                true
            }
            None => false,
        }
    });
}

/// The surfaces on their ME's new name; those of a removed ME go.
fn follow_surfaces(show: &mut Value, renamings: &[Renaming]) {
    let Some(surfaces) = show["surfaces"].as_array_mut() else { return };
    surfaces.retain_mut(|surface| match surface["me"].as_str().and_then(|me| new_name(renamings, me)) {
        Some(name) => {
            surface["me"] = json!(name);
            true
        }
        None => false,
    });
}

/// The reference on its ME's new name; gone with its ME.
fn follow_reference(show: &mut Value, renamings: &[Renaming]) {
    let Some(me) = show["reference"].as_str().filter(|c| *c != "internal").map(String::from) else { return };
    match new_name(renamings, &me) {
        Some(name) => show["reference"] = json!(name),
        None => {
            show.as_object_mut().unwrap().remove("reference");
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::show_json::parse::parse;
    use std::path::Path;

    pub(in crate::show_json) fn me_show() -> Value {
        json!({"reference": "STAGE", "groups": [{"folder": "g"}], "mes": [
            {"name": "STAGE", "width": 1920, "height": 1080, "dsks": 2}, {"name": "LED", "width": 768, "height": 256}],
            "outputs": [{"window": {"id": 1, "display": 1, "fullScreen": true}, "me": "STAGE"}, {"window": {"id": 2}, "multiview": true}, {"decklink": "2:1080p50:fill", "me": "STAGE"}, {"syphon": "wall", "me": "LED"}],
            "surfaces": [{"id": 1, "name": "Stage", "me": "STAGE"}, {"id": 2, "name": "Wall", "me": "LED", "feed": "clean"}]})
    }

    #[test]
    fn mes_added_renamed_removed() {
        let stage = json!({"was": "STAGE", "name": " MAIN ", "width": 1920, "height": 1080, "dsks": 4, "frameRate": null});
        let (v, renamed) = edit_mes(&me_show(), &json!([stage, {"was": null, "name": "WALL", "width": 512, "height": 512, "dsks": 0, "frameRate": 25}])).unwrap();
        assert_eq!(v["mes"][0], json!({"name": "MAIN", "width": 1920, "height": 1080, "dsks": 4}));
        assert_eq!(v["mes"][1], json!({"name": "WALL", "width": 512, "height": 512, "dsks": 0, "frameRate": 25}));
        assert_eq!(v["outputs"], json!([{"window": {"id": 1, "display": 1, "fullScreen": true}, "me": "MAIN"}, {"window": {"id": 2}, "multiview": true}, {"decklink": "2:1080p50:fill", "me": "MAIN"}]), "LED's went with it");
        assert_eq!((v["reference"].as_str(), renamed), (Some("MAIN"), vec![(MeName::from("STAGE"), MeName::from("MAIN"))]));
        assert_eq!(v["surfaces"], json!([{"id": 1, "name": "Stage", "me": "MAIN"}]), "LED's went with it");
        parse(Path::new("/x"), v).unwrap();
        let (v, _) = edit_mes(&me_show(), &json!([{"was": "LED", "name": "LED", "width": 768, "height": 256}])).unwrap();
        assert!(v.get("reference").is_none(), "its ME is gone");
    }

    /// An ME may have another size than its DeckLink outputs send: they scale it.
    #[test]
    fn size_and_dsks_checked() {
        let (v, _) = edit_mes(&me_show(), &json!([{"was": "STAGE", "name": "STAGE", "width": 1280, "height": 720}])).unwrap();
        parse(Path::new("/x"), v).unwrap();
        let (v, _) = edit_mes(&me_show(), &json!([{"was": "LED", "name": "LED", "width": 768, "height": 256, "dsks": 99}])).unwrap();
        assert!(parse(Path::new("/x"), v).unwrap_err().contains("at most"));
    }

    #[test]
    fn mes_refused() {
        let me = |name: &str, w: i64| json!({"name": name, "width": w, "height": 100});
        for (mes, why) in [(json!([]), "at least one"), (json!([me("A", 100), me("A ", 100)]), "two MEs"), (json!([me(" ", 100)]), "name"), (json!([me("A", 9)]), "width"), (json!([{"was": "X", "name": "X", "width": 100, "height": 100}]), "no ME X")] {
            assert!(edit_mes(&me_show(), &mes).unwrap_err().contains(why), "{}", mes);
        }
    }
}
