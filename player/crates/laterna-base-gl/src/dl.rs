//! The GL and EGL libraries, opened with dlopen at run time, and their functions looked up by name.

use std::ffi::{c_char, c_int, c_void, CString};

extern "C" {
    fn dlopen(file: *const c_char, flag: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, sym: *const c_char) -> *mut c_void;
}

const RTLD_NOW: c_int = 2;

/// eglGetProcAddress: finds extension functions (and, with some drivers, core ones) by name.
pub(crate) type EglGetProc = unsafe extern "C" fn(*const c_char) -> *mut c_void;

pub(crate) fn cstr(s: &str) -> CString {
    CString::new(s).unwrap()
}

/// A symbol of an opened library, null when it has none.
pub(crate) fn symbol(lib: *mut c_void, name: &str) -> *mut c_void {
    unsafe { dlsym(lib, cstr(name).as_ptr()) }
}

/// A function of `lib`, else what eglGetProcAddress finds (extensions); null when neither has it.
pub(crate) fn function(lib: *mut c_void, get_proc: EglGetProc, name: &str) -> *mut c_void {
    let found = symbol(lib, name);
    if found.is_null() {
        unsafe { get_proc(cstr(name).as_ptr()) }
    } else {
        found
    }
}

/// Opens the first library found. Search order: `$env`, then next to the executable (bundled ANGLE on macOS: same
/// folder, the parent for `cargo test` binaries in target/*/deps, ../Frameworks in an app bundle), then the system
/// library path.
pub(crate) fn open_lib(env: &str, candidates: &[&str]) -> Result<*mut c_void, String> {
    let mut names: Vec<String> = std::env::var(env).ok().filter(|s| !s.is_empty()).into_iter().collect();
    if let Some(dir) = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|d| d.to_path_buf())) {
        for sub in [".", "..", "../Frameworks"] {
            for candidate in candidates {
                let path = dir.join(sub).join(candidate);
                if path.exists() {
                    names.push(path.to_string_lossy().into_owned());
                }
            }
        }
    }
    names.extend(candidates.iter().map(|s| s.to_string()));
    for name in &names {
        let lib = unsafe { dlopen(cstr(name).as_ptr(), RTLD_NOW) };
        if !lib.is_null() {
            return Ok(lib);
        }
    }
    Err(format!("could not load any of {:?} (set {})", names, env))
}
