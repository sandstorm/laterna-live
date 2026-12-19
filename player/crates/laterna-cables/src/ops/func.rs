//! Small ops written against one generic op type (`func`): the ports are listed in creation order
//! and one closure handles every event (value change, trigger, link change, load). Used for the many
//! ops whose JavaScript is a few lines.

use crate::engine::{Builder, Engine, Op, PortId, Value};
use std::rc::Rc;

/// A port, in the op's creation order.
pub enum P {
    /// inFloat / inInt / inFloatSlider
    F(&'static str, f64),
    /// inBool
    B(&'static str, bool),
    /// inString / inSwitch / inDropDown
    S(&'static str, &'static str),
    /// inArray
    A(&'static str),
    /// inObject
    O(&'static str),
    /// inTrigger / inTriggerButton
    T(&'static str),
    /// outNumber (start value)
    ON(&'static str, f64),
    /// outTrigger
    OT(&'static str),
    /// outArray
    OA(&'static str),
    /// outObject
    OO(&'static str),
    /// outString
    OS(&'static str),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ev {
    /// the constructor calls the update function
    Init,
    Change(usize),
    Trigger(usize),
    Link(usize),
    Loaded,
}

impl Ev {
    /// a value change of one of `ports`
    pub fn changed(self, ports: &[usize]) -> bool {
        matches!(self, Ev::Change(i) if ports.contains(&i))
    }
}

/// Access to the op's ports by index.
pub struct Cx<'a> {
    pub e: &'a mut Engine,
    pub(crate) p: &'a [PortId],
}

impl Cx<'_> {
    pub fn n(&self, i: usize) -> f64 {
        self.e.num(self.p[i])
    }
    pub fn b(&self, i: usize) -> bool {
        self.e.get(self.p[i]).truthy()
    }
    pub fn s(&self, i: usize) -> String {
        self.e.get(self.p[i]).as_str()
    }
    /// Engine::limit
    pub fn limit(&mut self, what: &'static str, n: f64, max: f64) -> f64 {
        self.e.limit(what, n, max)
    }
    pub fn v(&self, i: usize) -> Value {
        self.e.get(self.p[i]).clone()
    }
    pub fn arr(&self, i: usize) -> Option<Rc<Vec<f64>>> {
        match self.e.get(self.p[i]) {
            Value::Arr(a) => Some(a.clone()),
            _ => None,
        }
    }
    pub fn set(&mut self, i: usize, v: f64) {
        self.e.set_num(self.p[i], v);
    }
    pub fn set_bool(&mut self, i: usize, v: bool) {
        self.e.set_num(self.p[i], if v { 1.0 } else { 0.0 });
    }
    pub fn setv(&mut self, i: usize, v: Value) {
        self.e.set(self.p[i], v);
    }
    pub fn set_arr(&mut self, i: usize, v: Vec<f64>) {
        self.e.set(self.p[i], Value::Arr(Rc::new(v)));
    }
    pub fn trig(&mut self, i: usize) {
        self.e.trigger(self.p[i]);
    }
    pub fn linked(&self, i: usize) -> bool {
        self.e.is_linked(self.p[i])
    }
    pub fn port(&self, i: usize) -> PortId {
        self.p[i]
    }
}

type Handler = Box<dyn FnMut(&mut Cx, Ev)>;

struct Func {
    p: Vec<PortId>,
    f: Handler,
}

impl Func {
    fn run(&mut self, e: &mut Engine, ev: Ev) {
        let mut cx = Cx { e, p: &self.p };
        (self.f)(&mut cx, ev);
    }
    fn index(&self, port: PortId) -> Option<usize> {
        self.p.iter().position(|q| *q == port)
    }
}

impl Op for Func {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if let Some(i) = self.index(p) {
            self.run(e, Ev::Change(i));
        }
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if let Some(i) = self.index(p) {
            self.run(e, Ev::Trigger(i));
        }
    }
    fn link_changed(&mut self, e: &mut Engine, p: PortId) {
        if let Some(i) = self.index(p) {
            self.run(e, Ev::Link(i));
        }
    }
    fn patch_loaded(&mut self, e: &mut Engine) {
        self.run(e, Ev::Loaded);
    }
}

fn make(b: &mut Builder, ports: &[P]) -> Vec<PortId> {
    ports
        .iter()
        .map(|p| match *p {
            P::F(n, d) => b.in_float(n, d),
            P::B(n, d) => b.in_bool(n, d),
            P::S(n, d) => b.in_string(n, d),
            P::A(n) => b.in_array(n),
            P::O(n) => b.in_object(n),
            P::T(n) => b.in_trigger(n),
            P::ON(n, d) => {
                let o = b.out_number(n);
                b.e.set_num(o, d);
                o
            }
            P::OT(n) => b.out_trigger(n),
            P::OA(n) => b.out_array(n),
            P::OO(n) => b.out_object(n),
            P::OS(n) => b.out_string(n),
        })
        .collect()
}

/// An op from a port list and its event handler; `init` runs the handler with Ev::Init in the constructor.
pub fn func(b: &mut Builder, ports: &[P], init: bool, f: impl FnMut(&mut Cx, Ev) + 'static) -> Box<dyn Op> {
    let p = make(b, ports);
    let mut op = Func { p, f: Box::new(f) };
    if init {
        op.run(b.e, Ev::Init);
    }
    Box::new(op)
}
