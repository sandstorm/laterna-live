//! Ops.Html.FontFile / FontFile_v2

use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::gl::textures::texture::resolve_asset;

/// Adds a font file to document.fonts under a family name. The browser loads it asynchronously
/// and reports "Loaded" when done; here the file is read right away and the outputs follow at the
/// next frame.
struct FontFile {
    v2: bool,
    op: crate::engine::OpId,
    file: PortId,
    family: PortId,
    active: Option<PortId>,
    out_loaded: PortId,
    loaded_trigger: PortId,
    /// family of the FontFace currently in document.fonts
    registered: Option<String>,
    /// a load finished (success?): reported at the next frame
    pending: Option<bool>,
}

pub fn font_file(b: &mut Builder) -> Box<dyn Op> {
    let file = b.in_string("file", "");
    let family = b.in_string("family", "");
    let out_loaded = b.out_number("Loaded");
    let loaded_trigger = b.out_trigger("Loaded Trigger");
    Box::new(FontFile { v2: false, op: b.op, file, family, active: None, out_loaded, loaded_trigger, registered: None, pending: None })
}

pub fn font_file_v2(b: &mut Builder) -> Box<dyn Op> {
    let file = b.in_string("file", "");
    let family = b.in_string("family", "");
    let active = b.in_bool("Active", true);
    let out_loaded = b.out_number("Loaded");
    let loaded_trigger = b.out_trigger("Loaded Trigger");
    Box::new(FontFile { v2: true, op: b.op, file, family, active: Some(active), out_loaded, loaded_trigger, registered: None, pending: None })
}

impl FontFile {
    /// addStyle()
    fn add_style(&mut self, e: &mut Engine) {
        if self.v2 {
            if let Some(old) = self.registered.take() {
                e.cgl.fonts.unregister(&old);
            }
            if !self.active.map(|p| e.bool(p)).unwrap_or(true) {
                return;
            }
        }
        let (file, family) = (e.get(self.file).as_str(), e.get(self.family).as_str());
        if file.is_empty() || family.is_empty() {
            return;
        }
        let res = match resolve_asset(e, &file) {
            Some(path) => e.cgl.fonts.register(&family, &path),
            None => Err(format!("file not found: {}", file)),
        };
        match res {
            Ok(()) => {
                self.registered = Some(family);
                self.pending = Some(true);
            }
            Err(err) => {
                e.log.push(format!("FontFile: {}", err));
                self.pending = Some(false);
            }
        }
        e.add_next_frame_once(self.op);
    }
}

impl Op for FontFile {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.file {
            e.set_num(self.out_loaded, 0.0);
        }
        self.add_style(e);
    }

    fn frame_once(&mut self, e: &mut Engine) {
        match self.pending.take() {
            Some(true) => {
                e.set_num(self.out_loaded, 1.0);
                e.trigger(self.loaded_trigger);
            }
            // FontFile_v2 also reports Loaded after a failed load
            Some(false) if self.v2 => e.set_num(self.out_loaded, 1.0),
            _ => {}
        }
    }
}
