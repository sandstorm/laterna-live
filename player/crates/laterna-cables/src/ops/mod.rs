//! Native op implementations, registered under their cables objName (version included).
//! Each file mirrors the JavaScript op of the same name in cables/src/ops.

mod graphics;
mod arraysx;
mod glmatrix;
mod patchops;
mod customshader;
mod multiport;
mod geomops;
mod webaudio;
#[cfg(feature = "video")]
mod video;
mod mathx;
mod imagecompose;
mod textures;
mod meshes;
pub(crate) mod text;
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
// --- pbr ---
mod pbr;
// --- lights ---
mod lights;
// --- fxcolor ---
mod fxcolor;
// --- fxfilter ---
mod fxfilter;
// --- fxgen ---
mod fxgen;
// --- fxkey ---
mod fxkey;
// --- fxnoise ---
mod fxnoise;
// --- fxuv ---
mod fxuv;
// --- gl2 ---
mod gl2;
mod gradienttex;
// --- str ---
mod strings;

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
    r.insert("Ops.Math.Math", math::math);
    r.insert("Ops.Math.MathExpression", math::math_expression);
    r.insert("Ops.Graphics.DepthTest", graphics::depth_test);
    r.insert("Ops.Gl.DepthTest", graphics::depth_test);
    r.insert("Ops.Gl.AspectRatio", legacy::aspect_ratio);
    r.insert("Ops.Math.Abs", values::abs);
    r.insert("Ops.Math.Compare.Equals", values::equals);
    r.insert("Ops.Number.Integer", values::integer);
    r.insert("Ops.Value.Number", values::value_number);
    r.insert("Ops.Boolean.Not", values::not);
    r.insert("Ops.Gl.ClearColor", graphics::clear_color);
    r.insert("Ops.Graphics.Transform", graphics::transform);
    r.insert("Ops.Gl.Matrix.Scale", graphics::scale);
    r.insert("Ops.Gl.Shader.BasicMaterial_v3", graphics::basic_material_v3);
    r.insert("Ops.Gl.Shader.BasicMaterial_v2", graphics::basic_material_v2);
    r.insert("Ops.Gl.RandomCluster", graphics::random_cluster);
    r.insert("Ops.Graphics.Meshes.Rectangle_v4", meshes::rectangle_v4);
    r.insert("Ops.Gl.Meshes.Rectangle_v4", meshes::rectangle_v4); // same op before the Graphics namespace
    r.insert("Ops.Gl.Meshes.Rectangle_v2", meshes::rectangle_v2);
    r.insert("Ops.Graphics.Meshes.Sphere_v2", meshes::sphere_v2);
    r.insert("Ops.Gl.Meshes.Sphere_v2", meshes::sphere_v2); // same op before the Graphics namespace
    // old Cube_v2: same geometry with Bias 0 (all corpus uses); its tangents differ (front -X instead of +Y)
    r.insert("Ops.Gl.Meshes.Cube_v2", meshes::cube_v2);
    r.insert("Ops.Graphics.Meshes.Circle_v4", meshes::circle_v4);
    r.insert("Ops.Graphics.Meshes.Circle_v3", meshes::circle_v3);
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
    r.insert("Ops.Devices.Mouse.Mouse_v3", inputs::mouse_v3);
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
    r.insert("Ops.Array.StringToArray_v3", arrays::string_to_array_v3);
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
    r.insert("Ops.Gl.Shader.PointMaterial_v3", points::point_material_v3);
    r.insert("Ops.Gl.Shader.PointMaterial_v4", points::point_material_v4);
    r.insert("Ops.Gl.Shader.PointMaterial_v6", points::point_material_v6);
    r.insert("Ops.Gl.MeshInstancer_v2", points::mesh_instancer_v2);
    r.insert("Ops.Gl.MeshInstancer_v4", points::mesh_instancer_v4);
    r.insert("Ops.Graphics.Geometry.GeometryUnIndex", points::geometry_unindex);
    r.insert("Ops.Graphics.Geometry.ScaleGeometry", points::scale_geometry);
    r.insert("Ops.Gl.Geometry.GeometryUnIndex", points::geometry_unindex);
    r.insert("Ops.Gl.RenderGeometry", points::render_geometry);
    // --- materials ---
    r.insert("Ops.Gl.Phong.LambertMaterial", materials::lambert_material);
    r.insert("Ops.Gl.Phong.LambertMaterial_v2", materials::lambert_material_v2);
    r.insert("Ops.Gl.Shader.MatCapMaterial", materials::matcap_material);
    r.insert("Ops.Gl.Shader.MatCapMaterialNew", materials::matcap_material); // old name, same op
    r.insert("Ops.Gl.Shader.MatCapMaterial_v3", materials::matcap_material_v3);
    r.insert("Ops.Gl.Shader.WireframeMaterial", materials::wireframe_material);
    r.insert("Ops.Gl.Shader.WireframeMaterial_v2", materials::wireframe_material_v2);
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
    r.insert("Ops.Gl.ImageCompose.ImageCompose_v2", legacy::image_compose_v2);
    r.insert("Ops.Gl.TextureEffects.ImageCompose_v2", legacy::image_compose_v2);
    r.insert("Ops.Gl.ImageCompose.ImageCompose_v3", imagecompose::image_compose_v3);
    r.insert("Ops.Gl.TextureEffects.ImageCompose_v3", imagecompose::image_compose_v3);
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
    r.insert("Ops.Gl.ShaderEffects.ColorArea_v5", shadereffects::color_area_v5);
    r.insert("Ops.Gl.ShaderEffects.FresnelGlow", shadereffects::fresnel_glow);
    r.insert("Ops.Gl.ShaderEffects.TransformTextureCoordinates", shadereffects::transform_texture_coordinates);
    r.insert("Ops.Gl.Shader.CustomShader_v2", customshader::custom_shader_v2);
    // --- geomtex ---
    r.insert("Ops.Gl.Meshes.GeometryToTexture_v3", geomtex::geometry_to_texture_v3);
    r.insert("Ops.Gl.Meshes.PointCloudFromTexture", geomtex::point_cloud_from_texture);
    // --- gltf ---
    r.insert("Ops.Gl.GLTF.GltfScene_v4", gltf::gltf_scene_v4);
    r.insert("Ops.Gl.GLTF.GltfScene_v5", gltf::gltf_scene_v5);
    r.insert("Ops.Gl.GLTF.GltfNode_v2", gltf::gltf_node_v2);
    r.insert("Ops.Gl.GLTF.GltfGeometry", gltf::gltf_geometry);
    r.insert("Ops.Gl.GLTF.GltfSetMaterial", gltf::gltf_set_material);
    r.insert("Ops.Gl.GLTF.GltfTexture", gltf::gltf_texture);
    r.insert("Ops.Gl.GLTF.GltfTexture_v2", gltf::gltf_texture_v2);
    // --- pbr ---
    r.insert("Ops.Gl.Pbr.PbrEnvironmentLight", pbr::pbr_environment_light);
    r.insert("Ops.Gl.Pbr.PbrMaterial", pbr::pbr_material);
    r.insert("Ops.Gl.Pbr.PbrMaterial_v2", pbr::pbr_material_v2);
    r.insert("Ops.Gl.Pbr.PbrMaterial_v3", pbr::pbr_material_v3);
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
    // --- fxcolor ---
    r.insert("Ops.Gl.ImageCompose.Vibrance", |b| imagecompose::effect(b, &fxcolor::VIBRANCE));
    r.insert("Ops.Gl.ImageCompose.LUTMap", fxcolor::lut_map);
    r.insert("Ops.Gl.ImageCompose.GammaCorrection_v2", |b| imagecompose::effect(b, &fxcolor::GAMMA_CORRECTION_V2));
    r.insert("Ops.Gl.ImageCompose.ColorBalance_v2", |b| imagecompose::effect(b, &fxcolor::COLOR_BALANCE_V2));
    r.insert("Ops.Gl.ImageCompose.Desaturate", |b| imagecompose::effect(b, &fxcolor::DESATURATE));
    r.insert("Ops.Gl.ImageCompose.Alpha", |b| imagecompose::effect(b, &fxcolor::ALPHA));
    r.insert("Ops.Gl.ImageCompose.PixelColor", |b| imagecompose::effect(b, &fxcolor::PIXEL_COLOR));
    r.insert("Ops.Gl.ImageCompose.RgbToHsvTexture", |b| imagecompose::effect(b, &fxcolor::RGB_TO_HSV_TEXTURE));
    r.insert("Ops.Gl.ImageCompose.ColorChannel_v3", |b| imagecompose::effect(b, &fxcolor::COLOR_CHANNEL_V3));
    r.insert("Ops.Gl.ImageCompose.Math.ColorMapRange", |b| imagecompose::effect(b, &fxcolor::COLOR_MAP_RANGE));
    r.insert("Ops.Gl.ImageCompose.Math.RgbTransform_v2", |b| imagecompose::effect(b, &fxcolor::RGB_TRANSFORM_V2));
    r.insert("Ops.Gl.ImageCompose.Math.RgbMath", |b| imagecompose::effect(b, &fxcolor::RGB_MATH));
    r.insert("Ops.Gl.ImageCompose.Math.Normalize", |b| imagecompose::effect(b, &fxcolor::NORMALIZE));
    // --- fxfilter ---
    r.insert("Ops.Gl.ImageCompose.Sharpen", |b| imagecompose::effect(b, &fxfilter::SHARPEN));
    r.insert("Ops.Gl.ImageCompose.Denoise", |b| imagecompose::effect(b, &fxfilter::DENOISE));
    r.insert("Ops.Gl.ImageCompose.Emboss", |b| imagecompose::effect(b, &fxfilter::EMBOSS));
    r.insert("Ops.Gl.ImageCompose.ToNormalMap_v2", |b| imagecompose::effect(b, &fxfilter::TO_NORMAL_MAP_V2));
    r.insert("Ops.Gl.ImageCompose.FXAA", |b| imagecompose::effect(b, &fxfilter::FXAA));
    r.insert("Ops.Gl.ImageCompose.Vignette_v3", |b| imagecompose::effect(b, &fxfilter::VIGNETTE_V3));
    r.insert("Ops.Gl.ImageCompose.Dither_v2", |b| imagecompose::effect(b, &fxfilter::DITHER_V2));
    r.insert("Ops.Gl.ImageCompose.RoundCorners", |b| imagecompose::effect(b, &fxfilter::ROUND_CORNERS));
    r.insert("Ops.Gl.ImageCompose.Border_v2", |b| imagecompose::effect(b, &fxfilter::BORDER_V2));
    r.insert("Ops.Gl.ImageCompose.PseudoLensFlares", |b| imagecompose::effect(b, &fxfilter::PSEUDO_LENS_FLARES));
    r.insert("Ops.Gl.ImageCompose.LensScratches_v2", |b| imagecompose::effect(b, &fxfilter::LENS_SCRATCHES_V2));
    r.insert("Ops.Gl.ImageCompose.LensDirt_v2", |b| imagecompose::effect(b, &fxfilter::LENS_DIRT_V2));
    r.insert("Ops.Gl.ImageCompose.OnePassBlur", fxfilter::one_pass_blur);
    // --- fxgen ---
    r.insert("Ops.Gl.ImageCompose.CheckerBoard_v2", |b| imagecompose::effect(b, &fxgen::CHECKER_BOARD_V2));
    r.insert("Ops.Gl.ImageCompose.Stripes_v4", |b| imagecompose::effect(b, &fxgen::STRIPES_V4));
    r.insert("Ops.Gl.ImageCompose.GridTexture_v2", |b| imagecompose::effect(b, &fxgen::GRID_TEXTURE_V2));
    r.insert("Ops.Gl.ImageCompose.CircleTexture_v4", |b| imagecompose::effect(b, &fxgen::CIRCLE_TEXTURE_V4));
    r.insert("Ops.Gl.ImageCompose.RectangleTexture_v5", |b| imagecompose::effect(b, &fxgen::RECTANGLE_TEXTURE_V5));
    r.insert("Ops.Gl.ImageCompose.Shapes2d_v2", |b| imagecompose::effect(b, &fxgen::SHAPES2D_V2));
    r.insert("Ops.Gl.ImageCompose.Gradient_v2", |b| imagecompose::effect(b, &fxgen::GRADIENT_V2));
    r.insert("Ops.Gl.ImageCompose.Waveform_v3", |b| imagecompose::effect(b, &fxgen::WAVEFORM_V3));
    r.insert("Ops.Gl.ImageCompose.Plasma_v2", |b| imagecompose::effect(b, &fxgen::PLASMA_V2));
    // --- fxkey ---
    macro_rules! fxkey {
        ($( $name:literal => $spec:ident ),* $(,)?) => {
            $( r.insert($name, { fn ctor(b: &mut Builder) -> Box<dyn Op> { imagecompose::effect(b, &fxkey::$spec) } ctor }); )*
        };
    }
    fxkey!(
        "Ops.Gl.ImageCompose.ChromaKeyAlpha" => CHROMA_KEY_ALPHA,
        "Ops.Gl.ImageCompose.LumaKey_v3" => LUMA_KEY_V3,
        "Ops.Gl.ImageCompose.AlphaMask_v2" => ALPHA_MASK_V2,
        "Ops.Gl.ImageCompose.Mix" => MIX,
        "Ops.Gl.ImageCompose.TextureDifference_v2" => TEXTURE_DIFFERENCE_V2,
        "Ops.Gl.ImageCompose.PixelDifference" => PIXEL_DIFFERENCE,
        "Ops.Gl.ImageCompose.Math.Round" => MATH_ROUND,
        "Ops.Gl.ImageCompose.TexMathModulo" => TEX_MATH_MODULO,
        "Ops.Gl.ImageCompose.Math.TexMathCompare" => TEX_MATH_COMPARE,
        "Ops.Gl.ImageCompose.Float32ToRgbeTexture" => FLOAT32_TO_RGBE,
        "Ops.Gl.ImageCompose.Math.RgbeToFloat32Texture" => RGBE_TO_FLOAT32,
        "Ops.Gl.ImageCompose.DepthTexture_v2" => DEPTH_TEXTURE_V2,
        "Ops.Gl.ImageCompose.DepthTextureFocus_v2" => DEPTH_TEXTURE_FOCUS_V2,
    );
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
    r.insert("Ops.Gl.ImageCompose.Noise.Noise_v2", |b| imagecompose::effect(b, &fxnoise::NOISE_V2));
    // --- fxuv ---
    macro_rules! fx { ($( $n:literal => $s:ident ),* $(,)?) => { $( r.insert($n, { fn ctor(b: &mut Builder) -> Box<dyn Op> { imagecompose::effect(b, &fxuv::$s) } ctor }); )* }; }
    fx!(
        "Ops.Gl.ImageCompose.Flip" => FLIP, "Ops.Gl.ImageCompose.BulgePinch" => BULGE_PINCH, "Ops.Gl.ImageCompose.PolarCoords" => POLAR_COORDS,
        "Ops.Gl.ImageCompose.Twirl_v4" => TWIRL_V4, "Ops.Gl.ImageCompose.Mirror" => MIRROR, "Ops.Gl.ImageCompose.RepeatTexture_v2" => REPEAT_TEXTURE_V2,
        "Ops.Gl.ImageCompose.RotateTexture_v2" => ROTATE_TEXTURE_V2, "Ops.Gl.ImageCompose.SkewStretchImage_v2" => SKEW_STRETCH_IMAGE_V2,
        "Ops.Gl.ImageCompose.ScaleTexture_v3" => SCALE_TEXTURE_V3, "Ops.Gl.ImageCompose.PixelDisplacement_v4" => PIXEL_DISPLACEMENT_V4,
        "Ops.Gl.ImageCompose.RGBOffset_v2" => RGB_OFFSET_V2, "Ops.Gl.ImageCompose.PatternLookup_v2" => PATTERN_LOOKUP_V2, "Ops.Gl.ImageCompose.Interlace" => INTERLACE,
    );
    // --- arr3 ---
    r.insert("Ops.Array.ArrayGetNumber", arrays::array_get_number);
    r.insert("Ops.Array.ArrayGetString", arrays::array_get_string);
    r.insert("Ops.Array.ArrayChunk", arrays::array_chunk);
    r.insert("Ops.Array.ArrayBuffer", arrays::array_buffer);
    r.insert("Ops.Array.PointArray.CircularPoints_v2", arrays::circular_points_v2);
    r.insert("Ops.Array.ArrayMath", arrays::array_math);
    // --- gl2 ---
    r.insert("Ops.Gl.ClearDepth", gl2::clear_depth);
    r.insert("Ops.Gl.Textures.SwitchTextures_v2", gl2::switch_textures_v2);
    r.insert("Ops.Gl.CanvasInfo", gl2::canvas_info);
    r.insert("Ops.Gl.Matrix.Camera", gl2::camera);
    r.insert("Ops.Gl.Matrix.Camera_v2", gl2::camera_v2);
    r.insert("Ops.Gl.Orthogonal_v2", gl2::orthogonal_v2);
    r.insert("Ops.Gl.LayerSequence", gl2::layer_sequence);
    r.insert("Ops.Gl.ImageCompose.MultiDrawImage", imagecompose::multi_draw_image);
    r.insert("Ops.Gl.GradientTexture", gradienttex::gradient_texture);
    r.insert("Ops.Math.Pow", values::pow);
    r.insert("Ops.Math.TriggerRandomNumber_v3", logic::trigger_random_number_v3);
    // --- gl3 ---
    r.insert("Ops.Gl.ShaderEffects.VertexDisplacementMap_v4", materials::vertex_displacement_map_v4);
    r.insert("Ops.Gl.ShaderEffects.PerlinAreaDeform_v4", materials::perlin_area_deform_v4);
    r.insert("Ops.Gl.Meshes.Line", meshes::line);
    r.insert("Ops.Gl.Meshes.LinesArray", meshes::lines_array);
    r.insert("Ops.Gl.Meshes.Grid", meshes::grid);
    r.insert("Ops.Gl.RenderGeometry_v2", points::render_geometry_v2);
    r.insert("Ops.Gl.Meshes.SimpleSpline_v2", points::simple_spline_v2);
    r.insert("Ops.Gl.Phong.PhongMaterial_v6", lights::phong_material_v6);
    // --- math2 ---
    r.insert("Ops.Math.OneMinus", math::one_minus);
    r.insert("Ops.Math.FlipSign", math::flip_sign);
    r.insert("Ops.Math.Floor", math::floor);
    r.insert("Ops.Math.Max", math::max);
    r.insert("Ops.Math.Min_v3", math::min_v3);
    r.insert("Ops.Boolean.And", math::bool_and);
    r.insert("Ops.Boolean.Or", math::bool_or);
    r.insert("Ops.Color.HSBtoRGB", math::hsb_to_rgb);
    r.insert("Ops.Math.Incrementor", math::incrementor);
    r.insert("Ops.Math.RandomNumbers_v2", logic::random_numbers_v2);
    r.insert("Ops.Value.ToggleNumber", math::toggle_number);
    r.insert("Ops.Value.NumberSwitchBoolean", math::number_switch_boolean);
    r.insert("Ops.Anim.SimpleAnim", animops::simple_anim);
    r.insert("Ops.Anim.LFO", animops::lfo);
    r.insert("Ops.Anim.RandomAnim", animops::random_anim);
    r.insert("Ops.Math.Ease", animops::ease);
    // --- str ---
    r.insert("Ops.String.NumberToString_v2", strings::number_to_string_v2);
    r.insert("Ops.String.StringEditor", strings::string_editor);
    r.insert("Ops.String.Concat_v2", strings::concat_v2);
    r.insert("Ops.String.ConcatMulti_v2", strings::concat_multi_v2);
    r.insert("Ops.String.StringNew2Old", strings::string_new2old);
    r.insert("Ops.String.SwitchStringBoolean", strings::switch_string_boolean);
    r.insert("Ops.String.StringCompose_v3", strings::string_compose_v3);
    // --- te ---
    // old namespace, same op id and identical export code (ports, logic, shader) as the ImageCompose ports
    effects!(r,
        "Ops.Gl.TextureEffects.Hue" => HUE,
        "Ops.Gl.TextureEffects.EdgeDetection_v4" => EDGE_DETECTION_V4,
        "Ops.Gl.TextureEffects.BrightnessContrast" => BRIGHTNESS_CONTRAST,
    );
    r.insert("Ops.Gl.TextureEffects.Twirl_v4", |b| imagecompose::effect(b, &fxuv::TWIRL_V4));
    r.insert("Ops.Gl.TextureEffects.Noise.Noise_v2", |b| imagecompose::effect(b, &fxnoise::NOISE_V2));
    r.insert("Ops.Gl.TextureEffects.DrawImage_v3", legacy::draw_image_v3_texfx);
    r.insert("Ops.Gl.TextureEffects.Levels", |b| imagecompose::effect(b, &legacy::LEVELS_V1));
    r.insert("Ops.Gl.TextureEffects.Kaleidoscope", |b| imagecompose::effect(b, &legacy::KALEIDOSCOPE_V1));
    r.insert("Ops.Gl.TextureEffects.PolarCoords", |b| imagecompose::effect(b, &legacy::POLAR_COORDS));
    r.insert("Ops.Gl.TextureEffects.CircleTexture_v2", |b| imagecompose::effect(b, &legacy::CIRCLE_TEXTURE_V2));
    r.insert("Ops.Gl.TextureEffects.Noise.FBMNoise", |b| imagecompose::effect(b, &legacy::FBM_NOISE_V1));
    r.insert("Ops.Gl.Meshes.Rectangle", meshes::rectangle_v1); // same ports and geometry as v2, built eagerly
    // --- trig ---
    r.insert("Ops.Trigger.TriggerSend", triggers::trigger_send);
    r.insert("Ops.Trigger.TriggerReceive", triggers::trigger_receive);
    r.insert("Ops.Trigger.TriggerButton", triggers::trigger_button);
    r.insert("Ops.Trigger.TriggerExtender", triggers::trigger_extender);
    r.insert("Ops.Trigger.TriggerString", triggers::trigger_string);
    r.insert("Ops.Trigger.TriggerNumber", triggers::trigger_number);
    r.insert("Ops.Trigger.IfEqualsThen", triggers::if_equals_then);
    r.insert("Ops.Trigger.TriggerOnChangeString", triggers::trigger_on_change_string);
    r.insert("Ops.Value.TriggerOnChangeNumber", triggers::trigger_on_change_number);
    r.insert("Ops.Trigger.DelayedTrigger", triggers::delayed_trigger);
    r.insert("Ops.Ui.Area", triggers::ui_area);
    r.insert("Ops.Ui.VizTexture", triggers::ui_viz_texture);
    r.insert("Ops.Ui.VizNumber", triggers::ui_viz_number);
    r.insert("Ops.Ui.VizNumberBar", triggers::ui_viz_number_bar);
    r.insert("Ops.Ui.VizBool", triggers::ui_viz_bool);
    r.insert("Ops.Ui.VizArrayTable_v2", triggers::ui_viz_array_table_v2);
    r.insert("Ops.Trigger.TriggerIfIncreased", triggers::trigger_if_increased);
    r.insert("Ops.Html.Utils.PlayButton", triggers::play_button);
    r.insert("Ops.Number.SwitchNumber", values::switch_number);
    r.insert("Ops.Math.Multiply3Numbers", values::multiply_3_numbers);
    r.insert("Ops.Anim.LFO_v3", animops::lfo_v3);
    r.insert("Ops.Array.Array3", arrays::array3);
    r.insert("Ops.Array.ArrayLength_v2", arrays::array_length_v2);
    r.insert("Ops.Array.Math.ArrayMultiply", arrays::array_multiply); // same code as Ops.Array.ArrayMultiply
    r.insert("Ops.String.String_v3", strings::string_v3);
    r.insert("Ops.Graphics.Meshes.Sphere_v3", meshes::sphere_v3);
    r.insert("Ops.Gl.Meshes.Sphere_v3", meshes::sphere_v3); // the same code before the Graphics namespace (export-only)
    r.insert("Ops.Vars.VarTriggerNumber", vars::var_trigger_number);
    #[cfg(feature = "video")]
    r.insert("Ops.Gl.Textures.VideoTexture_v4", video::video_texture_v4);
    r.insert("Ops.WebAudio.AudioInput_v3", webaudio::audio_input_v3);
    r.insert("Ops.WebAudio.AudioInput_v2", webaudio::audio_input_v2);
    r.insert("Ops.WebAudio.Gain", webaudio::gain);
    r.insert("Ops.WebAudio.AudioOutput_v2", webaudio::audio_output_v2);
    r.insert("Ops.WebAudio.AudioAnalyzer_v2", webaudio::audio_analyzer_v2);
    r.insert("Ops.Math.Ceil", mathx::ceil);
    r.insert("Ops.Math.Exp", mathx::exp);
    r.insert("Ops.Math.Log", mathx::log);
    r.insert("Ops.Math.Sqrt", mathx::sqrt);
    r.insert("Ops.Math.Fract", mathx::fract);
    r.insert("Ops.Math.Degrees", mathx::degrees);
    r.insert("Ops.Math.Radians", mathx::radians);
    r.insert("Ops.Math.Pi", mathx::pi);
    r.insert("Ops.Math.NumberDivisible", mathx::number_divisible);
    r.insert("Ops.Math.IsNumberRising", mathx::is_number_rising);
    r.insert("Ops.Math.Compare.IsEven", mathx::is_even);
    r.insert("Ops.Math.DegreeToVector", mathx::degree_to_vector);
    r.insert("Ops.Math.Atan2", mathx::atan2);
    r.insert("Ops.Math.Difference", mathx::difference);
    r.insert("Ops.Math.Interpolate", mathx::interpolate);
    r.insert("Ops.Math.Compare.GreaterOrEquals", mathx::greater_or_equals);
    r.insert("Ops.Math.Compare.BetweenEquals", mathx::between_equals);
    r.insert("Ops.Math.IndexFraction", mathx::index_fraction);
    r.insert("Ops.Math.VectorLength", mathx::vector_length);
    r.insert("Ops.Math.AddUp", mathx::add_up);
    r.insert("Ops.Math.Distance2d", mathx::distance_2d);
    r.insert("Ops.Math.Normalize", mathx::normalize);
    r.insert("Ops.Math.CircleCoordinates", mathx::circle_coordinates);
    r.insert("Ops.Math.AngleBetweenPoints", mathx::angle_between_points);
    r.insert("Ops.Math.PointInRectangle2d", mathx::point_in_rectangle_2d);
    r.insert("Ops.Math.Average_v2", mathx::average_v2);
    r.insert("Ops.Math.Sign", mathx::sign);
    r.insert("Ops.Math.Tangent", mathx::tangent);
    r.insert("Ops.Math.Cosine", mathx::cosine);
    r.insert("Ops.Math.RoundEven_v2", mathx::round_even_v2);
    r.insert("Ops.Math.ButterflyCurve_v2", mathx::butterfly_curve_v2);
    r.insert("Ops.Math.Compare.CompareNumbers", mathx::compare_numbers);
    r.insert("Ops.Math.Compare.IfBetweenThen", mathx::if_between_then);
    r.insert("Ops.Math.Cross", mathx::cross);
    r.insert("Ops.Math.Delta", mathx::delta);
    r.insert("Ops.Math.Distance3d_v2", mathx::distance_3d_v2);
    r.insert("Ops.Math.MaxSinceReset_v2", mathx::max_since_reset_v2);
    r.insert("Ops.Math.MinSinceReset_v2", mathx::min_since_reset_v2);
    r.insert("Ops.Math.MulMatrixXyz", mathx::mul_matrix_xyz);
    r.insert("Ops.Math.RandomCounter_v4", mathx::random_counter_v4);
    r.insert("Ops.Math.RotationFromNormal", mathx::rotation_from_normal);
    r.insert("Ops.Math.SchlickBias", mathx::schlick_bias);
    r.insert("Ops.Math.SimpleMovingAverage", mathx::simple_moving_average);
    r.insert("Ops.Math.TriggerRandomNumber_v4", mathx::trigger_random_number_v4);
    r.insert("Ops.Math.MercatorCoord", mathx::mercator_coord);
    r.insert("Ops.Math.MapGeoCoordsSpherical", mathx::map_geo_coords_spherical);
    r.insert("Ops.Gl.Perspective", gl2::perspective);
    r.insert("Ops.Gl.Matrix.LookatCamera", gl2::lookat_camera);
    r.insert("Ops.Trigger.TriggerIfDecreased", triggers::trigger_if_decreased);
    r.insert("Ops.Trigger.RouteTrigger", triggers::route_trigger);
    r.insert("Ops.Json.SwitchObject", triggers::switch_object);
    r.insert("Ops.Html.WindowHasFocus", triggers::window_has_focus);
    r.insert("Ops.Number.PreviousNumberStore", values::previous_number_store);
    r.insert("Ops.Array.ArraySum", arrays::array_sum);
    r.insert("Ops.Array.ArrayPack3", arrays::array_pack3);
    r.insert("Ops.Array.ArrayUnpack3", arrays::array_unpack3);
    r.insert("Ops.Array.MapRangeArray", arrays::map_range_array);
    r.insert("Ops.Ui.Routing.RouteObject", triggers::ui_route_object);
    r.insert("Ops.Ui.VizLogger", triggers::ui_viz_logger);
    r.insert("Ops.Color.HexToRGB_v2", logic::hex_to_rgb_v2);
    r.insert("Ops.String.SwitchString", logic::switch_string);
    r.insert("Ops.Number.RouteNumber", logic::route_number);
    r.insert("Ops.Number.TriggerOnChangeNumber_v2", logic::trigger_on_change_number_v2);
    r.insert("Ops.Gl.TriggerOnCanvasResize", logic::trigger_on_canvas_resize);
    r.insert("Ops.Ui.Comment_v2", triggers::ui_comment_v2);
    // --- vars2 ---
    r.insert("Ops.Vars.VarGetObject_v2", vars::var_get_object_v2);
    r.insert("Ops.Vars.VarSetObject_v2", vars::var_set_object_v2);
    r.insert("Ops.Vars.VarSetArray_v2", vars::var_set_array_v2);
    r.insert("Ops.Vars.VarGetTexture_v2", vars::var_get_texture_v2);
    r.insert("Ops.Vars.VarSetTexture_v2", vars::var_set_texture_v2);
    r.insert("Ops.Json.ParseObject_v2", vars::parse_object_v2);
    r.insert("Ops.Json.ObjectGetNumber_v2", vars::object_get_number_v2);
    r.insert("Ops.Json.ObjectGetObject_v2", vars::object_get_object_v2);
    r.insert("Ops.Json.ObjectGetString", vars::object_get_string);
    arraysx::register(&mut r);
    glmatrix::register(&mut r);
    glmatrix::register_state(&mut r);
    patchops::register(&mut r);
    multiport::register(&mut r);
    geomops::register(&mut r);
    r
}
