//! Op names: "Ops.Gl.Texture_v3" is version 3 of "Ops.Gl.Texture".

/// "_v3" suffix of the last name part, 0 when there is none
pub fn version_of(name: &str) -> u32 {
    let last = name.rsplit('.').next().unwrap_or("");
    match last.split_once("_v") {
        Some((_, v)) => v.parse().unwrap_or(0),
        None => 0,
    }
}

pub fn name_without_version(name: &str) -> &str {
    match version_of(name) {
        0 => name,
        v => &name[..name.len() - format!("_v{}", v).len()],
    }
}

/// `Ops.Gl=Ops.Gl||{};` for every namespace above the op, so its assignment finds its object.
pub(super) fn namespaces(name: &str) -> String {
    let parts: Vec<&str> = name.split('.').collect();
    let mut out = String::new();
    for i in 2..parts.len() {
        let namespace = parts[..i].join(".");
        out += &format!("{}={}||{{}};\n", namespace, namespace);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert_eq!(version_of("Ops.Gl.Texture_v3"), 3);
        assert_eq!(version_of("Ops.Math.Sum"), 0);
        assert_eq!(name_without_version("Ops.Gl.Texture_v3"), "Ops.Gl.Texture");
    }
}
