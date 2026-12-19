//! StringCompose_v3

use crate::engine::{Builder, Engine, Op, PortId, Value};
use super::js_string::{js_string, set_str};

struct StringComposeV3 {
    format: PortId,
    args: Vec<PortId>,
    out: PortId,
}

pub fn string_compose_v3(b: &mut Builder) -> Box<dyn Op> {
    let format = b.in_string("Format", "hello $a, $b $c und $d");
    let mut args = vec![b.in_string("String A", "world")];
    for (n, d) in [("B", 1.0), ("C", 2.0), ("D", 3.0)] {
        let p = b.in_string(&format!("String {}", n), "");
        b.e.ports[p].value = Value::Num(d); // op.inString('String B', 1)
        args.push(p);
    }
    args.push(b.in_string("String E", ""));
    args.push(b.in_string("String F", ""));
    let out = b.out_string("Result");
    let op = StringComposeV3 { format, args, out };
    op.update(b.e);
    Box::new(op)
}

impl StringComposeV3 {
    fn update(&self, e: &mut Engine) {
        let mut s = match e.get(self.format) {
            Value::Str(s) => s.to_string(),
            _ => String::new(),
        };
        for (i, &p) in self.args.iter().enumerate() {
            let key = format!("${}", (b'a' + i as u8) as char);
            // String.replace with a replacement string: "$$" inserts "$"
            let rep = js_string(e.get(p)).replace("$$", "$");
            s = s.replace(&key, &rep);
        }
        set_str(e, self.out, s);
    }
}

impl Op for StringComposeV3 {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        self.update(e);
    }
}
