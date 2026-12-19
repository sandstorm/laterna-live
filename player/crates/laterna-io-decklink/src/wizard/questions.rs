//! The questions: a Screen of items, asked through the callback as JSON, answered with a pick or an arrow.

use std::path::Path;

use serde_json::{json, Value};

use super::pictogram::Pic;

pub(super) struct Item {
    pub(super) label: String,
    pub(super) hint: String,
    /// why it can't be chosen
    pub(super) disabled: Option<String>,
}

pub(super) fn item(label: impl Into<String>, hint: impl Into<String>) -> Item {
    Item { label: label.into(), hint: hint.into(), disabled: None }
}

/// One question: explanation, optional pictogram, a list to choose from.
pub(super) struct Screen {
    pub(super) step: String,
    pub(super) text: Vec<String>,
    pub(super) pic: Option<Pic>,
    pub(super) prompt: String,
    pub(super) items: Vec<Item>,
    pub(super) initial: usize,
    /// ←/→ move between connectors
    pub(super) arrows: bool,
}

impl Screen {
    pub(super) fn to_json(&self, notes: &[String]) -> Value {
        json!({
            "step": self.step, "text": self.text, "pic": self.pic.as_ref().map(Pic::to_json), "prompt": self.prompt,
            "items": self.items.iter().map(|i| json!({"label": i.label, "hint": i.hint, "disabled": i.disabled})).collect::<Vec<_>>(),
            "initial": self.initial, "arrows": self.arrows, "notes": notes,
        })
    }
}

pub(super) enum Choice {
    Pick(usize),
    Left,
    Right,
}

/// A question as JSON in, its answer out.
pub(super) type Request<'a> = dyn FnMut(Value) -> Result<Value, String> + 'a;

/// Where the questions go: a question as JSON, its answer {"pick": n} | {"go": "left" | "right"}.
pub(super) struct Ui<'a> {
    pub(super) request: &'a mut Request<'a>,
    pub(super) notes: Vec<String>,
    /// where the connectors identified are remembered (`recall`)
    pub(super) memory: Option<&'a Path>,
}

impl Ui<'_> {
    /// A message shown with the next question.
    pub(super) fn note(&mut self, s: impl Into<String>) {
        self.notes.push(s.into());
    }

    pub(super) fn pick(&mut self, s: &Screen) -> Result<usize, String> {
        loop {
            if let Choice::Pick(i) = self.select(s)? {
                return Ok(i);
            }
        }
    }

    pub(super) fn select(&mut self, s: &Screen) -> Result<Choice, String> {
        loop {
            let a = (self.request)(s.to_json(&self.notes))?;
            let choice = match (a["pick"].as_u64(), a["go"].as_str()) {
                (Some(i), _) if s.items.get(i as usize).is_some_and(|it| it.disabled.is_none()) => Choice::Pick(i as usize),
                (_, Some("left")) if s.arrows => Choice::Left,
                (_, Some("right")) if s.arrows => Choice::Right,
                _ => continue,
            };
            self.notes.clear();
            return Ok(choice);
        }
    }
}
