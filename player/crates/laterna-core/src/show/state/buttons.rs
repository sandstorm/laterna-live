//! `Buttons`: which scenes have a button on which row of the grid, as the operator set it: for one ME or for all
//! (`ButtonScope`), per row (`Row`). What is not set goes by role.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use laterna_show_types::ids::{DskId, MeName, SceneId};
use laterna_show_types::ids::MAX_DSKS;
use super::scene_look::Role;

/// For which MEs a button setting holds. As JSON (a key): "*" or the ME's name.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum ButtonScope {
    /// every ME without a setting of its own
    All,
    Me(MeName),
}

impl ButtonScope {
    fn parse(s: &str) -> ButtonScope {
        match s {
            "*" => ButtonScope::All,
            me => ButtonScope::Me(MeName(me.to_string())),
        }
    }

    fn name(&self) -> &str {
        match self {
            ButtonScope::All => "*",
            ButtonScope::Me(me) => me.as_str(),
        }
    }
}

/// A row of the grid. As JSON (a key): "pvw", "pgm", "dsk1".."dsk8".
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Row {
    Pvw,
    /// follows PVW (a setting for PGM is not looked at)
    Pgm,
    Dsk(DskId),
}

impl Row {
    pub fn parse(s: &str) -> Option<Row> {
        match s {
            "pvw" => Some(Row::Pvw),
            "pgm" => Some(Row::Pgm),
            _ => {
                let n = s.strip_prefix("dsk")?.parse::<usize>().ok().filter(|n| (1..=MAX_DSKS).contains(n))?;
                Some(Row::Dsk(DskId(n as u8 - 1)))
            }
        }
    }

    pub fn name(self) -> String {
        match self {
            Row::Pvw => "pvw".into(),
            Row::Pgm => "pgm".into(),
            Row::Dsk(dsk) => dsk.name(),
        }
    }
}

/// The scenes' buttons as set: scope, row, scene, shown or hidden. Its JSON: `{"*": {"pvw": {"g/a": false}}, "LED":
/// {"dsk1": {"g/b": true}}}`; a row name that is none is left out (logged).
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(from = "ButtonsJson", into = "ButtonsJson")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(as = "ButtonsJson"))]
pub struct Buttons(BTreeMap<ButtonScope, BTreeMap<Row, BTreeMap<SceneId, bool>>>);

/// `Buttons` as JSON: scope ("*" or an ME), row, scene.
type ButtonsJson = BTreeMap<String, BTreeMap<String, BTreeMap<SceneId, bool>>>;

impl From<ButtonsJson> for Buttons {
    fn from(json: ButtonsJson) -> Buttons {
        let rows = |rows: BTreeMap<String, BTreeMap<SceneId, bool>>| {
            let known = |(row, scenes): (String, BTreeMap<SceneId, bool>)| match Row::parse(&row) {
                Some(row) => Some((row, scenes)),
                None => {
                    log::warn!("buttons: row \"{}\" left out (pvw, pgm, dsk1..dsk{})", row, MAX_DSKS);
                    None
                }
            };
            rows.into_iter().filter_map(known).collect()
        };
        Buttons(json.into_iter().map(|(scope, by_row)| (ButtonScope::parse(&scope), rows(by_row))).collect())
    }
}

impl From<Buttons> for ButtonsJson {
    fn from(buttons: Buttons) -> ButtonsJson {
        let rows = |rows: BTreeMap<Row, _>| rows.into_iter().map(|(row, scenes)| (row.name(), scenes)).collect();
        buttons.0.into_iter().map(|(scope, by_row)| (scope.name().to_string(), rows(by_row))).collect()
    }
}

impl Buttons {
    /// Whether `scene` (of `role`) has a button on `row` of ME `me`: the ME's setting, else "*", else by role (keys
    /// on the DSK rows, backgrounds on PVW / PGM); PGM follows PVW.
    pub fn shown(&self, me: &MeName, row: Row, scene: &SceneId, role: Role) -> bool {
        let row = if row == Row::Pgm { Row::Pvw } else { row };
        let set_for = |scope: &ButtonScope| self.0.get(scope).and_then(|rows| rows.get(&row)).and_then(|scenes| scenes.get(scene)).copied();
        let by_role = matches!(row, Row::Dsk(_)) == (role == Role::Key);
        set_for(&ButtonScope::Me(me.clone())).or(set_for(&ButtonScope::All)).unwrap_or(by_role)
    }

    /// These MEs (old name, new name) keep their settings.
    pub fn with_mes_renamed(mut self, renamed: &[(MeName, MeName)]) -> Buttons {
        let moved: Vec<_> = renamed.iter().filter_map(|(old, new)| Some((ButtonScope::Me(new.clone()), self.0.remove(&ButtonScope::Me(old.clone()))?))).collect();
        self.0.extend(moved);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn set_for_the_me_else_for_all_else_by_role() {
        crate::testing::capture_log();
        let b: Buttons = serde_json::from_value(json!({"*": {"pvw": {"a": false}}, "LED": {"pvw": {"a": true}, "evil": {"a": true}}})).unwrap();
        assert!(b.shown(&"LED".into(), Row::Pgm, &"a".into(), Role::Background), "the ME's own; PGM follows PVW");
        assert!(!b.shown(&"STAGE".into(), Row::Pvw, &"a".into(), Role::Background), "\"*\"");
        assert!(b.shown(&"STAGE".into(), Row::Dsk(DskId(7)), &"k".into(), Role::Key) && !b.shown(&"STAGE".into(), Row::Pvw, &"k".into(), Role::Key), "a key");
        assert_eq!(serde_json::to_value(&b).unwrap(), json!({"*": {"pvw": {"a": false}}, "LED": {"pvw": {"a": true}}}), "a row that is none left out");
        assert_eq!((Row::parse("dsk8"), Row::parse("dsk9")), (Some(Row::Dsk(DskId(7))), None));
        let renamed = b.with_mes_renamed(&[("LED".into(), "WALL".into())]);
        assert!(renamed.shown(&"WALL".into(), Row::Pvw, &"a".into(), Role::Background));
    }
}
