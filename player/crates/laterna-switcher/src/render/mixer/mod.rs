//! Mixer: draws rendered pictures (textures) onto a framebuffer: added with weights (an ME's AUTO, a cross-dissolve:
//! out = layer0 * (1 - t) + layer1 * t), laid over (keys), scaled up, dimmed. `shaders`: its two programs.

mod mixer;
mod shaders;

pub use mixer::Mixer;
