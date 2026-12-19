//! Native code behind features, compiled with the `cc` crate (Command Line Tools / gcc; no Xcode project):
//!   decklink (macOS, Linux): DeckLinkAPIDispatch.cpp from the vendored SDK headers (vendor/decklink) +
//!            native/decklink_shim.cpp; the driver itself is loaded at run time

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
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
