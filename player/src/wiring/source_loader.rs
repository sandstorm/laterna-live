//! The source kinds a show folder can hold (source_kinds.rs) as laterna-core's `SourceLoader`.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use laterna_base_gl::OffscreenGlContext;
use laterna_source::{Env, Param, Source};
use laterna_core::ports::{SourceKind, SourceLoader};

use crate::wiring::source_kinds::{source_file, open, stamp, Kind};

/// Cables patches, ISF and Shadertoy shaders, loaded to run in `env`.
pub struct SourceKinds {
    env: Env,
}

impl SourceKinds {
    pub fn new(env: Env) -> SourceKinds {
        SourceKinds { env }
    }
}

impl SourceLoader for SourceKinds {
    fn find(&self, dir: &Path) -> Option<PathBuf> {
        source_file(dir)
    }
    fn kind(&self, file: &Path) -> SourceKind {
        match Kind::of(file) {
            Kind::Cables => SourceKind::Cables,
            Kind::Isf => SourceKind::Isf,
            Kind::Shadertoy => SourceKind::Shadertoy,
            Kind::Timeline => SourceKind::Timeline,
        }
    }
    fn stamp(&self, file: &Path) -> Option<SystemTime> {
        stamp(file)
    }
    fn params(&self, file: &Path) -> Option<Vec<Param>> {
        (Kind::of(file) == Kind::Isf).then(|| laterna_source_isf::file_params(file).unwrap_or_default())
    }
    fn watched(&self, file: &Path) -> bool {
        matches!(Kind::of(file), Kind::Isf | Kind::Shadertoy)
    }
    fn load(&self, ctx: &OffscreenGlContext, file: &Path) -> Result<Box<dyn Source>, String> {
        open(ctx, &file.to_string_lossy(), self.env)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const KINDS: SourceKinds = SourceKinds { env: Env::render(Env::PROTOCOL_SEED) };
    use laterna_switcher::clock::Tick;
    use laterna_core::show::state::{FrameRateCap, RenderScale};
    use laterna_switcher::source::{join_orphans, SourceSpec, SourceThread, Status};
    use laterna_switcher::testing::{read_pixel, wait_ready};
    use laterna_base_gl as gl;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    fn spawn(file: &Path, size: (i32, i32), scale: RenderScale, gl: &OffscreenGlContext) -> SourceThread {
        let spec = SourceSpec { name: "s".into(), file: file.into(), loader: Arc::new(SourceKinds::new(Env::live(Env::PROTOCOL_SEED))), size, scale, held: false };
        SourceThread::spawn(spec, gl.share_group()).unwrap()
    }

    /// The example shaders in shows/showcase/shaders load and render.
    #[test]
    fn example_shaders_compile() {
        let _gl = gl::TEST_LOCK.lock();
        let ctx = OffscreenGlContext::new(32, 18).unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../shows/showcase/shaders");
        let mut n = 0;
        for d in std::fs::read_dir(&root).unwrap().flatten() {
            let Some(file) = KINDS.find(&d.path()) else { continue };
            let mut c = KINDS.load(&ctx, &file).unwrap_or_else(|e| panic!("{}: {}", file.display(), e));
            c.frame(1.0, ctx.fbo);
            assert!(c.take_log().is_empty(), "{}", file.display());
            n += 1;
        }
        assert_eq!(n, 1);
    }

    /// A folder with an ISF shader is a source: its inputs are its params (known before it loads), a value set reaches
    /// its picture.
    #[test]
    fn an_isf_folder_is_a_source() {
        let _gl = gl::TEST_LOCK.lock();
        let dir = std::env::temp_dir().join(format!("cn-isf-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("red.fs"), "/*{\"ISFVSN\": \"2\", \"INPUTS\": [{\"NAME\": \"amount\", \"TYPE\": \"float\", \"DEFAULT\": 0.0}]}*/\nvoid main() { gl_FragColor = vec4(amount, 0.0, 0.0, 1.0); }").unwrap();
        let file = KINDS.find(&dir).unwrap();
        assert_eq!(KINDS.kind(&file), SourceKind::Isf);
        assert_eq!(KINDS.params(&file).unwrap().len(), 1);
        let gl = OffscreenGlContext::new(16, 16).unwrap();
        let s = spawn(&file, (16, 16), RenderScale::default(), &gl);
        s.set_param(&"amount".into(), laterna_source::ParamValue::Float(1.0));
        wait_ready(&s);
        assert_eq!(s.params().iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["amount"]);
        let px = read_pixel(&gl, &s, 0, (8, 8));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(px, [255, 0, 0, 255]);
    }

    /// Sources come and go (restart on take makes a new one per take): nothing of them stays in the share group, also
    /// not of one that renders smaller (a mixer scales it up), or one that does not load.
    #[test]
    fn dropped_sources_free_their_gl_objects() {
        let _gl = gl::TEST_LOCK.lock();
        let dir = std::env::temp_dir().join(format!("cn-source-leak-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let link = |a: &str, p: &str, b: &str, q: &str| serde_json::json!({"objOut": a, "portOut": p, "objIn": b, "portIn": q});
        let patch = serde_json::json!({"ops": [
            {"id": "loop", "objName": "Ops.Gl.MainLoop_v2", "portsOut": [{"name": "trigger", "links": [link("loop", "trigger", "text", "Render"), link("loop", "trigger", "mat", "Render")]}]},
            {"id": "text", "objName": "Ops.Gl.Meshes.TextMesh_v2", "portsIn": [{"name": "Text", "value": "take"}]},
            {"id": "mat", "objName": "Ops.Gl.Shader.BasicMaterial_v3", "portsOut": [{"name": "Next", "links": [link("mat", "Next", "rect", "render")]}]},
            {"id": "rect", "objName": "Ops.Graphics.Meshes.Rectangle_v4"}
        ]});
        let file = dir.join("patch.json");
        std::fs::write(&file, patch.to_string()).unwrap();
        let gl = OffscreenGlContext::new(16, 16).unwrap();
        let before = gl.gl.live_objects();
        let mut during = before;
        for k in 0..9 {
            let (patch, scale) = match k % 3 {
                0 => (file.clone(), RenderScale::default()),
                1 => (file.clone(), RenderScale { div: 2, dither: false }),
                _ => (PathBuf::from("/no/such/patch.json"), RenderScale::default()),
            };
            let s = spawn(&patch, (64, 36), scale, &gl);
            for t in 1..6 {
                s.tick(Tick::frame(t, laterna_core::FrameRate::per_second(50)), FrameRateCap::default());
                std::thread::sleep(Duration::from_millis(20));
            }
            let t = Instant::now();
            while s.status() == Status::Loading && t.elapsed() < Duration::from_secs(10) {
                std::thread::sleep(Duration::from_millis(5));
            }
            if k == 0 {
                assert_eq!(s.status(), Status::Ready);
                during = gl.gl.live_objects();
            }
            drop(s);
            join_orphans();
        }
        let _ = std::fs::remove_dir_all(&dir);
        assert!(during[0] > before[0] && during[1] > before[1] && during[2] > before[2], "they do make some: {:?} {:?}", before, during);
        assert_eq!(gl.gl.live_objects(), before, "programs, buffers, textures (with one source: {:?})", during);
    }
}
