//! The questions: a `Screen` of items, asked through the callback as a `WizardQuestion`, answered with a pick or an arrow.

use std::path::Path;

use laterna_core::api::wizard::{CardPicture, Side, WizardAnswer, WizardItem, WizardQuestion, WizardScreen};

pub(super) fn item(label: impl Into<String>, hint: impl Into<String>) -> WizardItem {
    WizardItem { label: label.into(), hint: hint.into(), disabled: None }
}

/// One question: explanation, optional pictogram, a list to choose from.
pub(super) struct Screen {
    pub(super) step: String,
    pub(super) text: Vec<String>,
    pub(super) pic: Option<CardPicture>,
    pub(super) prompt: String,
    pub(super) items: Vec<WizardItem>,
    pub(super) initial: usize,
    /// ←/→ move between connectors
    pub(super) arrows: bool,
}

impl Screen {
    fn question(&self, notes: &[String]) -> WizardQuestion {
        WizardQuestion::Pick(WizardScreen {
            step: self.step.clone(),
            text: self.text.clone(),
            notes: notes.to_vec(),
            pic: self.pic.clone(),
            prompt: self.prompt.clone(),
            items: self.items.clone(),
            initial: self.initial,
            arrows: self.arrows,
        })
    }
}

pub(super) enum Choice {
    Pick(usize),
    Left,
    Right,
}

/// A question in, its answer out.
pub type Ask<'a> = dyn FnMut(WizardQuestion) -> Result<WizardAnswer, String> + 'a;

/// Where the questions go.
pub(super) struct Ui<'a> {
    pub(super) request: &'a mut Ask<'a>,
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
            let choice = match (self.request)(s.question(&self.notes))? {
                WizardAnswer::Pick { pick } if s.items.get(pick).is_some_and(|item| item.disabled.is_none()) => Choice::Pick(pick),
                WizardAnswer::Go { go: Side::Left } if s.arrows => Choice::Left,
                WizardAnswer::Go { go: Side::Right } if s.arrows => Choice::Right,
                _ => continue,
            };
            self.notes.clear();
            return Ok(choice);
        }
    }
}
