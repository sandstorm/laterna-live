//! The `Op` trait (the hooks a ported op implements) and the op slots of a patch.

use super::builder::Builder;
use super::graph::Engine;
use super::value::{PortId, Value};

/// An op implementation. Ports are created by its constructor through `Builder`.
pub trait Op {
    fn changed(&mut self, _e: &mut Engine, _port: PortId) {}
    fn triggered(&mut self, _e: &mut Engine, _port: PortId) {}
    fn anim_frame(&mut self, _e: &mut Engine, _time: f64) {}
    /// after the whole patch is created and linked (assets load here)
    fn patch_loaded(&mut self, _e: &mut Engine) {}
    /// Patch.EVENT_VALUESSET / op.onLoadedValueSet: every op is created and has its values, no links yet
    fn values_set(&mut self, _e: &mut Engine) {}
    /// op.init: after every op's onLoaded (`patch_loaded`), before port variables are bound (Patch.deSerialize)
    fn init(&mut self, _e: &mut Engine) {}
    /// a "change" listener this op registered on a patch variable (`Engine::var_on`) fired
    fn var_changed(&mut self, _e: &mut Engine, _listener: u64, _v: &Value) {}
    /// patch event "variablesChanged" (a variable was created), see `Builder::on_variables_changed`
    fn variables_changed(&mut self, _e: &mut Engine) {}
    /// this op's function in patch.config was called (`Engine::call_function`)
    fn called(&mut self, _e: &mut Engine, _args: &Value) {}
    /// work due before the frame at `now` (registered with Builder::before_frame): browser timers
    /// (setTimeout fires between animation frames)
    fn before_frame(&mut self, _e: &mut Engine, _now: f64) {}
    /// port.onLinkChanged: a link to `port` (one of this op's ports) was added
    fn link_changed(&mut self, _e: &mut Engine, _port: PortId) {}
    /// cgl.addNextFrameOnceCallback: runs in the next renderStart (see Engine::add_next_frame_once)
    fn frame_once(&mut self, _e: &mut Engine) {}
}

pub type Constructor = fn(&mut Builder) -> Box<dyn Op>;

pub struct OpSlot {
    pub name: String,
    pub id: String,
    pub ports: Vec<PortId>,
    pub imp: Option<Box<dyn Op>>,
    pub supported: bool,
    /// uiAttribs.title: the name given in the editor (empty: none)
    pub title: String,
}
