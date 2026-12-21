//! Writes the Web UI's TypeScript types (web-ui/src/generated/) from the Rust types of its JSON: `mise r ui:types`.

fn main() {
    let dir = laterna_control_web::typescript::folder();
    if let Err(e) = laterna_control_web::typescript::write(&dir) {
        eprintln!("{e}");
        std::process::exit(1);
    }
    println!("{}", dir.display());
}
