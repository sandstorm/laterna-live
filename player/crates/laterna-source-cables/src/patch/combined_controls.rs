//! Controls made of several number controls: XY pairs and colours.

use laterna_source::{Param, ParamKind, ParamValue};

/// Three number variables named <prefix>R, <prefix>G and <prefix>B (e.g. "tint R", "tint G", "tint B") become one
/// colour control named "<r>|<g>|<b>", labelled with the prefix, at the place of the R one. Returns its parts.
pub(super) fn group_rgb(params: &mut Vec<Param>) -> std::collections::HashMap<String, Vec<String>> {
    let mut groups = std::collections::HashMap::new();
    let mut i = 0;
    while i < params.len() {
        let r = &params[i];
        let prefix = match (&r.kind, r.name.strip_suffix('R')) {
            (ParamKind::Float { .. }, Some(p)) if !p.is_empty() && !r.name.contains('/') => p.to_string(),
            _ => {
                i += 1;
                continue;
            }
        };
        let find = |c: char| params.iter().position(|p| p.name == format!("{prefix}{c}") && matches!(p.kind, ParamKind::Float { .. }));
        let (Some(g), Some(b)) = (find('G'), find('B')) else {
            i += 1;
            continue;
        };
        let names: Vec<String> = [i, g, b].iter().map(|&k| params[k].name.clone()).collect();
        let num = |k: usize| params[k].default.as_f64().unwrap_or(0.0);
        let label = prefix.trim_end_matches(['_', ' ', '-']);
        let c = Param {
            name: names.join("|"),
            label: if label.is_empty() { "color".into() } else { label.to_string() },
            kind: ParamKind::Color,
            default: ParamValue::Color([num(i), num(g), num(b), 1.0]),
        };
        groups.insert(c.name.clone(), names.clone());
        params[i] = c;
        params.retain(|p| p.name != names[1] && p.name != names[2]);
        i = params.iter().position(|p| p.name == names.join("|")).unwrap() + 1;
    }
    groups
}

/// Two number controls named <prefix>X and <prefix>Y (posX / posY, x / y; variables or uniforms alike) become one
/// XY control named "<x name>|<y name>", labelled with the prefix, at the place of the X one. Returns its parts. With a
/// <prefix>Z beside them they stay apart: a point in space (a 3D camera's camPosX/Y/Z) is no point on a pad.
pub(super) fn pair_xy(params: &mut Vec<Param>) -> std::collections::HashMap<String, Vec<String>> {
    let mut pairs = std::collections::HashMap::new();
    let mut i = 0;
    while i < params.len() {
        let x = &params[i];
        let (ParamKind::Float { min: xmin, max: xmax }, Some(prefix)) = (&x.kind, x.name.strip_suffix('X').or_else(|| x.name.strip_suffix('x'))) else {
            i += 1;
            continue;
        };
        let up = x.name.ends_with('X');
        let y_name = format!("{}{}", prefix, if up { 'Y' } else { 'y' });
        let z_name = format!("{}{}", prefix, if up { 'Z' } else { 'z' });
        if params.iter().any(|p| p.name == z_name) {
            i += 1;
            continue;
        }
        let Some(j) = params.iter().position(|p| p.name == y_name && matches!(p.kind, ParamKind::Float { .. })) else {
            i += 1;
            continue;
        };
        let ParamKind::Float { min: ymin, max: ymax } = params[j].kind else { unreachable!() };
        let both = |a: Option<f64>, b: Option<f64>| a.zip(b).map(|(a, b)| [a, b]);
        let label = x.label.strip_suffix(['X', 'x']).unwrap_or(&x.label).trim_end_matches(['_', ' ', '-']);
        let xy = Param {
            name: format!("{}|{}", x.name, y_name),
            label: if label.is_empty() { "xy".into() } else { label.to_string() },
            kind: ParamKind::Point { min: both(*xmin, ymin), max: both(*xmax, ymax) },
            default: ParamValue::Point([x.default.as_f64().unwrap_or(0.0), params[j].default.as_f64().unwrap_or(0.0)]),
        };
        pairs.insert(xy.name.clone(), vec![x.name.clone(), y_name]);
        params[i] = xy;
        params.remove(j);
        if j < i {
            i -= 1;
        }
        i += 1;
    }
    pairs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn number(name: &str) -> Param {
        Param { name: name.into(), label: name.into(), kind: ParamKind::Float { min: Some(-1.0), max: Some(1.0) }, default: ParamValue::Float(0.0) }
    }

    /// posX / posY make a pad; camPosX / Y / Z stay three numbers (the 3D camera's names must stay as they are).
    #[test]
    fn x_and_y_pair_unless_there_is_a_z() {
        let mut params: Vec<Param> = ["posX", "posY", "camPosX", "camPosY", "camPosZ"].map(number).into();
        let pairs = pair_xy(&mut params);
        let names: Vec<&str> = params.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["posX|posY", "camPosX", "camPosY", "camPosZ"]);
        assert_eq!(pairs.len(), 1);
    }
}
