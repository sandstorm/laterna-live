//! Banks, as on a mixing desk: eight sets of columns per ME, one of them on control surfaces at a time. Which scene
//! sits where is free (a scene on several banks, gaps); an ME without an arrangement of its own has its scenes one
//! after the other, as many to a bank as it has columns. In the state:
//! `"banks": {"<ME>": {"cols": 8..16, "slots": [[id | null, …], …], "names": ["…" | "", …]}}` (no "slots": one after
//! the other; scenes in columns past "cols" are kept but not shown; no name: named after the groups of its scenes).

use crate::show::config::MeName;
use crate::show::ids::{DskId, SceneId};
use crate::show::catalog::Scene;
use crate::show::state::{MeBanks, Row, ShowState};

pub const BANKS: usize = 8;
/// columns of a bank; the controller has 8 of them at a time
pub const COLS: std::ops::RangeInclusive<u64> = 8..=16;

/// Per bank, per column: the catalog index of its scene. All banks are there, empty ones without columns.
pub type Slots = Vec<Vec<Option<usize>>>;

/// The scenes with a button on this ME, group by group: the state's order first, the rest as the catalog lists them.
fn in_order(state: &ShowState, me: &MeName, scenes: &[Scene], dsks: usize) -> Vec<usize> {
    let mut columns: Vec<usize> = state.arrangement().order.iter().filter_map(|id| index_of(scenes, id)).collect();
    for index in 0..scenes.len() {
        if !columns.contains(&index) {
            columns.push(index);
        }
    }
    columns.sort_by_key(|&index| scenes[index].group);
    let rows: Vec<Row> = std::iter::once(Row::Pvw).chain((0..dsks).map(|k| Row::Dsk(DskId(k as u8)))).collect();
    columns.into_iter().filter(|&index| rows.iter().any(|&row| state.visible(me, row, &scenes[index].id))).collect()
}

fn index_of(scenes: &[Scene], scene: &SceneId) -> Option<usize> {
    scenes.iter().position(|known| known.id == *scene)
}

/// How many columns the banks of an ME have.
pub fn columns(state: &ShowState, me: &MeName) -> usize {
    state.arrangement().banks.get(me).map_or(*COLS.start(), |banks| banks.cols) as usize
}

/// The banks of an ME (the page has the same: operate/banks.js `banksOf`).
pub fn banks(state: &ShowState, me: &MeName, scenes: &[Scene], dsks: usize) -> Slots {
    let own = state.arrangement().banks.get(me);
    let mut all: Slots = match own.and_then(|banks| banks.slots.as_ref()) {
        Some(arranged) => arranged.iter().map(|bank| bank.iter().map(|id| id.as_ref().and_then(|id| index_of(scenes, id))).collect()).collect(),
        None => {
            in_order(state, me, scenes, dsks).chunks(columns(state, me)).map(|bank| bank.iter().copied().map(Some).collect()).collect()
        }
    };
    all.resize(BANKS, vec![]);
    all
}

/// An ME's banks with what is not understood left out.
pub fn cleaned(banks: MeBanks) -> MeBanks {
    let slots = banks.slots.map(|arranged| arranged.into_iter().take(BANKS).map(|bank| bank.into_iter().take(*COLS.end() as usize).collect()).collect());
    let names: Vec<String> = banks.names.iter().take(BANKS).map(|name| clean_name(name).unwrap_or_default()).collect();
    let names = if names.iter().all(String::is_empty) { vec![] } else { names };
    MeBanks { cols: banks.cols.clamp(*COLS.start(), *COLS.end()), slots, names }
}

/// A name from the page: one short line (None: empty, so the usual one).
pub fn clean_name(name: &str) -> Option<String> {
    let line: String = name.trim().chars().filter(|c| !c.is_control()).take(60).collect();
    (!line.is_empty()).then_some(line)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn entry(id: &str) -> Scene {
        Scene { id: id.into(), name: id.rsplit('/').next().unwrap().into(), group: 0, file: Default::default() }
    }

    fn state(arrangement: Value, scenes: Value) -> ShowState {
        ShowState::from_json(&json!({"version": 4, "arrangement": arrangement, "scenes": scenes})).unwrap()
    }

    /// Columns as the page shows them: the state's order first, backgrounds on PVW / PGM, keys on the DSK rows,
    /// hidden ones left out.
    #[test]
    fn one_after_the_other() {
        let es = [entry("g/01-a"), entry("g/02-lt-x"), entry("g/03-b"), entry("g/04-c")];
        let s = state(json!({"order": ["g/03-b"], "buttons": {"LED": {"pvw": {"g/04-c": false}}, "*": {"pvw": {"g/01-a": false}}}}), json!({"g/02-lt-x": {"role": "key"}}));
        assert_eq!(in_order(&s, &"LED".into(), &es, 2), vec![2, 1], "03-b first; 01-a hidden on *, 04-c on LED; the key on its rows");
        assert_eq!(in_order(&s, &"LED".into(), &es, 0), vec![2], "no key rows: the key has no button");
        assert_eq!(in_order(&s, &"STAGE".into(), &es, 0), vec![2, 3]);
        let mut two = [entry("a/x"), entry("a/y"), entry("b/z")];
        (two[0].group, two[2].group) = (1, 1);
        assert_eq!(in_order(&state(json!({"order": ["b/z"]}), json!({})), &"LED".into(), &two, 0), vec![1, 2, 0], "group by group, as on the page");

        let many: Vec<Scene> = (0..20).map(|i| entry(&format!("g/{:02}", i))).collect();
        let l = banks(&ShowState::default(), &"LED".into(), &many, 0);
        assert_eq!((l.len(), l[0].len(), l[1][0], l[2].len(), l[3].len()), (BANKS, 8, Some(8), 4, 0));
        assert_eq!(banks(&state(json!({"banks": {"LED": {"cols": 12}}}), json!({})), &"LED".into(), &many, 0)[1].len(), 8);
    }

    #[test]
    fn arranged() {
        let es = [entry("a"), entry("b")];
        let banks_of = |v: Value| banks(&state(json!({"banks": v}), json!({})), &"LED".into(), &es, 0);
        let l = banks_of(json!({"LED": {"cols": 99, "slots": [["b", null, "gone", "a"], ["b"]]}}));
        assert_eq!(l[0], [Some(1), None, None, Some(0)], "gaps stay, a scene that is gone leaves one");
        assert_eq!(l[1], [Some(1)], "on two banks");
        let cleaned = |v: Value| state(json!({"banks": {"LED": v}}), json!({})).to_json()["arrangement"]["banks"]["LED"].clone();
        assert_eq!(cleaned(json!({"cols": 99})), json!({"cols": 16}));
        let far = json!({"cols": 8, "slots": [[null, null, null, null, null, null, null, null, null, "a"]]});
        assert_eq!(cleaned(far.clone()), far, "fewer columns: what is further right is kept");
        assert_eq!(cleaned(json!({"names": [" Opener ", "", ""]})), json!({"cols": 8, "names": ["Opener", "", ""]}));
        assert_eq!(cleaned(json!({"names": ["", " "]})), json!({"cols": 8}));
    }
}
