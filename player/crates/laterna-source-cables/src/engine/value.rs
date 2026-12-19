//! Port values (`Value`) and the ids of ops and ports.

use std::any::Any;
use std::rc::Rc;
use serde_json::Value as Json;

pub type OpId = usize;

pub type PortId = usize;

#[derive(Clone)]
pub enum Value {
    None,
    Num(f64),
    Bool(bool),
    Str(Rc<str>),
    Arr(Rc<Vec<f64>>),
    Obj(Rc<dyn Any>),
}

impl Value {
    /// Number as JavaScript would coerce it in arithmetic.
    pub fn num(&self) -> f64 {
        match self {
            Value::Num(n) => *n,
            Value::Bool(b) => *b as i32 as f64,
            // Number(" ") === 0
            Value::Str(s) => {
                let t = s.trim();
                if t.is_empty() { 0.0 } else { t.parse().unwrap_or(f64::NAN) }
            }
            Value::None => 0.0,
            _ => f64::NAN,
        }
    }
    /// JavaScript truthiness.
    pub fn truthy(&self) -> bool {
        match self {
            Value::Num(n) => *n != 0.0 && !n.is_nan(),
            Value::Bool(b) => *b,
            Value::Str(s) => !s.is_empty(),
            Value::None => false,
            _ => true,
        }
    }
    pub fn as_str(&self) -> String {
        match self {
            Value::Str(s) => s.to_string(),
            Value::Num(n) => format!("{}", n),
            Value::Bool(b) => format!("{}", b),
            _ => String::new(),
        }
    }
    /// JavaScript `!==` for the value kinds cables ports carry.
    pub fn differs(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Num(a), Value::Num(b)) => a != b || a.is_nan(),
            (Value::Bool(a), Value::Bool(b)) => a != b,
            (Value::Str(a), Value::Str(b)) => a != b,
            (Value::None, Value::None) => false,
            (Value::Obj(a), Value::Obj(b)) => !Rc::ptr_eq(a, b),
            _ => true,
        }
    }
    pub fn from_json(j: &Json) -> Value {
        match j {
            Json::Number(n) => Value::Num(n.as_f64().unwrap_or(f64::NAN)),
            Json::Bool(b) => Value::Bool(*b),
            Json::String(s) => Value::Str(s.as_str().into()),
            Json::Array(a) => Value::Arr(Rc::new(a.iter().map(|x| x.as_f64().unwrap_or(f64::NAN)).collect())),
            _ => Value::None,
        }
    }
}
