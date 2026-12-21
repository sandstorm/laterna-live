use std::path::{Path, PathBuf};

use super::picture::Kind;
use super::*;

fn asset(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..").join(path)
}

/// VP9 with alpha (WebM's alpha_mode): libvpx decodes the alpha stream too
#[test]
fn vp9_alpha_is_kept() {
    let mut v = Video::open(&asset("player/crates/laterna-base-media/tests/alpha.webm"), false, Decode::Hardware { keep_on_gpu: false }).unwrap();
    let Picture::Memory(m) = &v.frame_at(0.0).unwrap().picture else { panic!("on the GPU") };
    assert_eq!((m.layout.kind, m.layout.alpha), (Kind::Planar, true));
}

#[test]
fn software_frames_are_planes_and_loop_on() {
    let mut v = Video::open(&asset("conformance/cases/assets/still.webm"), true, Decode::Software).unwrap();
    assert_eq!((v.width, v.height), (320, 240));
    let f = v.frame_at(0.0).unwrap();
    assert_eq!(f.time, 0.0);
    let Picture::Memory(m) = &f.picture else { panic!("a software frame on the GPU") };
    assert_eq!((m.layout.kind, m.layout.alpha, m.layout.colour), (Kind::Planar, false, colour::Colour { matrix: colour::Matrix::Bt709, full_range: false }));
    // the second pass runs on in time
    let t = v.frame_at(v.duration + 0.5).unwrap().time;
    assert!(t > v.duration && t <= v.duration + 0.5, "{t}");
    // back in time: a seek
    assert!(v.frame_at(0.1).unwrap().time <= 0.1);
}

/// The GPU's decoder where the platform has one (VideoToolbox on a Mac): frames copied to memory, or kept on it and
/// described as planes the shader reads. Where it fails to start (a sandbox without IOSurfaces), software decodes.
#[test]
#[cfg(target_os = "macos")]
fn hardware_frames_or_software_after_all() {
    let clip = asset("shows/showcase/keys-logos/30-key-video-drop/DROP.mov");
    let mut v = Video::open(&clip, false, Decode::Hardware { keep_on_gpu: false }).unwrap();
    let f = v.frame_at(0.5).unwrap();
    let Picture::Memory(m) = &f.picture else { panic!("kept on the GPU") };
    if !f.picture.decoded_on_gpu() {
        assert_eq!(m.layout.kind, Kind::Planar);
        eprintln!("no hardware decoding here: software decoded");
        return;
    }
    assert_eq!(m.layout.kind, Kind::SemiPlanar);
    let mut v = Video::open(&clip, false, Decode::Hardware { keep_on_gpu: true }).unwrap();
    let Picture::Gpu(g) = &v.frame_at(0.5).unwrap().picture else { panic!("not kept on the GPU") };
    let (_, layout) = g.surface().expect("an NV12 IOSurface");
    assert_eq!((layout.kind, layout.bytes, layout.colour.matrix), (Kind::SemiPlanar, 1, colour::Matrix::Bt601));
    let Picture::Memory(m) = g.download().unwrap() else { panic!() };
    assert_eq!((m.width, m.height), (256, 256));
}
