use std::rc::Rc;
use crate::engine::{Builder, Engine, Op, PortId, Value, var_key};

struct CallBackV2 {
    exe: PortId,
    name: PortId,
    params: [PortId; 3],
    values: [Value; 3],
}

pub fn callback_v2(b: &mut Builder) -> Box<dyn Op> {
    Box::new(CallBackV2 {
        exe: b.in_trigger("exe"),
        name: b.in_string("Callback Name", "myFunction"),
        params: [b.in_string("Parameter 1", ""), b.in_string("Parameter 2", ""), b.in_string("Parameter 3", "")],
        values: [Value::Num(0.0), Value::Num(0.0), Value::Num(0.0)],
    })
}

impl Op for CallBackV2 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if let Some(i) = self.params.iter().position(|&q| q == p) {
            self.values[i] = e.get(p).clone();
        }
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.exe {
            // patch.config[name](values); without such a function cables only logs. Functions the
            // embedding page puts into patch.config do not exist in the player.
            let name = var_key(e.get(self.name));
            let args = Value::Obj(Rc::new(self.values.to_vec()));
            e.call_function(&name, &args);
        }
    }
}
