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
// --- inputs ---
mod inputs;
// --- vars ---
mod vars;
// --- logic ---
mod logic;
// --- points ---
mod points;
// --- materials ---
mod materials;
// --- legacy ---
mod camera;
mod legacy;
// --- compat ---
mod shadereffects;
// --- geomtex ---
mod geomtex;
// --- gltf ---
mod gltf;
// --- lights ---
mod lights;
// --- fxnoise ---
mod fxnoise;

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
    // --- inputs ---
    r.insert("Ops.Devices.Mouse.Mouse_v2", inputs::mouse_v2);
    r.insert("Ops.Devices.Mouse.Mouse_v4", inputs::mouse_v4);
    r.insert("Ops.Devices.Mouse.MouseButtons", inputs::mouse_buttons);
    r.insert("Ops.Devices.Keyboard.KeyPressLearn", inputs::key_press_learn);
    r.insert("Ops.Devices.TouchScreen", inputs::touch_screen);
    r.insert("Ops.Devices.Mobile.Pinch", inputs::pinch);
    r.insert("Ops.Sidebar.Sidebar", inputs::sidebar);
    r.insert("Ops.Sidebar.Group", inputs::group);
    r.insert("Ops.Sidebar.Button_v2", inputs::button_v2);
    r.insert("Ops.Sidebar.Slider_v3", inputs::slider_v3);
    r.insert("Ops.Sidebar.Toggle_v4", inputs::toggle_v4);
    r.insert("Ops.Sidebar.SideBarSwitch", inputs::sidebar_switch);
    r.insert("Ops.Sidebar.SidebarText_v3", inputs::sidebar_text_v3);
    r.insert("Ops.Sidebar.SideBarStyle", inputs::sidebar_style);
    r.insert("Ops.Html.FullscreenMode", inputs::fullscreen_mode);
    r.insert("Ops.Html.ScrollPosition", inputs::scroll_position);
    r.insert("Ops.Gl.Performance", inputs::performance);
    r.insert("Ops.Gl.SaveScreenShot_v3", inputs::save_screenshot_v3);
    // --- vars ---
    r.insert("Ops.Vars.VarSetNumber_v2", vars::var_set_number_v2);
    r.insert("Ops.Vars.VarGetNumber_v2", vars::var_get_number_v2);
    r.insert("Ops.Vars.VarSetString_v2", vars::var_set_string_v2);
    r.insert("Ops.Vars.VarGetString", vars::var_get_string);
    r.insert("Ops.Vars.VarSetArray", vars::var_set_array);
    r.insert("Ops.Vars.VarGetArray", vars::var_get_array);
    r.insert("Ops.Vars.VarGetArray_v2", vars::var_get_array_v2);
    r.insert("Ops.String.String_v2", vars::string_v2);
    r.insert("Ops.String.OrString", vars::or_string);
    r.insert("Ops.Cables.Function", vars::function);
    r.insert("Ops.Patch.Function", vars::function);
    r.insert("Ops.Cables.CallBack_v2", vars::callback_v2);
    r.insert("Ops.Patch.CallBack_v2", vars::callback_v2);
    r.insert("Ops.Number.Preset", vars::preset);
    r.insert("Ops.Number.SwitchNumberOnTrigger", vars::switch_number_on_trigger);
    // --- logic ---
    r.insert("Ops.Boolean.ToggleBool", logic::toggle_bool);
    r.insert("Ops.Boolean.ToggleBool_v2", logic::toggle_bool_v2);
    r.insert("Ops.Boolean.IfFalseThen", logic::if_false_then);
    r.insert("Ops.Boolean.TriggerOnChangeBoolean", logic::trigger_on_change_boolean);
    r.insert("Ops.Trigger.Interval", logic::interval);
    r.insert("Ops.Trigger.TimedSequence", logic::timed_sequence);
    r.insert("Ops.Math.RandomNumbers", logic::random_numbers);
    r.insert("Ops.Math.TriggerRandomNumber_v2", logic::trigger_random_number_v2);
    r.insert("Ops.Color.ColorPalettes", logic::color_palettes);
    // --- arrays2 ---
    r.insert("Ops.Array.ArrayMathArray", arrays::array_math_array);
    r.insert("Ops.Array.ArrayMultiply", arrays::array_multiply);
    r.insert("Ops.Array.ParseArray_v2", arrays::parse_array_v2);
    r.insert("Ops.Array.StringToArray_v2", arrays::string_to_array_v2);
    r.insert("Ops.Array.ArrayToString_v3", arrays::array_to_string_v3);
    r.insert("Ops.Array.RandomNumbersArray3", arrays::random_numbers_array3);
    r.insert("Ops.Array.RandomNumbersArray3_v2", arrays::random_numbers_array3_v2);
    r.insert("Ops.Array.PointArray.PointsSphereRandom", arrays::points_sphere_random);
    r.insert("Ops.Array.TransformArray3", arrays::transform_array3);
    r.insert("Ops.Array.Array_v2", arrays::array_v2);
    // --- points ---
    r.insert("Ops.Gl.Meshes.PointCloudFromArray", points::point_cloud_from_array);
    r.insert("Ops.Gl.Meshes.PointCloudFromArray_v2", points::point_cloud_from_array_v2);
    r.insert("Ops.Gl.Shader.PointMaterial", points::point_material_v1);
    r.insert("Ops.Gl.Shader.PointMaterial_v2", points::point_material_v2);
    r.insert("Ops.Gl.Shader.PointMaterial_v6", points::point_material_v6);
    r.insert("Ops.Gl.MeshInstancer_v2", points::mesh_instancer_v2);
    r.insert("Ops.Gl.MeshInstancer_v4", points::mesh_instancer_v4);
    r.insert("Ops.Graphics.Geometry.GeometryUnIndex", points::geometry_unindex);
    r.insert("Ops.Gl.Geometry.GeometryUnIndex", points::geometry_unindex);
    r.insert("Ops.Gl.RenderGeometry", points::render_geometry);
    // --- materials ---
    r.insert("Ops.Gl.Phong.LambertMaterial", materials::lambert_material);
    r.insert("Ops.Gl.Phong.LambertMaterial_v2", materials::lambert_material_v2);
    r.insert("Ops.Gl.Shader.MatCapMaterial", materials::matcap_material);
    r.insert("Ops.Gl.Shader.MatCapMaterialNew", materials::matcap_material); // old name, same op
    r.insert("Ops.Gl.Shader.MatCapMaterial_v3", materials::matcap_material_v3);
    r.insert("Ops.Gl.Shader.WireframeMaterial", materials::wireframe_material);
    r.insert("Ops.Gl.Textures.ColorTexture", materials::color_texture);
    r.insert("Ops.Gl.Textures.NoiseTexture", materials::noise_texture);
    r.insert("Ops.Gl.ShaderEffects.VertexDisplacementMap_v5", materials::vertex_displacement_map_v5);
    // --- imagecompose2 ---
    effects!(r,
        "Ops.Gl.ImageCompose.Clarity" => CLARITY,
        "Ops.Gl.ImageCompose.ChromaticAberration_v2" => CHROMATIC_ABERRATION_V2,
        "Ops.Gl.ImageCompose.Noise.GlitchNoise_v2" => GLITCH_NOISE_V2,
        "Ops.Gl.ImageCompose.PixelDisplacement_v3" => PIXEL_DISPLACEMENT_V3,
        "Ops.Gl.ImageCompose.ScrollTexture" => SCROLL_TEXTURE,
    );
    r.insert("Ops.Gl.ImageCompose.DrawImage_v3", imagecompose::draw_image_v3);
    r.insert("Ops.Gl.ImageCompose.Fog_v4", imagecompose::fog_v4);
    r.insert("Ops.Gl.ImageCompose.ImageComposeSnapshot", imagecompose::image_compose_snapshot);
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
    // --- compat ---
    // same ports, defaults and shaders as the ImageCompose ops (code bundled in the cables-daplaya export)
    r.insert("Ops.Gl.TextureEffects.ScrollTexture", |b| imagecompose::effect(b, &imagecompose::SCROLL_TEXTURE));
    r.insert("Ops.Gl.TextureEffects.PixelDisplacement_v3", |b| imagecompose::effect(b, &imagecompose::PIXEL_DISPLACEMENT_V3));
    r.insert("Ops.Gl.ImageCompose.ChromaticAberration", |b| imagecompose::effect(b, &legacy::CHROMATIC_ABERRATION_V1));
    r.insert("Ops.Gl.TextureEffects.ChromaticAberration", |b| imagecompose::effect(b, &legacy::CHROMATIC_ABERRATION_V1));
    r.insert("Ops.Gl.ImageCompose.Noise.GlitchNoise", |b| imagecompose::effect(b, &legacy::GLITCH_NOISE_V1));
    r.insert("Ops.Gl.TextureEffects.Noise.GlitchNoise", |b| imagecompose::effect(b, &legacy::GLITCH_NOISE_V1));
    r.insert("Ops.Graphics.Meshes.CablesLogo", meshes::cables_logo);
    r.insert("Ops.Gl.Meshes.CablesLogo", legacy::cables_logo_v1);
    r.insert("Ops.Gl.ShaderEffects.ExplodeDividedMesh", shadereffects::explode_divided_mesh);
    r.insert("Ops.Gl.ShaderEffects.ExplodeDividedMesh_v2", shadereffects::explode_divided_mesh_v2);
    // --- geomtex ---
    r.insert("Ops.Gl.Meshes.GeometryToTexture_v3", geomtex::geometry_to_texture_v3);
    r.insert("Ops.Gl.Meshes.PointCloudFromTexture", geomtex::point_cloud_from_texture);
    // --- gltf ---
    r.insert("Ops.Gl.GLTF.GltfScene_v4", gltf::gltf_scene_v4);
    r.insert("Ops.Gl.GLTF.GltfNode_v2", gltf::gltf_node_v2);
    // --- lights ---
    r.insert("Ops.Gl.Phong.PointLight_v5", lights::point_light_v5);
    r.insert("Ops.Gl.Phong.DirectionalLight_v5", lights::directional_light_v5);
    r.insert("Ops.Gl.Phong.SpotLight_v5", lights::spot_light_v5);
    r.insert("Ops.Gl.Phong.AmbientLight_v4", lights::ambient_light_v4);
    r.insert("Ops.Gl.Phong.ResetLights", lights::reset_lights);
    r.insert("Ops.Gl.Phong.PhongMaterial_v7", lights::phong_material_v7);
    // --- text ---
    r.insert("Ops.Gl.Meshes.TextMesh_v3", text::text_mesh_v3);
    r.insert("Ops.Gl.Textures.TextTexture", text::text_texture_v1);
    r.insert("Ops.Gl.Textures.TextTexture_v2", text::text_texture_v2);
    r.insert("Ops.Gl.Textures.TextTexture_v3", text::text_texture_v3);
    r.insert("Ops.Gl.Textures.TextTexture_v4", text::text_texture_v4);
    r.insert("Ops.Gl.Textures.TextTexture_v5", text::text_texture_v5);
    r.insert("Ops.Html.FontFile", text::font_file);
    r.insert("Ops.Html.FontFile_v2", text::font_file_v2);
    // --- timeline ---
    r.insert("Ops.TimeLine.TimeLineFrame_v2", timeline::time_line_frame_v2);
    r.insert("Ops.TimeLine.TimeLineLength", timeline::time_line_length);
    r.insert("Ops.TimeLine.TimeLineRewind", timeline::time_line_rewind);
    r.insert("Ops.TimeLine.TimeLineTogglePlay", timeline::time_line_toggle_play);
    r.insert("Ops.TimeLine.TimelineConfig", timeline::timeline_config);
    r.insert("Ops.TimeLine.GotoFrame", timeline::goto_frame);
    r.insert("Ops.TimeLine.Anim", timeline::anim);
    r.insert("Ops.TimeLine.AnimGetValue", timeline::anim_get_value);
    // --- fxnoise ---
    r.insert("Ops.Gl.ImageCompose.Noise.TriangleNoise_v2", |b| imagecompose::effect(b, &fxnoise::TRIANGLE_NOISE_V2));
    r.insert("Ops.Gl.ImageCompose.Noise.ValueNoise_v2", |b| imagecompose::effect(b, &fxnoise::VALUE_NOISE_V2));
    r.insert("Ops.Gl.ImageCompose.Noise.Grain", |b| imagecompose::effect(b, &fxnoise::GRAIN));
    r.insert("Ops.Gl.ImageCompose.Noise.PolkaDotNoise_v2", |b| imagecompose::effect(b, &fxnoise::POLKA_DOT_NOISE_V2));
    r.insert("Ops.Gl.ImageCompose.Noise.GaborNoise", |b| imagecompose::effect(b, &fxnoise::GABOR_NOISE));
    r.insert("Ops.Gl.ImageCompose.Noise.HexagonNoise_v2", |b| imagecompose::effect(b, &fxnoise::HEXAGON_NOISE_V2));
    r.insert("Ops.Gl.ImageCompose.Noise.Shardnoise", |b| imagecompose::effect(b, &fxnoise::SHARDNOISE));
    r.insert("Ops.Gl.ImageCompose.Noise.Voronoise_v2", |b| imagecompose::effect(b, &fxnoise::VORONOISE_V2));
    r.insert("Ops.Gl.ImageCompose.Noise.PixelNoise_v3", |b| imagecompose::effect(b, &fxnoise::PIXEL_NOISE_V3));
    r.insert("Ops.Gl.ImageCompose.Noise.SimplexNoise_v2", |b| imagecompose::effect(b, &fxnoise::SIMPLEX_NOISE_V2));
    r.insert("Ops.Gl.ImageCompose.Noise.LayerNoise_v3", |b| imagecompose::effect(b, &fxnoise::LAYER_NOISE_V3));
    r.insert("Ops.Gl.ImageCompose.Noise.WorleyNoise_v2", |b| imagecompose::effect(b, &fxnoise::WORLEY_NOISE_V2));
    r
}
