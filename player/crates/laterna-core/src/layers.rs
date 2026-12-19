//! Layers, as on a mixing desk: eight sets of columns per ME, one of them on the control page and under the controller's
//! pads. Which scene sits where is free (a scene on several layers, gaps); an ME without an own arrangement has its scenes
//! one after the other, as many to a layer as it has columns. In the state:
//! `"layers": {"<ME>": {"cols": 8..16, "slots": [[id | null, …], …], "names": ["…" | "", …]}}` (no "slots": one after the
//! other; scenes in columns past "cols" are kept but not shown; no name: the page shows the groups the layer's scenes are from).

use serde_json::Value;

use crate::catalog::Scene;
use crate::show_state::{MeLayers, ShowState};

pub const LAYERS: usize = 8;
/// columns of a layer; the controller has the first 8
pub const COLS: std::ops::RangeInclusive<u64> = 8..=16;

/// Per layer, per column: the catalog index of its scene. All layers are there, empty ones without columns.
pub type Slots = Vec<Vec<Option<usize>>>;

/// The scenes with a button on this ME, group by group: the state's order first, the rest as the catalog lists them.
fn in_order(state: &ShowState, me: &str, scenes: &[Scene], keys: usize) -> Vec<usize> {
    let mut cols: Vec<usize> = state.order.iter().filter_map(|id| scenes.iter().position(|e| e.id == *id)).collect();
    for i in 0..scenes.len() {
        if !cols.contains(&i) {
            cols.push(i);
        }
    }
    cols.sort_by_key(|&i| scenes[i].group);
    let rows: Vec<String> = std::iter::once("pvw".to_string()).chain((1..=keys).map(|k| format!("dsk{}", k))).collect();
    cols.into_iter().filter(|&i| rows.iter().any(|r| state.visible(me, r, &scenes[i]))).collect()
}

/// The layers of an ME (the page has the same: control.html `layersOf`).
pub fn layers(state: &ShowState, me: &str, scenes: &[Scene], keys: usize) -> Slots {
    let own = state.layers.get(me);
    let mut all: Slots = match own.and_then(|l| l.slots.as_ref()) {
        Some(ls) => ls.iter().map(|l| l.iter().map(|id| id.as_ref().and_then(|id| scenes.iter().position(|e| e.id == *id))).collect()).collect(),
        None => in_order(state, me, scenes, keys).chunks(own.map_or(*COLS.start(), |l| l.cols) as usize).map(|c| c.iter().map(|i| Some(*i)).collect()).collect(),
    };
    all.resize(LAYERS, vec![]);
    all
}

/// An ME's layers with what is not understood left out.
pub fn clean(l: &mut MeLayers) {
    l.cols = l.cols.clamp(*COLS.start(), *COLS.end());
    if let Some(ls) = &mut l.slots {
        ls.truncate(LAYERS);
        for l in ls.iter_mut() {
            l.truncate(*COLS.end() as usize);
        }
    }
    l.names = l.names.take().filter(|ns| ns.iter().any(|n| clean_name(n).is_some())).map(|ns| ns.iter().take(LAYERS).map(|n| Value::String(clean_name(n).unwrap_or_default())).collect());
}

/// A name from the page: one short line (None: empty, so the usual one).
pub fn clean_name(v: &Value) -> Option<String> {
    let s: String = v.as_str()?.trim().chars().filter(|c| !c.is_control()).take(60).collect();
    (!s.is_empty()).then_some(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn entry(id: &str) -> Scene {
        Scene { id: id.into(), name: id.rsplit('/').next().unwrap().into(), group: 0, file: Default::default() }
    }

    fn state(v: Value) -> ShowState {
        ShowState::from_json(&v).unwrap()
    }

    /// Columns as the page shows them: the state's order first, backgrounds on PVW / PGM, keys by name on the key rows,
    /// hidden ones left out.
    #[test]
    fn one_after_the_other() {
        let es = [entry("g/01-a"), entry("g/02-lt-x"), entry("g/03-b"), entry("g/04-c")];
        let s = state(json!({"order": ["g/03-b"], "vis": {"LED": {"pvw": {"g/04-c": false}}, "*": {"pvw": {"g/01-a": false}}}}));
        assert_eq!(in_order(&s, "LED", &es, 2), vec![2, 1], "03-b first; 01-a hidden on *, 04-c on LED; the key on its rows");
        assert_eq!(in_order(&s, "LED", &es, 0), vec![2], "no key rows: the key has no button");
        assert_eq!(in_order(&s, "STAGE", &es, 0), vec![2, 3]);
        let mut two = [entry("a/x"), entry("a/y"), entry("b/z")];
        (two[0].group, two[2].group) = (1, 1);
        assert_eq!(in_order(&state(json!({"order": ["b/z"]})), "LED", &two, 0), vec![1, 2, 0], "group by group, as on the page");

        let many: Vec<Scene> = (0..20).map(|i| entry(&format!("g/{:02}", i))).collect();
        let l = layers(&ShowState::default(), "LED", &many, 0);
        assert_eq!((l.len(), l[0].len(), l[1][0], l[2].len(), l[3].len()), (LAYERS, 8, Some(8), 4, 0));
        assert_eq!(layers(&state(json!({"layers": {"LED": {"cols": 12}}})), "LED", &many, 0)[1].len(), 8);
    }

    #[test]
    fn arranged() {
        let es = [entry("a"), entry("b")];
        let layers_of = |v: Value| layers(&state(json!({"layers": v})), "LED", &es, 0);
        let l = layers_of(json!({"LED": {"cols": 99, "slots": [["b", null, "gone", "a"], ["b"]]}}));
        assert_eq!(l[0], [Some(1), None, None, Some(0)], "gaps stay, a scene that is gone leaves one");
        assert_eq!(l[1], [Some(1)], "on two layers");
        let cleaned = |v: Value| state(json!({"layers": {"LED": v}})).to_json()["layers"]["LED"].clone();
        assert_eq!(cleaned(json!({"cols": 99})), json!({"cols": 16}));
        let far = json!({"cols": 8, "slots": [[null, null, null, null, null, null, null, null, null, "a"]]});
        assert_eq!(cleaned(far.clone()), far, "fewer columns: what is further right is kept");
        assert_eq!(cleaned(json!({"names": [" Opener ", 3, ""]})), json!({"cols": 8, "names": ["Opener", "", ""]}));
        assert_eq!(cleaned(json!({"names": ["", " "]})), json!({"cols": 8}));
    }
}
