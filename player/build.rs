//! Native code behind features, compiled with the `cc` crate (Command Line Tools / gcc; no Xcode project):
//!   syphon   (macOS): the vendored Syphon core (vendor/syphon) + native/syphon_shim.m
//!   decklink (macOS, Linux): DeckLinkAPIDispatch.cpp from the vendored SDK headers (vendor/decklink) +
//!            native/decklink_shim.cpp; the driver itself is loaded at run time

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os == "macos" && std::env::var_os("CARGO_FEATURE_SYPHON").is_some() {
        syphon();
    }
    if matches!(target_os.as_str(), "macos" | "linux") && std::env::var_os("CARGO_FEATURE_DECKLINK").is_some() {
        decklink(&target_os);
    }
}

fn decklink(target_os: &str) {
    let inc = if target_os == "macos" { "vendor/decklink/mac" } else { "vendor/decklink/linux" };
    let mut b = cc::Build::new();
    // macOS: clang compiles .cpp as C++ and cc links libc++; avoids depending on the clang++ shim (unless CXX is set)
    if target_os == "macos" && std::env::var_os("CXX").is_none() {
        b.compiler("clang");
    }
    b.cpp(true)
        .std("c++17")
        .include(inc)
        .file(format!("{inc}/DeckLinkAPIDispatch.cpp"))
        .file("native/decklink_shim.cpp")
        .warnings(false)
        .compile("decklink");
    println!("cargo:rerun-if-changed=vendor/decklink");
    println!("cargo:rerun-if-changed=native/decklink_shim.cpp");
    if target_os == "macos" {
        println!("cargo:rustc-link-lib=framework=CoreFoundation");
    } else {
        println!("cargo:rustc-link-lib=dylib=dl");
        println!("cargo:rustc-link-lib=dylib=pthread");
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
