//! The JSON report.json and the bench file are written by hand (strings and lists of strings only).

pub fn json_list(v: &[String]) -> String {
    v.iter().map(|s| json_string(s)).collect::<Vec<_>>().join(",")
}

pub fn json_string(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}
