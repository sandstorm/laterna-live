//! The part of the state the page edits as a whole (setup, ⚙, banks): `Layout`, an ME's banks (`MeBanks`), the
//! names of the button rows.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::scene::{FrameRateCap, RenderScale};
use crate::show::config::MAX_KEYS;

/// An ME's banks (banks.rs): columns per bank, the scenes in them (None: one after the other), their names.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct MeBanks {
    #[serde(default = "first_cols")]
    pub cols: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slots: Option<Vec<Vec<Option<String>>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub names: Option<Vec<Value>>,
}

fn first_cols() -> u64 {
    *crate::show::banks::COLS.start()
}

/// The part the page edits as a whole (setup, ⚙, banks): what it sends as `{"layout": …}`. "order" is required.
#[derive(Clone, Default, PartialEq, Debug, Deserialize)]
pub struct Layout {
    pub order: Vec<String>,
    #[serde(default)]
    pub restart: BTreeMap<String, bool>,
    #[serde(default)]
    pub cap: BTreeMap<String, FrameRateCap>,
    #[serde(default)]
    pub scale: BTreeMap<String, RenderScale>,
    #[serde(default)]
    pub vis: BTreeMap<String, BTreeMap<String, BTreeMap<String, bool>>>,
    #[serde(default)]
    pub banks: BTreeMap<String, MeBanks>,
    #[serde(default)]
    pub names: BTreeMap<String, Value>,
}

impl Layout {
    /// The page's JSON; an error names what is wrong.
    pub fn parse(v: &Value) -> Result<Layout, String> {
        Layout::deserialize(v).map_err(|e| format!("layout {{order, restart, cap, vis}} needed: {}", e))
    }
}

/// A row name: "pvw", "pgm", "key1".."key8".
pub fn row_name(k: &str) -> bool {
    k == "pvw" || k == "pgm" || k.strip_prefix("key").and_then(|n| n.parse::<usize>().ok()).is_some_and(|n| (1..=MAX_KEYS).contains(&n))
}
