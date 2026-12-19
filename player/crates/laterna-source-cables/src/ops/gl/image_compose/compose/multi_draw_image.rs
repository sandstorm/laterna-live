//! Ops.Gl.ImageCompose.MultiDrawImage
//! Up to 8 images blended onto the effect in one pass. The fragment source is generated: one
//! USE_TEX_n define plus a _blend/cgl_blend function pair per linked texture.

use crate::cgl::{Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::gl::image_compose::effect::DEFAULT_VERT;

const MULTI_NUM: usize = 8;

struct MultiDrawImage {
    next: PortId,
    texs: Vec<PortId>,
    blends: Vec<PortId>,
    masks: Vec<PortId>,
    mask_modes: Vec<PortId>,
    alphas: Vec<PortId>,
    amounts: Vec<PortId>,
    shader: ShaderId,
    /// the inputs the current source was generated from (needsUpdate)
    built: Option<String>,
}

pub fn multi_draw_image(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    b.in_bool("Mask Invert", false);
    let next = b.out_trigger("trigger");
    let mut s = Shader::new("MultiDrawImage", DEFAULT_VERT, "");
    let (mut texs, mut blends, mut masks, mut mask_modes, mut alphas, mut amounts) = (vec![], vec![], vec![], vec![], vec![], vec![]);
    for i in 1..=MULTI_NUM {
        texs.push(b.in_texture(&format!("Texture {i}")));
        blends.push(b.in_string(&format!("Blendmode {i}"), "normal"));
        masks.push(b.in_texture(&format!("Mask {i}")));
        mask_modes.push(b.in_string(&format!("Mask Source {i}"), "R"));
        alphas.push(b.in_string(&format!("Opacity {i}"), "Normal"));
        amounts.push(b.in_float(&format!("Amount {i}"), 1.0));
        s.add_uniform(Stage::Undeclared, &format!("tex{i}"), UniformValue::Tex(0));
        s.add_uniform(Stage::Undeclared, &format!("texMask{i}"), UniformValue::Tex(0));
        s.add_uniform(Stage::Undeclared, &format!("amount{i}"), UniformValue::F1(1.0));
    }
    s.add_uniform(Stage::Undeclared, "tex", UniformValue::Tex(0));
    let shader = b.e.cgl.add_shader(s);
    Box::new(MultiDrawImage { next, texs, blends, masks, mask_modes, alphas, amounts, shader, built: None })
}

/// getBlendCode of the JS op
fn multi_blend_code(idx: usize, name: &str, alpha: &str, has_mask: bool, mask_mode: &str) -> String {
    let mut s = format!("vec3 _blend{idx}(vec3 base,vec3 blend)\n{{\n   vec3 colNew=blend;\n");
    let overlay = "      #define BlendOverlayf(base, blend)  (base < 0.5 ? (2.0 * base * blend) : (1.0 - 2.0 * (1.0 - base) * (1.0 - blend)))\n      colNew=vec3(BlendOverlayf(base.r, blend.r),BlendOverlayf(base.g, blend.g),BlendOverlayf(base.b, blend.b));\n";
    s += match name {
        "multiply" => "       colNew=base*blend;\n",
        "multiply invert" => "       colNew=base* vec3(1.0)-blend;\n",
        "average" => "       colNew=((base + blend) / 2.0);\n",
        "add" => "       colNew=min(base + blend, vec3(1.0));\n",
        "substract" => "       colNew=max(base + blend - vec3(1.0), vec3(0.0));\n",
        "difference" => "       colNew=abs(base - blend);\n",
        "negation" => "       colNew=(vec3(1.0) - abs(vec3(1.0) - base - blend));\n",
        "exclusion" => "       colNew=(base + blend - 2.0 * base * blend);\n",
        "lighten" => "       colNew=max(blend, base);\n",
        "darken" => "       colNew=min(blend, base);\n",
        "overlay" | "hardlight" => overlay,
        "screen" => "      #define BlendScreenf(base, blend)       (1.0 - ((1.0 - base) * (1.0 - blend)))\n      colNew=vec3(BlendScreenf(base.r, blend.r),BlendScreenf(base.g, blend.g),BlendScreenf(base.b, blend.b));\n",
        "softlight" => "      #define BlendSoftLightf(base, blend)    ((blend < 0.5) ? (2.0 * base * blend + base * base * (1.0 - 2.0 * blend)) : (sqrt(base) * (2.0 * blend - 1.0) + 2.0 * base * (1.0 - blend)))\n      colNew=vec3(BlendSoftLightf(base.r, blend.r),BlendSoftLightf(base.g, blend.g),BlendSoftLightf(base.b, blend.b));\n",
        "color dodge" => "      #define BlendColorDodgef(base, blend)   ((blend == 1.0) ? blend : min(base / (1.0 - blend), 1.0))\n      colNew=vec3(BlendColorDodgef(base.r, blend.r),BlendColorDodgef(base.g, blend.g),BlendColorDodgef(base.b, blend.b));\n",
        "color burn" => "      #define BlendColorBurnf(base, blend)    ((blend == 0.0) ? blend : max((1.0 - ((1.0 - base) / blend)), 0.0))\n      colNew=vec3(BlendColorBurnf(base.r, blend.r),BlendColorBurnf(base.g, blend.g),BlendColorBurnf(base.b, blend.b));\n",
        _ => "",
    };
    s += &format!("   return colNew;\n}}\nvec4 cgl_blend{idx}(vec4 oldColor,vec4 newColor,float amount)\n{{\nfloat a=(amount*newColor.a);\n");
    if alpha == "Prev A" {
        s += "a*=oldColor.a;";
    }
    if alpha == "Prev R" {
        s += "a*=oldColor.r;";
    }
    s += &format!("vec4 col = vec4( _blend{idx}(oldColor.rgb, newColor.rgb), 1.0);\ncol = vec4( mix( col.rgb,oldColor.rgb, col.a * 1.0-amount), 1.0);\n");
    if has_mask {
        match mask_mode {
            "R" => s += &format!("newColor.a *= texture(texMask{idx},texCoord).r;\n"),
            "R inv" => s += &format!("newColor.a *= 1.0-texture(texMask{idx},texCoord).r;\n"),
            "A" => s += &format!("newColor.a *= texture(texMask{idx},texCoord).a;\n"),
            "A inv" => s += &format!("newColor.a *= 1.0-texture(texMask{idx},texCoord).a;\n"),
            _ => {}
        }
    }
    s += "col = vec4( mix( oldColor,col, newColor.a));\nreturn col;\n}\n\n";
    s
}

impl MultiDrawImage {
    fn update_source(&mut self, e: &mut Engine) {
        let mut key = String::new();
        for i in 0..MULTI_NUM {
            if e.is_linked(self.texs[i]) {
                key += &format!("{i}|{}|{}|{}|{};", e.get(self.blends[i]).as_str(), e.get(self.alphas[i]).as_str(), e.texture(self.masks[i]).is_some(), e.get(self.mask_modes[i]).as_str());
            }
        }
        if self.built.as_deref() == Some(key.as_str()) {
            return;
        }
        let (mut defines, mut code) = (String::new(), String::new());
        for i in 0..MULTI_NUM {
            if e.is_linked(self.texs[i]) {
                defines += &format!("#define USE_TEX_{}\n", i + 1);
                let mask = e.texture(self.masks[i]).is_some();
                code += &multi_blend_code(i + 1, &e.get(self.blends[i]).as_str(), &e.get(self.alphas[i]).as_str(), mask, &e.get(self.mask_modes[i]).as_str());
            }
        }
        let src = format!("{defines}\n{}", shader!("ops/Ops.Gl.ImageCompose.MultiDrawImage/att_invert.frag")).replace("{{BLENDCODE}}", &code);
        e.cgl.shaders[self.shader].set_source(DEFAULT_VERT, &src);
        self.built = Some(key);
    }
}

impl Op for MultiDrawImage {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let Some(fx) = e.cgl.current_effect.clone() else { return };
        self.update_source(e);
        let src = fx.borrow().current_source();
        {
            let s = &mut e.cgl.shaders[self.shader];
            for i in 0..MULTI_NUM {
                s.set_uniform(&format!("amount{}", i + 1), UniformValue::F1(e.ports[self.amounts[i]].value.num() as f32));
            }
        }
        e.cgl.push_shader(self.shader);
        e.cgl.effect_bind();
        e.cgl.set_texture(0, src.tex);
        let mut slot = 1u32;
        for i in 0..MULTI_NUM {
            for (port, name) in [(self.texs[i], format!("tex{}", i + 1)), (self.masks[i], format!("texMask{}", i + 1))] {
                if let Some(t) = e.texture(port) {
                    if slot < 16 {
                        e.cgl.shaders[self.shader].set_uniform(&name, UniformValue::Tex(slot as i32));
                        e.cgl.set_texture(slot, t.tex);
                        slot += 1;
                    }
                }
            }
        }
        e.cgl.push_blend(false);
        e.cgl.effect_finish();
        e.cgl.pop_blend();
        e.cgl.pop_shader();
        e.trigger(self.next);
    }
}
