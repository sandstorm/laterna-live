//! The DeckLink setup as surfaces see it: one question at a time (`WizardStep`), then the cabling it found and what
//! the new outputs show (`WizardResult`). It lives in the snapshot (`OutputsView::setup`), so a reload or a second
//! device shows the same step; each answer is a `WizardRequest::Answer`. As JSON (serde): a question is a screen or
//! `{"result": {..}}`, an answer `{"pick": n}`, `{"go": "left"}` or `{"me": .., "feed": ..}`.

use serde::{Deserialize, Serialize};

use crate::show::routing::decklink_spec::DeckLinkSpec;
use laterna_show_types::ids::MeName;

/// The setup: there (built with DeckLink), running or not, the question it asks now, how its last run ended.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct WizardView {
    pub running: bool,
    /// the show's DeckLink outputs are closed for it
    pub off_air: bool,
    /// the question asked now (None: between two questions, or not running)
    pub step: Option<WizardStep>,
    pub ended: Option<WizardEnd>,
}

/// A question and its number (an answer names the number: a double tap must not answer the next one).
#[derive(Clone, PartialEq, Debug)]
pub struct WizardStep {
    pub n: u64,
    pub question: WizardQuestion,
}

/// How a run ended: applied or not, and why.
#[derive(Clone, PartialEq, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct WizardEnd {
    pub ok: bool,
    pub text: String,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(untagged)]
pub enum WizardQuestion {
    /// the last one: the cabling found; the answer says which ME and feed the new outputs show
    Result { result: WizardResult },
    /// choose one of a list
    Pick(WizardScreen),
}

/// One question: what it is about, the card's connectors, the choices.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct WizardScreen {
    /// where in the setup it is ("Connector 2 of 4")
    pub step: String,
    pub text: Vec<String>,
    /// what went wrong before (shown as warnings)
    pub notes: Vec<String>,
    pub pic: Option<CardPicture>,
    pub prompt: String,
    pub items: Vec<WizardItem>,
    /// the likely one
    pub initial: usize,
    /// ←/→ move between connectors
    pub arrows: bool,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct WizardItem {
    pub label: String,
    pub hint: String,
    /// why it can't be chosen
    pub disabled: Option<String>,
}

/// A card's connectors as a picture: a label each, what each shows below it, the one asked about.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CardPicture {
    pub labels: Vec<String>,
    pub below: Vec<String>,
    /// the card has a reference clock input
    pub clock: bool,
    pub current: Option<usize>,
}

/// The cabling and the outputs it makes.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct WizardResult {
    /// the video mode, e.g. "1080p50"
    pub mode: String,
    /// "synced", "separate" or "fill"
    pub goal: String,
    /// the connectors were checked with the test picture (else: the expected ones)
    pub checked: bool,
    pub found: CardPicture,
    pub cables: CardPicture,
    /// the cabling in words, a line per cable
    pub lines: Vec<String>,
    pub outputs: Vec<WizardOutput>,
    /// the card's configuration was switched (its devices are others now)
    pub switched: bool,
    /// the show's outputs it replaces (described)
    #[serde(default)]
    pub replaces: Vec<String>,
    /// a made-up card: nothing of the show changes
    #[serde(default)]
    pub simulated: bool,
}

/// A new output: its DeckLink spec, and the names a spec may call its device by.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct WizardOutput {
    #[cfg_attr(feature = "ts", ts(as = "String"))]
    pub decklink: DeckLinkSpec,
    pub names: Vec<String>,
}

/// An answer: a choice of the list, the next connector to the left or right, or (to the result) the ME and feed.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(untagged)]
pub enum WizardAnswer {
    Pick { pick: usize },
    Go { go: Side },
    OnAir { me: MeName, feed: String },
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Left,
    Right,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn questions_and_answers_as_json() {
        let pic = json!({"labels": ["1", "2"], "below": ["", ""], "clock": false, "current": 0});
        let screen = json!({"step": "1 of 2", "text": ["a"], "notes": [], "pic": pic, "prompt": "which?",
            "items": [{"label": "x", "hint": "", "disabled": null}], "initial": 0, "arrows": true});
        let q: WizardQuestion = serde_json::from_value(screen.clone()).unwrap();
        assert!(matches!(q, WizardQuestion::Pick(ref s) if s.arrows));
        assert_eq!(serde_json::to_value(&q).unwrap(), screen);
        let result = json!({"result": {"mode": "1080p50", "goal": "fill", "checked": true, "found": pic, "cables": pic,
            "lines": [], "outputs": [{"decklink": "0:1080p50:fill", "names": ["0"]}], "switched": false}});
        let q: WizardQuestion = serde_json::from_value(result).unwrap();
        assert!(matches!(q, WizardQuestion::Result { ref result } if result.outputs.len() == 1 && result.replaces.is_empty()));
        let answer = |v| serde_json::from_value::<WizardAnswer>(v).unwrap();
        assert_eq!(answer(json!({"pick": 2})), WizardAnswer::Pick { pick: 2 });
        assert_eq!(answer(json!({"go": "left"})), WizardAnswer::Go { go: Side::Left });
        assert_eq!(answer(json!({"me": "A", "feed": "dsks"})), WizardAnswer::OnAir { me: "A".into(), feed: "dsks".into() });
        assert!(serde_json::from_value::<WizardAnswer>(json!({"go": "up"})).is_err());
    }
}
