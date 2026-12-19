//! Ops.Gl.SaveScreenShot_v3

use crate::engine::{Builder, Engine, Op, PortId};

struct SaveScreenShotV3 {
    finished: PortId,
}

pub fn save_screenshot_v3(b: &mut Builder) -> Box<dyn Op> {
    b.in_string("Filename", "cables");
    b.in_trigger("Screenshot");
    Box::new(SaveScreenShotV3 { finished: b.out_trigger("Finished") })
}

impl Op for SaveScreenShotV3 {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        // No file is written. The browser fires "Finished" once the download was started
        // (asynchronously, >= 100 ms later); here it follows the request directly.
        e.trigger(self.finished);
    }
}
