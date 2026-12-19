//! The show's state (laterna_core::show_state) while the switcher runs: one owner, changed by calls, kept by the
//! `Store` (laterna-store-folder writes it on its own thread). The MEs read what they need in every frame (frame
//! rate caps, render scales, restart on take, brightness) from a `PerFrame` that is swapped whenever it changes: the
//! frame loop never waits for the lock the page and the controller take.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use arc_swap::ArcSwap;
use laterna_core::catalog::Scene;
use laterna_core::show_state::{Layout, LastOn, PerFrame, ShowState, Values, PRESETS};
use laterna_core::store::Store;
use parking_lot::Mutex;
use serde_json::Value;

pub struct State {
    state: Mutex<ShowState>,
    per_frame: ArcSwap<PerFrame>,
    store: Box<dyn Store>,
    /// --restart-at-take: backgrounds restart on take too
    restart_backgrounds: bool,
    /// the state as last handed out (`shared`); None after a change
    shared: Mutex<Option<Arc<ShowState>>>,
    /// a measuring run (measure.rs): what was on air last is neither used nor changed
    pub measuring: AtomicBool,
    /// the layer shown, per ME (not kept)
    layer: Mutex<HashMap<String, usize>>,
}

impl State {
    /// The state `store` kept; a SEL scene that is gone is none.
    pub fn load(store: Box<dyn Store>, scenes: &[Scene], restart_backgrounds: bool) -> Result<State, String> {
        let mut s = store.load()?;
        if s.sel.as_ref().is_some_and(|id| !scenes.iter().any(|e| e.id == *id)) {
            s.sel = None;
        }
        Ok(State {
            per_frame: ArcSwap::from_pointee(s.per_frame(restart_backgrounds)),
            state: Mutex::new(s),
            shared: Default::default(),
            store,
            restart_backgrounds,
            measuring: AtomicBool::new(false),
            layer: Default::default(),
        })
    }

    /// What the frame loop reads (no lock).
    pub fn per_frame(&self) -> Arc<PerFrame> {
        self.per_frame.load_full()
    }

    /// Reads the state.
    pub fn read<R>(&self, f: impl FnOnce(&ShowState) -> R) -> R {
        f(&self.state.lock())
    }

    /// Changes the state: then published to the MEs (if what they read changed) and handed to the store.
    pub fn change<R>(&self, f: impl FnOnce(&mut ShowState) -> R) -> R {
        let mut s = self.state.lock();
        let r = f(&mut s);
        *self.shared.lock() = None;
        let pf = s.per_frame(self.restart_backgrounds);
        if *self.per_frame.load().as_ref() != pf {
            self.per_frame.store(Arc::new(pf));
        }
        self.store.save(&s);
        r
    }

    /// Writes what is not written yet (quitting).
    pub fn flush(&self) {
        self.store.flush();
    }

    /// The whole state as the page reads it ("layout").
    pub fn to_json(&self) -> Value {
        self.read(|s| s.to_json())
    }

    /// A layout from the page, in effect at once; the control values, presets and the rest stay.
    pub fn set_layout(&self, l: Layout) {
        self.change(|s| s.set_layout(l));
    }

    /// The whole state, for the snapshot (the same `Arc` until it changes).
    pub fn shared(&self) -> Arc<ShowState> {
        self.shared.lock().get_or_insert_with(|| Arc::new(self.state.lock().clone())).clone()
    }

    /// The layer (laterna_core::layers) an ME shows, on the control page and the controller alike.
    pub fn layer(&self, me: &str) -> usize {
        self.layer.lock().get(me).copied().unwrap_or(0)
    }
    pub fn set_layer(&self, me: &str, n: usize) {
        self.layer.lock().insert(me.to_string(), n.min(laterna_core::layers::LAYERS - 1));
    }

    /// The SEL scene (the page's and the controller's).
    pub fn sel(&self) -> Option<String> {
        self.read(|s| s.sel.clone())
    }
    pub fn set_sel(&self, id: Option<String>) {
        if self.sel() != id {
            self.change(|s| s.sel = id);
        }
    }

    /// What an ME had on program and preview when the show last ran (None: nothing known).
    pub fn last_on(&self, me: &str) -> Option<LastOn> {
        if self.measuring.load(Ordering::Relaxed) {
            return None;
        }
        self.read(|s| s.last_on(me))
    }

    /// Keeps what an ME has on program and preview, for the next start.
    pub fn set_last_on(&self, me: &str, on: LastOn) {
        if self.measuring.load(Ordering::Relaxed) || self.read(|s| s.last_on(me)).as_ref() == Some(&on) {
            return;
        }
        self.change(|s| s.set_last_on(me, on));
    }

    /// These MEs (old name, new name) keep their layers, buttons, brightness and what was on them.
    pub fn rename_mes(&self, renamed: &[(String, String)]) {
        self.change(|s| s.rename_mes(renamed));
    }

    /// --no-restore: starts with black programs and nothing selected, as if the show never ran.
    pub fn forget_last(&self) {
        self.change(|s| {
            s.on.clear();
            s.sel = None;
        });
    }

    /// An ME's brightness 0..1 as last set (1 if never).
    pub fn brightness(&self, me: &str) -> f64 {
        self.read(|s| s.brightness(me))
    }
    pub fn set_brightness(&self, me: &str, v: f64) {
        self.change(|s| s.set_brightness(me, v));
    }

    /// The values set for the scene `id` ({name: value}; the rest are at their defaults).
    pub fn values(&self, id: &str) -> Values {
        self.read(|s| s.values(id))
    }

    /// Which preset slots of `id` hold something.
    pub fn presets(&self, id: &str) -> [bool; PRESETS] {
        self.read(|s| s.presets(id))
    }

    /// What the values of `id` follow: {name: `Follow`'s JSON} (the others are fixed).
    pub fn follows(&self, id: &str) -> Values {
        self.read(|s| s.follows(id))
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use laterna_core::store::testing::MemoryStore;

    /// A state in memory, and its store.
    pub fn in_memory(scenes: &[Scene]) -> (State, Arc<MemoryStore>) {
        let store = Arc::new(MemoryStore::default());
        (State::load(Box::new(store.clone()), scenes, false).unwrap(), store)
    }

    #[test]
    fn changes_reach_the_store_and_the_frame_loop() {
        let (st, store) = in_memory(&[]);
        let before = st.per_frame();
        st.set_sel(Some("x".into()));
        assert!(Arc::ptr_eq(&before, &st.per_frame()), "nothing the MEs read: the same");
        assert_eq!(store.saved().sel.as_deref(), Some("x"));
        st.set_layout(Layout::parse(&serde_json::json!({"order": [], "cap": {"g/a": {"fps": 5}}})).unwrap());
        assert_eq!(st.per_frame().cap("g/a").fps, 5.0);
        let n = store.saves();
        st.set_last_on("A", (None, None));
        st.set_last_on("A", (None, None));
        assert_eq!(store.saves(), n + 1, "the same again: not saved again");
        st.measuring.store(true, Ordering::Relaxed);
        st.set_last_on("A", (Some("x".into()), None));
        assert_eq!(st.last_on("A"), None, "measuring: neither used nor changed");
        st.measuring.store(false, Ordering::Relaxed);
        assert_eq!(st.last_on("A"), Some((None, None)));
    }

    #[test]
    fn sel_that_is_gone_is_none() {
        let store = MemoryStore::new(ShowState { sel: Some("g/gone".into()), ..Default::default() });
        assert_eq!(State::load(Box::new(store), &[], false).unwrap().sel(), None);
    }
}
