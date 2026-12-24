//! The scenes' control values (`ParamValue`) and what moves them (`Animation`), by control name. Whether a value fits
//! its control is checked where the controls are known (`ParamValue::fits`).

use crate::show::ids::ControlName;
use std::collections::BTreeMap;

use laterna_source::ParamValue;

use super::animation::Animation;

/// Control values by name.
pub type Values = BTreeMap<ControlName, ParamValue>;

/// What moves values, by name.
pub type Animations = BTreeMap<ControlName, Animation>;

/// Preset slots per scene.
pub const PRESETS: usize = 14;

/// A value naming a file in the show's folder starts with this: "show:images/x.png" (an image the page uploaded).
pub const SHOW_FILE: &str = "show:";

/// A value as the source takes it: a file of the show's folder ("show:images/x.png") as its full path.
pub fn for_source(root: &std::path::Path, v: ParamValue) -> ParamValue {
    match v.as_str().and_then(|s| s.strip_prefix(SHOW_FILE)) {
        Some(rest) => ParamValue::Text(root.join(rest).to_string_lossy().into_owned()),
        None => v,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_show_file_for_the_source() {
        let root = std::path::Path::new("/show");
        assert_eq!(for_source(root, ParamValue::Text("show:images/a.png".into())), ParamValue::Text("/show/images/a.png".into()));
        assert_eq!(for_source(root, ParamValue::Text("a.png".into())), ParamValue::Text("a.png".into()));
    }
}
