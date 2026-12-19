//! Layers, as on a mixing desk: eight sets of columns per ME, one of them on the control page and under the controller's
//! pads. Which patch sits where is free (a patch on several layers, gaps); an ME without an own arrangement has its patches
//! one after the other, as many to a layer as it has columns. In the layout:
//! `"layers": {"<ME>": {"cols": 8..16, "slots": [[id | null, …], …], "names": ["…" | "", …]}}` (no "slots": one after the
//! other; patches in columns past "cols" are kept but not shown; no name: the page shows the groups the layer's patches are from).

use serde_json::{json, Map, Value};

use super::pool::{key_by_name, Scene};

pub const LAYERS: usize = 8;
/// columns of a layer; the controller has the first 8
const COLS: std::ops::RangeInclusive<u64> = 8..=16;

/// Per layer, per column: the pool index of its patch. All layers are there, empty ones without columns.
pub type Slots = Vec<Vec<Option<usize>>>;

/// The page's rule (control.html `visible`): the ME's setting, else "*", else by name (key- / lt- on the key rows,
/// the others on PVW / PGM); PGM follows PVW.
pub fn visible(layout: &Value, me: &str, row: &str, e: &Scene) -> bool {
    let row = if row == "pgm" { "pvw" } else { row };
    let own = layout["vis"][me][row][&e.id].as_bool();
    let all = layout["vis"]["*"][row][&e.id].as_bool();
    own.or(all).unwrap_or(if row.starts_with("dsk") { key_by_name(&e.name) } else { !key_by_name(&e.name) })
}

/// The patches with a button on this ME, group by group: the layout's order first, the rest as the pool lists them.
fn in_order(layout: &Value, me: &str, entries: &[Scene], keys: usize) -> Vec<usize> {
    let mut cols: Vec<usize> = layout["order"].as_array().into_iter().flatten().filter_map(|id| entries.iter().position(|e| Some(e.id.as_str()) == id.as_str())).collect();
    for i in 0..entries.len() {
        if !cols.contains(&i) {
            cols.push(i);
        }
    }
    cols.sort_by_key(|&i| entries[i].group);
    let rows: Vec<String> = std::iter::once("pvw".to_string()).chain((1..=keys).map(|k| format!("dsk{}", k))).collect();
    cols.into_iter().filter(|&i| rows.iter().any(|r| visible(layout, me, r, &entries[i]))).collect()
}

/// The layers of an ME (the page has the same: control.html `layersOf`).
pub fn layers(layout: &Value, me: &str, entries: &[Scene], keys: usize) -> Slots {
    let own = &layout["layers"][me];
    let mut all: Slots = match own["slots"].as_array() {
        Some(ls) => ls.iter().map(|l| l.as_array().into_iter().flatten().map(|id| entries.iter().position(|e| Some(e.id.as_str()) == id.as_str())).collect()).collect(),
        None => in_order(layout, me, entries, keys).chunks(own["cols"].as_u64().unwrap_or(*COLS.start()) as usize).map(|c| c.iter().map(|i| Some(*i)).collect()).collect(),
    };
    all.resize(LAYERS, vec![]);
    all
}

/// `"layers"` of a layout from the page or a file, with what is not understood left out.
pub fn clean(v: &Value) -> Map<String, Value> {
    let mut out = Map::new();
    for (me, l) in v.as_object().into_iter().flatten() {
        let cols = l["cols"].as_u64().unwrap_or(*COLS.start()).clamp(*COLS.start(), *COLS.end());
        let mut o = json!({"cols": cols});
        if let Some(ls) = l["slots"].as_array() {
            let slot = |s: &Value| if s.is_string() { s.clone() } else { Value::Null };
            o["slots"] = ls.iter().take(LAYERS).map(|l| l.as_array().into_iter().flatten().take(*COLS.end() as usize).map(slot).collect::<Value>()).collect();
        }
        if let Some(ns) = l["names"].as_array().filter(|ns| ns.iter().any(|n| name(n).is_some())) {
            o["names"] = ns.iter().take(LAYERS).map(|n| json!(name(n).unwrap_or_default())).collect();
        }
        out.insert(me.clone(), o);
    }
    out
}

/// A name from the page: one short line (None: empty, so the usual one).
pub fn name(v: &Value) -> Option<String> {
    let s: String = v.as_str()?.trim().chars().filter(|c| !c.is_control()).take(60).collect();
    (!s.is_empty()).then_some(s)
}

#[cfg(test)]
mod tests {
    use super::super::apc::tests::entry;
    use super::*;

    /// Columns as the page shows them: the layout's order first, backgrounds on PVW / PGM, keys by name on the key rows,
    /// hidden ones left out.
    #[test]
    fn one_after_the_other() {
        let es = [entry("g/01-a"), entry("g/02-lt-x"), entry("g/03-b"), entry("g/04-c")];
        let layout = json!({"order": ["g/03-b"], "vis": {"LED": {"pvw": {"g/04-c": false}}, "*": {"pvw": {"g/01-a": false}}}});
        assert_eq!(in_order(&layout, "LED", &es, 2), vec![2, 1], "03-b first; 01-a hidden on *, 04-c on LED; the key on its rows");
        assert_eq!(in_order(&layout, "LED", &es, 0), vec![2], "no key rows: the key has no button");
        assert_eq!(in_order(&layout, "STAGE", &es, 0), vec![2, 3]);
        let mut two = [entry("a/x"), entry("a/y"), entry("b/z")];
        (two[0].group, two[2].group) = (1, 1);
        assert_eq!(in_order(&json!({"order": ["b/z"]}), "LED", &two, 0), vec![1, 2, 0], "group by group, as on the page");

        let many: Vec<Scene> = (0..20).map(|i| entry(&format!("g/{:02}", i))).collect();
        let l = layers(&json!({}), "LED", &many, 0);
        assert_eq!((l.len(), l[0].len(), l[1][0], l[2].len(), l[3].len()), (LAYERS, 8, Some(8), 4, 0));
        assert_eq!(layers(&json!({"layers": {"LED": {"cols": 12}}}), "LED", &many, 0)[1].len(), 8);
    }

    #[test]
    fn arranged() {
        let es = [entry("a"), entry("b")];
        let layers_of = |v: Value| layers(&json!({"layers": clean(&v)}), "LED", &es, 0);
        let l = layers_of(json!({"LED": {"cols": 99, "slots": [["b", null, "gone", "a"], ["b"]]}}));
        assert_eq!(l[0], [Some(1), None, None, Some(0)], "gaps stay, a patch that is gone leaves one");
        assert_eq!(l[1], [Some(1)], "on two layers");
        assert_eq!(clean(&json!({"LED": {"cols": 99}}))["LED"], json!({"cols": 16}));
        let far = json!({"cols": 8, "slots": [[null, null, null, null, null, null, null, null, null, "a"]]});
        assert_eq!(clean(&json!({"LED": far}))["LED"], far, "fewer columns: what is further right is kept");
        assert_eq!(clean(&json!({"LED": {"names": [" Opener ", 3, ""]}}))["LED"], json!({"cols": 8, "names": ["Opener", "", ""]}));
        assert_eq!(clean(&json!({"LED": {"names": ["", " "]}}))["LED"], json!({"cols": 8}));
    }
}
