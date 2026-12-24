//! `Preset`: a scene's controls as they were at one moment.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::colour::Harmony;
use super::values::{Animations, Values};

/// A preset: every value, and what moved them, when it was stored.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Preset {
    pub values: Values,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub harmony: Option<Harmony>,
    /// empty: nothing moved
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Animations>", optional))]
    pub animations: Animations,
}
