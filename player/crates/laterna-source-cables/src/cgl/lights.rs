//! Lights and the PBR environment, as the light ops leave them for the materials.


/// An entry of cgl.tempData.pbrEnvStack (PbrEnvironmentLight's pbrEnv object)
#[derive(Clone)]
pub struct PbrEnv {
    pub lut: std::rc::Rc<crate::texture::Texture>,
    pub irradiance: std::rc::Rc<crate::texture::Texture>,
    pub prefiltered: std::rc::Rc<crate::texture::Texture>,
    /// texPreFilteredMipLevels
    pub mip_levels: f64,
    pub intensity: f64,
    pub parallax: bool,
    pub origin: [f32; 3],
    pub box_min: [f32; 3],
    pub box_max: [f32; 3],
}

// --- lights ---
/// A light on cgl.tempData.lightStack (CGL.Light, or AmbientLight's own Light object), as the
/// materials read it. `None` stands for a JS `undefined`/`null` field (uniform setValue ignores it).
#[derive(Clone, Debug, PartialEq)]
pub struct Light {
    /// "ambient", "point", "directional" or "spot"
    pub ty: &'static str,
    pub color: [f32; 3],
    pub specular: [f32; 3],
    pub position: Option<[f32; 3]>,
    pub intensity: f32,
    pub falloff: f32,
    pub radius: f32,
    pub cos_cone_angle: f32,
    pub cos_cone_angle_inner: Option<f32>,
    pub spot_exponent: f32,
    pub cone_point_at: [f32; 3],
    /// light.castLight (undefined on ambient lights)
    pub cast_light: Option<bool>,
}
