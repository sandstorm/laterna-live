//! `Arrangement`: how the grid is laid out, as the page edits it as a whole (arrange, ⚙): the columns' order, the
//! buttons on the rows (`Buttons`), each ME's banks (`MeBanks`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::api::command::SceneId;
use crate::show::banks;
use crate::show::config::MeName;
use super::buttons::Buttons;

/// How the grid is laid out. Its JSON: `{"order": [id], "buttons": {…}, "banks": {ME: {"cols", "slots", "names"}}}`,
/// every field may be left out.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Arrangement {
    /// the columns' order (the scenes not named follow as the catalog lists them)
    pub order: Vec<SceneId>,
    /// the buttons as set (the rest by role)
    pub buttons: Buttons,
    /// an ME's own banks (an ME not named: its scenes one after the other)
    pub banks: BTreeMap<MeName, MeBanks>,
}

/// An ME's banks: columns per bank, the scenes in them (None: one after the other), their names.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct MeBanks {
    /// columns per bank, 8..=16
    #[serde(default = "first_cols")]
    pub cols: u64,
    /// per bank, per column: its scene (None: a gap); None: the scenes one after the other
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slots: Option<Vec<Vec<Option<SceneId>>>>,
    /// per bank (empty: named after the groups of its scenes)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub names: Vec<String>,
}

fn first_cols() -> u64 {
    *banks::COLS.start()
}

impl Arrangement {
    /// The page's JSON; an error names what is wrong.
    pub fn parse(v: &Value) -> Result<Arrangement, String> {
        Arrangement::deserialize(v).map(Arrangement::cleaned).map_err(|e| format!("arrangement {{order, buttons, banks}}: {}", e))
    }

    /// Only what the page can show: banks and their names cut to size.
    pub fn cleaned(self) -> Arrangement {
        Arrangement { banks: self.banks.into_iter().map(|(me, me_banks)| (me, banks::cleaned(me_banks))).collect(), ..self }
    }

    /// These MEs (old name, new name) keep their banks and buttons.
    pub fn with_mes_renamed(mut self, renamed: &[(MeName, MeName)]) -> Arrangement {
        let moved: Vec<_> = renamed.iter().filter_map(|(old, new)| Some((new.clone(), self.banks.remove(old.as_str())?))).collect();
        self.banks.extend(moved);
        Arrangement { buttons: self.buttons.with_mes_renamed(renamed), ..self }
    }
}
