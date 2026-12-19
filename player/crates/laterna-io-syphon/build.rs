//! macOS: compiles the vendored Syphon core (vendor/syphon) and native/syphon_shim.m with the `cc` crate (Command Line
//! Tools; no Xcode project, no Syphon.framework). Elsewhere the crate is empty.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default() == "macos" {
        syphon();
    }
}

fn syphon() {
    let dir = std::path::Path::new("vendor/syphon");
    let mut b = cc::Build::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let p = entry.unwrap().path();
        if matches!(p.extension().and_then(|e| e.to_str()), Some("m" | "c")) {
            b.file(&p);
        }
    }
    b.file("native/syphon_shim.m")
        .include(dir)
        .flag("-fobjc-arc")
        .flag("-include")
        .flag(dir.join("Syphon_Prefix.pch").to_str().unwrap())
        .flag("-mmacosx-version-min=11.0")
        .flag("-Wno-deprecated-declarations") // kIOSurfaceIsGlobal, as in upstream
        .warnings(false)
        .compile("syphon");
    println!("cargo:rerun-if-changed=vendor/syphon");
    println!("cargo:rerun-if-changed=native/syphon_shim.m");
    for fw in ["Foundation", "AppKit", "IOSurface", "CoreFoundation", "CoreVideo"] {
        println!("cargo:rustc-link-lib=framework={fw}");
    }
}
