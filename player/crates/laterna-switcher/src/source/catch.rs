//! Runs a closure and turns a panic in it into an error.

/// Runs `f`; a panic in it is an error with the panic's message (the panic hook has printed where).
pub fn catch<T>(f: impl FnOnce() -> T) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).map_err(|p| {
        let text = p.downcast_ref::<String>().map(String::as_str).or(p.downcast_ref::<&str>().copied());
        format!("crashed: {}", text.unwrap_or("unknown panic"))
    })
}
