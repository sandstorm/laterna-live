//! cgl.tempData.currentScene: the scene GltfScene sets while its children run, read by GltfNode, GltfGeometry and
//! GltfTexture (a thread-local: ops run synchronously on one thread).

use std::cell::RefCell;
use std::rc::Rc;
use crate::gltf_load::Gltf;

pub(super) type Scene = Rc<RefCell<Gltf>>;

thread_local! {
    /// cgl.tempData.currentScene
    static CURRENT_SCENE: RefCell<Option<Scene>> = const { RefCell::new(None) };
}

pub(super) fn current_scene() -> Option<Scene> {
    CURRENT_SCENE.with(|c| c.borrow().clone())
}

pub(super) fn set_current_scene(s: Option<Scene>) -> Option<Scene> {
    CURRENT_SCENE.with(|c| std::mem::replace(&mut *c.borrow_mut(), s))
}
