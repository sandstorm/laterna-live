//! MEs that switch together: a timeline with tracks for several MEs is cued on all of them, and a take that brings it on
//! air or off takes them all. A timeline of one ME is there like any scene.

use std::sync::Arc;

use laterna_show_mixing::MeCommand;
use laterna_show_types::ids::{MeId, MeName, SceneId};
use laterna_core::api::me_view::MeView;
use laterna_show_timeline::Timeline;

use crate::me::Cmd;
use super::desk::Desk;

/// An ME as the link looks at it: its place, its name, what it does.
type Seen = (MeId, MeName, Arc<MeView>);

/// Whether `timeline` has clips for the ME `name` (its background or a DSK).
fn plays_on(timeline: &Timeline, name: &MeName) -> bool {
    timeline.tracks.iter().any(|track| track.target.me == *name && !track.clips.is_empty())
}

/// The other MEs that do `command` too when ME `me` does. `timeline`: the timeline a scene is (None: it is none).
fn linked(me: MeId, command: &MeCommand, mes: &[Seen], timeline: impl Fn(&SceneId) -> Option<Arc<Timeline>>) -> Vec<MeId> {
    let Some((_, name, view)) = mes.iter().find(|(i, ..)| *i == me) else { return vec![] };
    // the timeline `scene`, if this ME is one of those it plays on
    let shared = |scene: &SceneId| timeline(scene).filter(|timeline| plays_on(timeline, name));
    let others = |is: &dyn Fn(&MeName, &MeView) -> bool| mes.iter().filter(|(i, name, view)| *i != me && is(name, view)).map(|(i, ..)| *i).collect();
    match command {
        MeCommand::Cue { scene } | MeCommand::Program { scene } => match shared(scene) {
            Some(timeline) => others(&|name, _| plays_on(&timeline, name)),
            None => vec![],
        },
        MeCommand::Cut | MeCommand::Auto => {
            let on_program = program(view).filter(|scene| shared(scene).is_some());
            let on_preview = preview(view).filter(|scene| shared(scene).is_some());
            // (another ME that shows it by hand, without a track of it, stays as it is)
            let same = |mine: Option<&SceneId>, theirs: Option<&SceneId>, name: &MeName| mine.is_some_and(|scene| theirs == Some(scene) && timeline(scene).is_some_and(|timeline| plays_on(&timeline, name)));
            others(&|name, view| same(on_program, program(view), name) || same(on_preview, preview(view), name))
        }
        _ => vec![],
    }
}

fn program(view: &MeView) -> Option<&SceneId> {
    view.program.as_ref().map(|program| &program.scene)
}

fn preview(view: &MeView) -> Option<&SceneId> {
    view.preview.as_ref().map(|preview| &preview.scene)
}

impl Desk {
    /// Tells the MEs linked with ME `me` to do `command` too, an AUTO at the rate of `me`.
    pub(super) fn linked_command(&mut self, me: MeId, command: &MeCommand) {
        let mes: Vec<Seen> = self.mes.iter().enumerate().filter_map(|(i, slot)| slot.me.as_ref().map(|me| (MeId(i), me.name.clone(), me.view()))).collect();
        let rate = mes.iter().find(|(i, ..)| *i == me).map(|(_, _, view)| view.transition_rate).unwrap_or_default();
        let timeline = |scene: &SceneId| self.playing_timelines.get().get(scene).map(|live| live.timeline.clone());
        for id in linked(me, command, &mes, timeline) {
            self.mes[id.index()].automix.operator(command);
            let Some(other) = self.me(id) else { continue };
            other.send(match command {
                MeCommand::Auto => Cmd::Auto(rate),
                command => Cmd::Me(command.clone()),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use laterna_show_mixing::{OnPreview, OnProgram};
    use laterna_show_timeline::TimelineEdit;
    use serde_json::json;
    use std::time::Duration;

    /// A timeline with a clip for each of these MEs.
    fn timeline_of(mes: &[&str]) -> Arc<Timeline> {
        let edit = |(i, me): (usize, &&str)| serde_json::from_value::<TimelineEdit>(json!({"do": "putClip", "target": {"me": me}, "clip": {"id": i, "start": 0, "length": 8, "scene": "g/a"}})).unwrap();
        Arc::new(Timeline::default().edited(mes.iter().enumerate().map(edit).collect()).unwrap())
    }

    /// The MEs A, B and C with these scenes on program and preview.
    fn seen(rows: [(&str, &str); 3]) -> Vec<Seen> {
        let view = |(program, preview): (&str, &str)| {
            let program = Some(OnProgram { scene: program.into(), render_time: Duration::ZERO });
            let preview = Some(OnPreview { scene: preview.into(), render_time: Duration::ZERO, held: false });
            Arc::new(MeView { program, preview, ..Default::default() })
        };
        rows.into_iter().zip(["A", "B", "C"]).enumerate().map(|(i, (row, name))| (MeId(i), name.into(), view(row))).collect()
    }

    /// "two" plays on A and B, "one" on A alone.
    fn others(me: usize, command: MeCommand, rows: [(&str, &str); 3]) -> Vec<usize> {
        linked(MeId(me), &command, &seen(rows), |scene| match scene.as_str() {
            "two" => Some(timeline_of(&["A", "B"])),
            "one" => Some(timeline_of(&["A"])),
            _ => None,
        }).into_iter().map(MeId::index).collect()
    }

    #[test]
    fn cued_on_all_its_mes() {
        let rows = [("x", "y"); 3];
        let cue = |scene: &str| MeCommand::Cue { scene: scene.into() };
        assert_eq!(others(0, cue("two"), rows), [1]);
        assert_eq!(others(1, MeCommand::Program { scene: "two".into() }, rows), [0]);
        assert_eq!([others(0, cue("one"), rows), others(0, cue("x"), rows), others(2, cue("two"), rows)], [[0; 0]; 3], "of one ME, no timeline, an ME without a track");
    }

    #[test]
    fn taken_on_all_its_mes() {
        assert_eq!(others(0, MeCommand::Cut, [("x", "two"), ("y", "two"), ("z", "x")]), [1], "on air");
        assert_eq!(others(1, MeCommand::Auto, [("two", "x"), ("two", "y"), ("z", "x")]), [0], "and off, each to its own preview");
        assert_eq!(others(0, MeCommand::Cut, [("two", "x"), ("y", "two"), ("two", "x")]), [0; 0], "one that has it elsewhere, or by hand, stays");
        assert_eq!(others(0, MeCommand::Cut, [("one", "x"), ("one", "y"), ("z", "x")]), [0; 0], "a timeline of one ME");
        assert_eq!(others(0, MeCommand::FadeToBlack { on: true }, [("two", "x"), ("two", "y"), ("z", "x")]), [0; 0], "FTB is each ME's own");
    }
}
