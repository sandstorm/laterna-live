//! The GLSL a shader compiles to: its sources with the modules, uniforms, defines and the cables shader libs put in.

use super::definition::Shader;
use super::modules::{ShaderModule, Stage};
use super::uniforms::UniformValue;

/// CGL shader library snippets (generated from cables by tools/vendor-shaders.ts).
const SHADER_LIBS: [(&str, &str); 5] = [
    ("CGL.BLENDMODES3", shader!("lib/blendmodes3.glsl")),
    ("CGL.BLENDMODES", shader!("lib/blendmodes.glsl")),
    ("CGL.LUMINANCE", shader!("lib/luminance.glsl")),
    // cgl_shader_lib.js "CGL.RANDOM_TEX" (the texture is bound to unit 7 by the ops that use it)
    ("CGL.RANDOM_TEX", "\nUNI sampler2D CGLRNDTEX;\nfloat cgl_random(vec2 co)\n{\n    return texture(CGLRNDTEX,co*5711.0).r;\n}\nvec3 cgl_random3(vec2 co)\n{\n    return texture(CGLRNDTEX,co*5711.0).rgb;\n}"),
    // cgl_shader_lib.js "CGL.RANDOM_OLD"
    ("CGL.RANDOM_OLD", "\nfloat cgl_random(vec2 co)\n{\n    return fract(sin(dot(co.xy ,vec2(12.9898,4.1414))) * 432758.5453);\n}\nvec3 cgl_random3(vec2 co)\n{\n    return vec3( cgl_random(co),cgl_random(co+0.5711),cgl_random(co+1.5711));\n}"),
];

impl Shader {
    /// Final GLSL ES 3.00 sources, assembled like CGL.Shader.compile().
    pub fn assemble(&self) -> (String, String) {
        let nl = "\n";
        let header = |stage: &str| {
            format!("#version 300 es\n// \n// {} shader {}\n// \nprecision highp float;\nprecision highp sampler2D;\n\n#define WEBGL2\n#define texture2D texture\n#define UNI uniform\n#define IN in\n#define OUT out\n", stage, self.name)
        };
        let mut vs = header("vertex");
        let mut fs = header("fragment") + "{{DRAWBUFFER}}\n";
        vs += "\n// active mods: --------------- \n";
        fs += "\n// active mods: --------------- \n// no mods used...\n// no mods used...\n";

        let mut defines = String::new();
        if !self.defines.is_empty() {
            defines += "\n// cgl generated\n";
            for (k, v) in &self.defines {
                defines += &format!("#define {} {}{}", k, v, nl);
            }
        }
        // compile(): hasTextureUniforms() adds HAS_TEXTURES (some ops also define it themselves)
        if self.uniforms.iter().any(|u| matches!(u.value, UniformValue::Tex(_))) && !self.has_define("HAS_TEXTURES") {
            defines += "#define HAS_TEXTURES\n";
        }
        let mut uni_v = String::from("\n// cgl generated\n");
        let mut uni_f = String::from("\n// cgl generated\n");
        for (i, u) in self.uniforms.iter().enumerate().filter(|(_, u)| u.stage != Stage::Undeclared) {
            // compile() drops all but the last uniform of a name
            if self.uniforms[i + 1..].iter().any(|o| o.name == u.name) {
                continue;
            }
            let decl = format!("UNI {} {}", Self::glsl_type(&u.value), u.name);
            let raw = format!("uniform {} {}", Self::glsl_type(&u.value), u.name);
            if u.stage != Stage::Vert && !self.frag.contains(&decl) && !self.frag.contains(&raw) {
                uni_f += &format!("{};\n", decl);
            }
            if u.stage != Stage::Frag && !self.vert.contains(&decl) && !self.vert.contains(&raw) {
                uni_v += &format!("{};\n", decl);
            }
        }
        vs = vs + &defines + &uni_v + "\n// -- \n" + &self.vert;
        fs = fs + &defines + &uni_f + "\n// -- \n" + &self.frag;

        // Attributes go into the head, the frag-forwarding assignment into the first module slot.
        let (mut head_v, mut head_f, mut first_body) = (String::new(), String::new(), String::new());
        for a in &self.attributes {
            head_v += &format!("#define ATTRIB_{}\nIN {} {};\n", a.name, a.ty, a.name);
            if let Some(nf) = a.name_frag {
                head_v += &format!("#define ATTRIB_{}\nOUT {} {};\n", nf, a.ty, nf);
                first_body += &format!("\n{}={};", nf, a.name);
                head_f += &format!("#define ATTRIB_{}\nIN {} {};\n", nf, a.ty, nf);
            }
        }
        // modules sorted by priority (stable, like Array.sort), injected slot by slot
        let mut mods: Vec<&ShaderModule> = self.mods.iter().collect();
        mods.sort_by_key(|m| m.priority);
        for (i, slot) in self.modules.iter().enumerate() {
            let mut body_v = if i == 0 { first_body.clone() } else { String::new() };
            let mut body_f = String::new();
            for (j, m) in mods.iter().enumerate().filter(|(_, m)| &m.name == slot) {
                let head = format!("\n//---- MOD: group:{}: idx:{} - prfx:{} - {} ------\n", m.prefix.trim_start_matches("mod").trim_end_matches('_'), j, m.prefix, m.title);
                head_v += &head;
                head_f += &head;
                let title = format!("\n\n//---- MOD: {} / {} ------\n", m.title, m.priority);
                body_v += &title;
                body_f += &title;
                head_v += &m.src_head_vert;
                head_f += &m.src_head_frag;
                body_v += &m.src_body_vert;
                body_f += &m.src_body_frag;
                head_v += "\n//---- end mod ------\n";
                head_f += "\n//---- end mod ------\n";
                body_v += "\n//---- end mod ------\n";
                body_f += "\n//---- end mod ------\n";
                for s in [&mut body_v, &mut body_f, &mut head_v, &mut head_f] {
                    *s = s.replace("{{mod}}", &m.prefix).replace("MOD_", &m.prefix);
                }
            }
            vs = vs.replacen(&format!("{{{{{}}}}}", slot), &body_v, 1);
            fs = fs.replacen(&format!("{{{{{}}}}}", slot), &body_f, 1);
        }
        vs = vs.replacen("{{MODULES_HEAD}}", &head_v, 1);
        fs = fs.replacen("{{MODULES_HEAD}}", &head_f, 1);
        // shader libs ({{CGL.BLENDMODES3}} etc.), as Shader._addLibs
        for (id, src) in SHADER_LIBS {
            vs = vs.replacen(&format!("{{{{{}}}}}", id), src, 1);
            fs = fs.replacen(&format!("{{{{{}}}}}", id), src, 1);
        }
        fs = fs.replacen("{{DRAWBUFFER}}", "out vec4 outColor;\n#define gl_FragColor outColor\n", 1);
        (vs, fs)
    }
}
