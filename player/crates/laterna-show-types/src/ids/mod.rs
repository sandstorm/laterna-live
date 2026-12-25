//! What the parts of a show are named by: a scene (`SceneId`: its folder, never its place in the catalog, which a
//! rescan changes), an ME, a DSK, a bank of the grid, a preset slot, a scene's control. As JSON each is its plain value.

use laterna_source::Param;
use serde::{Deserialize, Serialize};

/// A scene by its id: its folder below the show root (`Scene::id`). As JSON: the id as text.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SceneId(pub String);

impl SceneId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for SceneId {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.pad(&self.0)
    }
}

impl PartialEq<str> for SceneId {
    fn eq(&self, other: &str) -> bool {
        self.0 == other
    }
}

impl PartialEq<&str> for SceneId {
    fn eq(&self, other: &&str) -> bool {
        self.0 == *other
    }
}

/// Maps keyed by `SceneId` are looked up by `&str`.
impl std::borrow::Borrow<str> for SceneId {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl From<&str> for SceneId {
    fn from(s: &str) -> SceneId {
        SceneId(s.to_string())
    }
}

/// An ME by its place in the show (show.json's order; the MEs do not change while the show runs). As JSON: the
/// index.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug, Serialize, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct MeId(pub usize);

impl MeId {
    pub fn index(self) -> usize {
        self.0
    }
}

/// DSKs an ME can have.
pub const MAX_DSKS: usize = 8;

/// A downstream key (DSK) of an ME by its place, from 0 (its row and feed: "dsk1" for 0).
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct DskId(pub u8);

impl DskId {
    pub fn index(self) -> usize {
        self.0 as usize
    }

    /// Its row's and feed's name: "dsk1", "dsk2", …
    pub fn name(self) -> String {
        format!("dsk{}", self.0 + 1)
    }
}

/// A bank of an ME's grid by its place, from 0 (the controllers show one at a time).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug, Serialize, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct BankId(pub u8);

impl BankId {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// A preset slot of a scene, from 1 (as the pads and the page number them) to `PRESETS`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PresetSlot(pub u8);

impl PresetSlot {
    pub fn number(self) -> usize {
        self.0 as usize
    }
}

/// A control of a scene by its name: what its values, animations, keyframes and faders go by. The scene's source names it
/// (`Param::name`). As JSON: the name as text.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ControlName(pub String);

impl ControlName {
    /// The control `param` of a source.
    pub fn of(param: &Param) -> ControlName {
        ControlName(param.name.clone())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for ControlName {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.pad(&self.0)
    }
}

impl PartialEq<str> for ControlName {
    fn eq(&self, other: &str) -> bool {
        self.0 == other
    }
}

impl PartialEq<&str> for ControlName {
    fn eq(&self, other: &&str) -> bool {
        self.0 == *other
    }
}

/// Maps keyed by `ControlName` are looked up by `&str`: a `Param`'s name.
impl std::borrow::Borrow<str> for ControlName {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl From<&str> for ControlName {
    fn from(s: &str) -> ControlName {
        ControlName(s.to_string())
    }
}

/// An ME by its name, as files and the command line name it.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Debug, Serialize, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct MeName(pub String);

impl MeName {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Maps keyed by `MeName` are looked up by `&str`.
impl std::borrow::Borrow<str> for MeName {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for MeName {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Reads as the name (the show's state keys its MEs by name).
impl std::ops::Deref for MeName {
    type Target = str;
    fn deref(&self) -> &str {
        &self.0
    }
}

impl From<&str> for MeName {
    fn from(name: &str) -> MeName {
        MeName(name.to_string())
    }
}

impl PartialEq<str> for MeName {
    fn eq(&self, other: &str) -> bool {
        self.0 == other
    }
}

impl PartialEq<&str> for MeName {
    fn eq(&self, other: &&str) -> bool {
        self.0 == *other
    }
}
