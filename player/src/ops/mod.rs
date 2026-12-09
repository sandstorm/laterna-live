//! Native op implementations, registered under their cables objName (version included).
//! Each file mirrors the JavaScript op of the same name in cables/src/ops.

mod graphics;
mod imagecompose;
mod textures;
mod meshes;
mod text;
mod timeline;
mod values;
// --- anim ---
mod animops;
mod triggers; // --- trigger ---
mod arrays;
// --- gl ---
mod framebuffer;
mod math; // --- math ---
// --- legacy ---
mod camera;
mod legacy;

use crate::engine::{Builder, Constructor, Op};

macro_rules! effects {
    ($r:ident, $( $name:literal => $spec:ident ),* $(,)?) => {
        $( $r.insert($name, { fn ctor(b: &mut Builder) -> Box<dyn Op> { imagecompose::effect(b, &imagecompose::$spec) } ctor }); )*
    };
}
use std::collections::HashMap;

pub fn registry() -> HashMap<&'static str, Constructor> {
    let mut r: HashMap<&'static str, Constructor> = HashMap::new();
    r.insert("Ops.Gl.MainLoop_v2", graphics::main_loop_v2);
    r.insert("Ops.Gl.MainLoop", graphics::main_loop_v1);
    r.insert("Ops.Math.Modulo", values::modulo);
    r.insert("Ops.Math.Abs", values::abs);
    r.insert("Ops.Math.Compare.Equals", values::equals);
    r.insert("Ops.Number.Integer", values::integer);
    r.insert("Ops.Value.Number", values::value_number);
    r.insert("Ops.Boolean.Not", values::not);
    r.insert("Ops.Gl.ClearColor", graphics::clear_color);
    r.insert("Ops.Graphics.Transform", graphics::transform);
    r.insert("Ops.Gl.Matrix.Scale", graphics::scale);
    r.insert("Ops.Gl.Shader.BasicMaterial_v3", graphics::basic_material_v3);
    r.insert("Ops.Graphics.Meshes.Rectangle_v4", meshes::rectangle_v4);
    r.insert("Ops.Graphics.Meshes.Circle_v4", meshes::circle_v4);
    r.insert("Ops.Graphics.Meshes.Cube_v2", meshes::cube_v2);
    r.insert("Ops.Anim.Timer_v2", values::timer_v2);
    r.insert("Ops.Math.Sum", values::sum);
    r.insert("Ops.Math.Multiply", values::multiply);
    r.insert("Ops.Math.Sine", values::sine);
    r.insert("Ops.Number.Number", values::number);
    r.insert("Ops.Trigger.Sequence", values::sequence);
    r.insert("Ops.Gl.ImageCompose.ImageCompose_v4", imagecompose::image_compose_v4);
    r.insert("Ops.Gl.Texture_v3", textures::texture_v3);
    r.insert("Ops.Gl.Texture_v2", textures::texture_v2);
    r.insert("Ops.Gl.Meshes.FullscreenRectangle_v2", imagecompose::fullscreen_rectangle_v2);
    r.insert("Ops.Gl.Meshes.TextMesh_v2", text::text_mesh_v2);
    r.insert("Ops.Gl.Textures.TextTexture_v6", text::text_texture_v6);
    r.insert("Ops.TimeLine.TimeLineTime", timeline::time_line_time);
    r.insert("Ops.TimeLine.TimeLinePlayer", timeline::time_line_player);
    r.insert("Ops.TimeLine.TimeLinePlay", timeline::time_line_play);
    r.insert("Ops.TimeLine.TimeLineSetTime", timeline::time_line_set_time);
    r.insert("Ops.TimeLine.AutoPlay", timeline::auto_play);
    r.insert("Ops.TimeLine.TimeLineLoop", timeline::time_line_loop);
    r.insert("Ops.TimeLine.TimeLineOverwrite", timeline::time_line_overwrite);
    r.insert("Ops.TimeLine.TimelineValue", timeline::timeline_value);
    effects!(r,
        "Ops.Gl.ImageCompose.Invert_v2" => INVERT_V2,
        "Ops.Gl.ImageCompose.Color_v2" => COLOR_V2,
        "Ops.Gl.ImageCompose.BrightnessContrast" => BRIGHTNESS_CONTRAST,
        "Ops.Gl.ImageCompose.Levels_v2" => LEVELS_V2,
        "Ops.Gl.ImageCompose.Pixelate_v2" => PIXELATE_V2,
        "Ops.Gl.ImageCompose.BarrelDistortion_v3" => BARREL_DISTORTION_V3,
        "Ops.Gl.ImageCompose.Vignette_v3" => VIGNETTE_V3,
        "Ops.Gl.ImageCompose.RgbMultiply" => RGB_MULTIPLY,
        "Ops.Gl.ImageCompose.Twirl_v2" => TWIRL_V2,
        "Ops.Gl.ImageCompose.Posterize_v2" => POSTERIZE_V2,
        "Ops.Gl.ImageCompose.Kaleidoscope_v2" => KALEIDOSCOPE_V2,
        "Ops.Gl.ImageCompose.WaveformGradient_v4" => WAVEFORM_GRADIENT_V4,
        "Ops.Gl.ImageCompose.Noise.FBMNoise_v2" => FBM_NOISE_V2,
        "Ops.Gl.ImageCompose.EdgeDetection_v4" => EDGE_DETECTION_V4,
        "Ops.Gl.ImageCompose.Wobble_v2" => WOBBLE_V2,
        "Ops.Gl.ImageCompose.ZoomBlur_v2" => ZOOM_BLUR_V2,
    );
    // --- anim ---
    r.insert("Ops.Anim.SineAnim", animops::sine_anim);
    r.insert("Ops.Anim.LFO_v4", animops::lfo_v4);
    r.insert("Ops.Anim.Smooth", animops::smooth);
    r.insert("Ops.Anim.RandomAnim_v2", animops::random_anim_v2);
    r.insert("Ops.Anim.SimpleAnim_v2", animops::simple_anim_v2);
    r.insert("Ops.Anim.BoolAnim", animops::bool_anim);
    r.insert("Ops.Anim.AnimNumber", animops::anim_number);
    // --- trigger ---
    r.insert("Ops.Trigger.Repeat_v2", triggers::repeat_v2);
    r.insert("Ops.Trigger.TriggerCounter", triggers::trigger_counter);
    r.insert("Ops.Trigger.GateTrigger", triggers::gate_trigger);
    r.insert("Ops.Trigger.TriggerOnce", triggers::trigger_once);
    r.insert("Ops.Boolean.TriggerChangedTrue", triggers::trigger_changed_true);
    r.insert("Ops.Boolean.TriggerChangedFalse", triggers::trigger_changed_false);
    r.insert("Ops.Boolean.IfTrueThen_v2", triggers::if_true_then_v2);
    // --- arrays ---
    r.insert("Ops.Array.Array_v3", arrays::array_v3);
    r.insert("Ops.Array.RandomNumbersArray_v4", arrays::random_numbers_array_v4);
    r.insert("Ops.Array.Array3GetNumbers", arrays::array3_get_numbers);
    // --- imagecompose ---
    effects!(r,
        "Ops.Gl.ImageCompose.Hue" => HUE,
        "Ops.Gl.ImageCompose.ClampTexture_v2" => CLAMP_TEXTURE_V2,
        "Ops.Gl.ImageCompose.Noise.PerlinNoise_v2" => PERLIN_NOISE_V2,
        "Ops.Gl.ImageCompose.Noise.CellularNoise_v2" => CELLULAR_NOISE_V2,
    );
    r.insert("Ops.Gl.ImageCompose.ColorMap_v2", imagecompose::color_map_v2);
    r.insert("Ops.Gl.ImageCompose.Blur", imagecompose::blur);
    r.insert("Ops.Gl.ImageCompose.FastBlur_v2", imagecompose::fast_blur_v2);
    // --- gl ---
    r.insert("Ops.Gl.Matrix.Translate", graphics::translate);
    r.insert("Ops.Gl.RenderToTexture_v3", framebuffer::render_to_texture_v3);
    r.insert("Ops.Gl.Textures.CopyTexture_v3", framebuffer::copy_texture_v3);
    // --- math ---
    r.insert("Ops.Math.MapRange", math::map_range);
    r.insert("Ops.Math.Round", math::round);
    r.insert("Ops.Math.Clamp", math::clamp);
    r.insert("Ops.Math.Divide", math::divide);
    r.insert("Ops.Math.Subtract", math::subtract);
    r.insert("Ops.Math.Compare.GreaterThan", math::greater_than);
    r.insert("Ops.Math.Compare.LessThan", math::less_than);
    r.insert("Ops.Math.Compare.Between", math::between);
    // --- legacy ---
    r.insert("Ops.Gl.TextureEffects.ImageCompose", legacy::image_compose_v1);
    r.insert("Ops.Gl.TextureEffects.Blur", imagecompose::blur); // same ports and shader as ImageCompose.Blur
    r.insert("Ops.Gl.TextureEffects.Color", |b| imagecompose::effect(b, &legacy::COLOR_V1));
    r.insert("Ops.Gl.TextureEffects.Pixelate", |b| imagecompose::effect(b, &legacy::PIXELATE_V1));
    r.insert("Ops.Gl.TextureEffects.DrawImage", legacy::draw_image_v1);
    r.insert("Ops.Gl.TextureEffects.DrawImage_v2", legacy::draw_image_v2);
    r.insert("Ops.Gl.TextureEffects.FastBlur", legacy::fast_blur_v1);
    r.insert("Ops.Gl.Render2Texture", legacy::render2texture);
    r.insert("Ops.Gl.Meshes.FullscreenRectangle", legacy::fullscreen_rectangle_v1);
    r.insert("Ops.Sequence", values::sequence); // same ports as Ops.Trigger.Sequence
    r.insert("Ops.Gl.Matrix.Transform", graphics::transform); // same ports as Ops.Graphics.Transform
    r.insert("Ops.Gl.Meshes.Circle", legacy::circle_v1);
    r.insert("Ops.Gl.Meshes.Cube", legacy::cube_v1);
    r.insert("Ops.Gl.Shader.BasicMaterial", legacy::basic_material_v1);
    r.insert("Ops.Gl.Textures.CopyTexture", legacy::copy_texture_v1);
    r.insert("Ops.Graphics.OrbitControls_v3", camera::orbit_controls_v3);
    r.insert("Ops.Gl.Matrix.OrbitControls", camera::orbit_controls_v1);
    r.insert("Ops.Graphics.TransformView", camera::transform_view);
    r.insert("Ops.Gl.Matrix.TransformView", camera::transform_view);
    r
}
