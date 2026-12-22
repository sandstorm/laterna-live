//! What the 3D view draws over the scene, as a `Drawing`: the shot camera as a small frustum, its path through the keys, the keys as
//! dots (the selected one brighter), a ground grid. Pure geometry: 3D points through the editor camera onto the picture.

use laterna_algo_camera::{add, dot, scale, sub, Camera, View};

use crate::render::lines::{Drawing, Rgba};

/// Nearer than this (units, along the view) a line is cut off: it would be behind the eye.
const NEAR: f64 = 0.05;
/// The ground grid: under the subject (2 units tall round the origin), lines a unit apart, this far each way.
const GROUND: f64 = -1.0;
const GRID_REACH: i32 = 6;
/// How deep the shot camera's frustum is drawn (units).
const FRUSTUM: f64 = 0.45;

const PATH: Rgba = [0.37, 0.8, 0.96, 0.95];
const KEY: Rgba = [1.0, 1.0, 1.0, 0.95];
const SELECTED: Rgba = [1.0, 0.6, 0.12, 1.0];
const SHOT: Rgba = [0.95, 0.77, 0.25, 1.0];
const AIM: Rgba = [0.95, 0.77, 0.25, 0.35];
const GRID: Rgba = [1.0, 1.0, 1.0, 0.1];
const AXIS: Rgba = [1.0, 1.0, 1.0, 0.25];

/// The camera path of a clip: where it is over the clip (in order), and its keys.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path {
    pub points: Vec<[f64; 3]>,
    /// each key's position, and whether it is the selected one
    pub keys: Vec<([f64; 3], bool)>,
}

/// What is drawn over the picture seen from `eye` (`aspect`: width / height): the `shot` camera (unless the eye is it), the `path`,
/// the grid.
pub fn overlay(eye: &View, aspect: f64, shot: Option<&Camera>, path: &Path, grid: bool) -> Drawing {
    let mut drawing = Drawing::default();
    let mut line = |a: [f64; 3], b: [f64; 3], width: f32, color: Rgba| {
        if let Some((a, b)) = clipped(eye, a, b) {
            drawing.lines.push((on_picture(eye, aspect, a), on_picture(eye, aspect, b), width, color));
        }
    };
    if grid {
        for k in -GRID_REACH..=GRID_REACH {
            let (v, reach) = (k as f64, GRID_REACH as f64);
            let color = if k == 0 { AXIS } else { GRID };
            line([v, GROUND, -reach], [v, GROUND, reach], 1.0, color);
            line([-reach, GROUND, v], [reach, GROUND, v], 1.0, color);
        }
    }
    for pair in path.points.windows(2) {
        line(pair[0], pair[1], 2.0, PATH);
    }
    if let Some(shot) = shot {
        frustum(&shot.view(), aspect, &mut line);
        line(shot.pos, shot.target, 1.0, AIM);
    }
    for &(at, selected) in &path.keys {
        if eye.project(at).is_some_and(|(_, depth)| depth > NEAR) {
            let (size, color) = if selected { (11.0, SELECTED) } else { (7.0, KEY) };
            drawing.dots.push((on_picture(eye, aspect, at), size, color));
        }
    }
    drawing
}

/// The shot camera: from its position to the corners of its picture `FRUSTUM` ahead, that picture's edges, a triangle over its top.
fn frustum(shot: &View, aspect: f64, line: &mut impl FnMut([f64; 3], [f64; 3], f32, Rgba)) {
    let corner = |x: f64, y: f64| add(shot.pos, scale(add(shot.fwd, add(scale(shot.right, x * shot.tan * aspect), scale(shot.up, y * shot.tan))), FRUSTUM));
    let corners = [corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)];
    for k in 0..4 {
        line(shot.pos, corners[k], 1.5, SHOT);
        line(corners[k], corners[(k + 1) % 4], 1.5, SHOT);
    }
    let top = corner(0.0, 1.6);
    line(corners[3], top, 1.5, SHOT);
    line(top, corners[2], 1.5, SHOT);
}

/// The part of the line from `a` to `b` in front of the eye (None: none of it is).
fn clipped(eye: &View, a: [f64; 3], b: [f64; 3]) -> Option<([f64; 3], [f64; 3])> {
    let depth = |p: [f64; 3]| dot(sub(p, eye.pos), eye.fwd);
    let (da, db) = (depth(a), depth(b));
    if da < NEAR && db < NEAR {
        return None;
    }
    let cut = |from: [f64; 3], to: [f64; 3], d_from: f64, d_to: f64| add(from, scale(sub(to, from), (NEAR - d_from) / (d_to - d_from)));
    Some(match (da < NEAR, db < NEAR) {
        (true, _) => (cut(a, b, da, db), b),
        (_, true) => (a, cut(b, a, db, da)),
        _ => (a, b),
    })
}

/// Where a point in front of the eye is on the picture, -1..1 each way.
fn on_picture(eye: &View, aspect: f64, p: [f64; 3]) -> [f32; 2] {
    let v = sub(p, eye.pos);
    let z = dot(v, eye.fwd).max(NEAR);
    [(dot(v, eye.right) / (z * eye.tan * aspect)) as f32, (dot(v, eye.up) / (z * eye.tan)) as f32]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eye() -> View {
        Camera { pos: [0.0, 0.0, 6.0], target: [0.0; 3], roll: 0.0, fov: 40.0 }.view()
    }

    #[test]
    fn the_origin_is_in_the_middle_and_keys_are_dots() {
        let path = Path { points: vec![[-1.0, 0.0, 0.0], [1.0, 0.0, 0.0]], keys: vec![([0.0; 3], true), ([0.0, 0.0, 9.0], false)] };
        let drawing = overlay(&eye(), 16.0 / 9.0, None, &path, false);
        assert_eq!(drawing.lines.len(), 1);
        assert_eq!(drawing.dots, vec![([0.0, 0.0], 11.0, SELECTED)], "the key behind the eye is not drawn");
        let [x, _] = drawing.lines[0].1;
        let expected = 1.0 / (6.0 * (20f64).to_radians().tan() * 16.0 / 9.0);
        assert!((x as f64 - expected).abs() < 1e-6);
    }

    #[test]
    fn a_line_through_the_eye_is_cut_at_its_front_and_the_shot_has_a_frustum() {
        let e = eye();
        let (a, b) = clipped(&e, [0.0, 0.0, 10.0], [0.0, 0.0, 0.0]).unwrap();
        assert!((dot(sub(a, e.pos), e.fwd) - NEAR).abs() < 1e-9 && b == [0.0; 3]);
        let shot = Camera { pos: [2.0, 1.0, 2.0], target: [0.0; 3], roll: 0.0, fov: 30.0 };
        let drawing = overlay(&e, 1.5, Some(&shot), &Path::default(), true);
        // (the grid's line through the eye's feet is behind it)
        assert_eq!(drawing.lines.len(), 2 * (2 * GRID_REACH as usize + 1) - 1 + 8 + 2 + 1);
    }
}
