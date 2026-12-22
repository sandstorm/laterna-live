//! The laterna camera v1: how a scene with a 3D camera names it, and how it looks. A scene "has a camera" when its controls
//! include the eight values in `NAMES`; its shader computes the ray of a pixel exactly as `View::ray` does, so that what is
//! drawn over its picture (`View::project`) lands where the scene's own things are.
//!
//! Space: y is up, the subject stands round the origin, about 2 units tall. A pixel's `uv`: -1..1 from the bottom to the
//! top of the picture, x on the same scale (-aspect..aspect).

/// The eight controls, in this order: position, the point looked at, the roll (degrees), the vertical field of view (degrees).
pub const NAMES: [&str; 8] = ["camPosX", "camPosY", "camPosZ", "camTargetX", "camTargetY", "camTargetZ", "camRoll", "camFov"];

/// Whether controls with these names make a camera: all eight are there.
pub fn has_camera<'a>(names: impl IntoIterator<Item = &'a str>) -> bool {
    let names: Vec<&str> = names.into_iter().collect();
    NAMES.iter().all(|name| names.contains(name))
}

/// A camera as its eight values.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Camera {
    pub pos: [f64; 3],
    pub target: [f64; 3],
    /// degrees: the picture turned (positive: the right side goes up)
    pub roll: f64,
    /// the vertical field of view, degrees
    pub fov: f64,
}

impl Default for Camera {
    /// In front of the subject, looking at it.
    fn default() -> Camera {
        Camera { pos: [0.0, 0.0, 6.0], target: [0.0; 3], roll: 0.0, fov: 40.0 }
    }
}

impl Camera {
    /// From the values by name (`value_of(NAMES[k])`); None: one of them is missing.
    pub fn from_values(value_of: impl Fn(&str) -> Option<f64>) -> Option<Camera> {
        let v: Vec<f64> = NAMES.iter().map(|name| value_of(name)).collect::<Option<_>>()?;
        Some(Camera { pos: [v[0], v[1], v[2]], target: [v[3], v[4], v[5]], roll: v[6], fov: v[7] })
    }

    /// The eight values, in the order of `NAMES`.
    pub fn values(&self) -> [(&'static str, f64); 8] {
        let v = [self.pos[0], self.pos[1], self.pos[2], self.target[0], self.target[1], self.target[2], self.roll, self.fov];
        std::array::from_fn(|k| (NAMES[k], v[k]))
    }

    /// Where it looks and which way is up and right, as the shader works them out.
    pub fn view(&self) -> View {
        let fwd = normalize(sub(self.target, self.pos)).unwrap_or([0.0, 0.0, -1.0]);
        // straight up or down: "up" in the picture is then towards +z looking down (-z looking up), as in the GLSL
        let world_up = if fwd[1].abs() > 0.999 { [0.0, 0.0, -fwd[1].signum()] } else { [0.0, 1.0, 0.0] };
        let r0 = normalize(cross(fwd, world_up)).unwrap_or([1.0, 0.0, 0.0]);
        let u0 = cross(r0, fwd);
        let (sin, cos) = self.roll.to_radians().sin_cos();
        let right = add(scale(r0, cos), scale(u0, sin));
        let up = sub(scale(u0, cos), scale(r0, sin));
        View { pos: self.pos, fwd, right, up, tan: (self.fov.to_radians() * 0.5).tan() }
    }
}

/// A camera's frame: its position, its axes and tan(fov / 2).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct View {
    pub pos: [f64; 3],
    pub fwd: [f64; 3],
    pub right: [f64; 3],
    pub up: [f64; 3],
    pub tan: f64,
}

impl View {
    /// The direction of the ray through `uv` (unit length).
    pub fn ray(&self, uv: [f64; 2]) -> [f64; 3] {
        let d = add(self.fwd, add(scale(self.right, uv[0] * self.tan), scale(self.up, uv[1] * self.tan)));
        normalize(d).unwrap_or(self.fwd)
    }

    /// Where `point` is in the picture: its `uv` and its depth along the view (None: behind the camera or right at it).
    pub fn project(&self, point: [f64; 3]) -> Option<([f64; 2], f64)> {
        let v = sub(point, self.pos);
        let z = dot(v, self.fwd);
        (z > 1e-6).then(|| ([dot(v, self.right) / (z * self.tan), dot(v, self.up) / (z * self.tan)], z))
    }
}

pub fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn scale(a: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

pub fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// `a` at unit length (None: it has none).
pub fn normalize(a: [f64; 3]) -> Option<[f64; 3]> {
    let length = dot(a, a).sqrt();
    (length > 1e-12).then(|| scale(a, 1.0 / length))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: [f64; 3], b: [f64; 3]) -> bool {
        (0..3).all(|k| (a[k] - b[k]).abs() < 1e-9)
    }

    #[test]
    fn a_point_projects_onto_the_pixel_whose_ray_passes_it() {
        let camera = Camera { pos: [1.0, 2.0, 5.0], target: [0.0, -0.5, 0.3], roll: 25.0, fov: 50.0 };
        let view = camera.view();
        let point = [0.4, 0.7, -0.2];
        let (uv, depth) = view.project(point).unwrap();
        let on_ray = add(view.pos, scale(view.ray(uv), dot(sub(point, view.pos), view.ray(uv))));
        assert!(near(on_ray, point), "{on_ray:?}");
        assert!(depth > 0.0);
        assert!(view.project(scale(sub(view.pos, view.fwd), 1.0)).is_none() || view.project(add(view.pos, scale(view.fwd, -1.0))).is_none());
    }

    #[test]
    fn roll_turns_the_picture_and_the_target_is_in_the_middle() {
        let level = Camera::default().view();
        assert!(near(level.up, [0.0, 1.0, 0.0]) && near(level.right, [1.0, 0.0, 0.0]));
        let rolled = Camera { roll: 90.0, ..Camera::default() }.view();
        assert!(near(rolled.right, [0.0, 1.0, 0.0]), "positive roll: the right side goes up");
        let (uv, _) = rolled.project([0.0; 3]).unwrap();
        assert!(uv[0].abs() < 1e-12 && uv[1].abs() < 1e-12);
        // the top edge of the picture is fov / 2 above the middle
        let top = Camera::default().view().ray([0.0, 1.0]);
        assert!((top[1].atan2(-top[2]).to_degrees() - 20.0).abs() < 1e-9);
    }

    #[test]
    fn straight_down_still_has_a_frame() {
        let view = Camera { pos: [0.0, 5.0, 0.0], target: [0.0; 3], ..Camera::default() }.view();
        assert!(near(view.up, [0.0, 0.0, 1.0]) && dot(view.right, view.right) > 0.99);
    }

    #[test]
    fn values_by_name() {
        let camera = Camera { pos: [1.0, 2.0, 3.0], target: [4.0, 5.0, 6.0], roll: 7.0, fov: 8.0 };
        let values = camera.values();
        assert_eq!(Camera::from_values(|name| values.iter().find(|(n, _)| *n == name).map(|(_, v)| *v)), Some(camera));
        assert!(has_camera(NAMES.iter().copied().chain(["speed"])));
        assert!(!has_camera(NAMES[..7].iter().copied()));
    }
}
