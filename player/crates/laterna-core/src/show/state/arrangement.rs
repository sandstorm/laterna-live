//! The part of the state the page edits as a whole (setup, ⚙, banks): `Arrangement`, an ME's banks (`MeBanks`), the
//! names of the button rows.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::show::config::MAX_DSKS;
use crate::show::settings::AutoRestart;
use super::scene::{FrameRateCap, RenderScale};

/// An ME's banks (`banks`): columns per bank, the scenes in them (None: one after the other), their names.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct MeBanks {
    #[serde(default = "first_cols")]
    pub cols: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slots: Option<Vec<Vec<Option<String>>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<String>>"))]
    pub names: Option<Vec<Value>>,
}

fn first_cols() -> u64 {
    *crate::show::banks::COLS.start()
}

/// The part the page edits as a whole (setup, ⚙, banks): what it sends as `{"arrangement": …}`. "order" is required.
#[derive(Clone, Default, PartialEq, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Arrangement {
    pub order: Vec<String>,
    #[serde(default)]
    pub auto_restart: BTreeMap<String, AutoRestart>,
    #[serde(default)]
    pub cap: BTreeMap<String, FrameRateCap>,
    #[serde(default)]
    pub scale: BTreeMap<String, RenderScale>,
    #[serde(default)]
    pub vis: BTreeMap<String, BTreeMap<String, BTreeMap<String, bool>>>,
    #[serde(default)]
    pub banks: BTreeMap<String, MeBanks>,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(as = "BTreeMap<String, String>"))]
    pub names: BTreeMap<String, Value>,
}

impl Arrangement {
    /// The page's JSON; an error names what is wrong.
    pub fn parse(v: &Value) -> Result<Arrangement, String> {
        Arrangement::deserialize(v).map_err(|e| format!("arrangement {{order, autoRestart, cap, vis}} needed: {}", e))
    }
}

/// A row name: "pvw", "pgm", "dsk1".."dsk8".
pub fn row_name(k: &str) -> bool {
    k == "pvw" || k == "pgm" || k.strip_prefix("dsk").and_then(|n| n.parse::<usize>().ok()).is_some_and(|n| (1..=MAX_DSKS).contains(&n))
}
