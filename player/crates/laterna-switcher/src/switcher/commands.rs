//! Commands for an ME, a scene's values and the show; the show's own parts' internal ones.

use std::time::Instant;

use std::sync::Arc;

use laterna_show_timeline::TimelineCommand;
use laterna_core::api::command::{InternalCommand, MeCommand, MusicCommand, ShowCommand, SceneCommand};
use laterna_show_types::ids::{MeId, MeName, SceneId};
use laterna_core::show::palette::{KeepsColors, Palette};
use laterna_core::show::settings::{EditorReload, ShowMode};
use laterna_core::show::state::SongFolders;

use crate::me::{Cmd, MeHandle};
use super::desk::{record, Desk};
use super::music::Did;
use super::song_finder::SongSearch;

impl Desk {
    pub(super) fn me_command(&mut self, me: MeId, command: MeCommand) {
        let Some(handle) = self.me(me) else { return log::warn!("no ME {}", me.index()) };
        if let MeCommand::Brightness { brightness } = &command {
            self.show.state.set_brightness(&handle.name, *brightness);
        }
        if let MeCommand::KeepColors { on } = &command {
            return self.keep_colors(me, *on);
        }
        self.linked_command(me, &command);
        handle.send(Cmd::Me(command));
    }

    /// ME `me` keeps the colours of the scene on program from now on (if that has none, of the next one that has:
    /// `wait_for_colors`), or shows each scene in its own again.
    fn keep_colors(&self, me: MeId, on: bool) {
        let Some(handle) = self.me(me) else { return };
        let palette = on.then(|| self.program_colors(handle).unwrap_or_else(Palette::waiting));
        let says = match &palette {
            Some(palette) if palette.is_waiting() => "keeps the colours of the next scene that has some (colA)",
            Some(_) => "keeps the colours of its program",
            None => "each scene in its own colours",
        };
        log::info!("{}: {}", handle.name, says);
        self.show.state.set_palette(&handle.name, palette);
    }

    /// The colours of the background on program (None: it has none, or black).
    fn program_colors(&self, me: &MeHandle) -> Option<Palette> {
        let view = me.view();
        let scene = &view.program.as_ref()?.scene;
        let background = !self.show.state.per_frame().is_key(scene);
        background.then(|| self.show.controls.palette_of(scene)).flatten()
    }

    /// The MEs that wait for colours to keep: from the scene on program, once that has some.
    pub(super) fn wait_for_colors(&self) {
        let per_frame = self.show.state.per_frame();
        for me in self.running_mes().filter(|me| per_frame.keeps_colors(&me.name) == KeepsColors::Waiting) {
            if let Some(palette) = self.program_colors(me) {
                log::info!("{}: keeps the colours of its program", me.name);
                self.show.state.set_palette(&me.name, Some(palette));
            }
        }
    }

    /// The colours the active ME keeps, and its name, when it shows `scene` in them (not a key).
    pub(super) fn kept_colors(&self, scene: &SceneId) -> Option<(MeName, Arc<Palette>)> {
        let per_frame = self.show.state.per_frame();
        let me = self.me(self.operator.active_me)?;
        let palette = per_frame.palette(&me.name).filter(|_| !per_frame.is_key(scene))?;
        Some((me.name.clone(), palette.clone()))
    }

    /// A scene's control values: kept in the state, sent to its running sources. Its colours, while the active ME keeps
    /// its own: those are changed instead.
    pub(super) fn values(&mut self, scene: SceneId, command: SceneCommand) {
        let (controls, scene) = (&self.show.controls, &scene);
        if let Some((me, kept)) = self.kept_colors(scene) {
            if let Some(palette) = controls.palette_after(&kept, scene, &command) {
                return self.show.state.set_palette(&me, Some(palette));
            }
        }
        match command {
            SceneCommand::SetValue { name, value } => controls.set_param(scene, &name, value),
            SceneCommand::Hue { name, pos } => controls.set_hue(scene, &name, pos),
            SceneCommand::SetAnimation { name, animation } => controls.set_animation(scene, &name, animation),
            SceneCommand::CycleAnimation { name } => controls.cycle_animation(scene, &name),
            SceneCommand::SetHarmony { harmony } => controls.set_harmony(scene, harmony),
            SceneCommand::StorePreset { slot } => controls.store_preset(scene, slot),
            SceneCommand::RecallPreset { slot } => controls.recall_preset(scene, slot),
            SceneCommand::Reset => controls.reset(scene),
            SceneCommand::Randomize => controls.randomize(scene),
            SceneCommand::Pin { name, pinned } => controls.pin(scene, &name, pinned),
        }
    }

    pub(super) fn timeline_command(&mut self, id: SceneId, command: TimelineCommand) {
        // (only the monitor hears it: the timeline does not move, nor is it locked for it)
        if let TimelineCommand::Scrub { at, moment } = command {
            if at.is_finite() && moment.is_finite() {
                self.show.sound.scrub(id, at.max(0.0), moment, Instant::now());
            }
            return;
        }
        // (what a command before this one brought on air counts)
        self.lock_timelines();
        // (it logs why it did not)
        if self.timelines.command(&id, command, self.clock.clock().seconds()).is_ok() {
            self.publish_timelines();
        }
        if self.timelines.take_new_songs() {
            self.find_songs();
        }
    }

    pub(super) fn music_command(&mut self, command: MusicCommand) {
        // (what a command before this one brought on air counts)
        self.lock_timelines();
        let now = self.clock.clock().seconds();
        match self.music.command(command, now, self.timelines.songs_on_air()) {
            Ok(Did::Start) => {
                self.timelines.fade_out_songs(now);
                self.publish_timelines();
            }
            Ok(Did::Files) => self.find_songs(),
            Ok(Did::Nothing) => {}
            Err(e) => log::warn!("music: {}", e),
        }
    }

    /// One music at a time: a timeline that plays its songs ends that of the player.
    pub(super) fn play_music(&mut self) {
        let now = self.clock.clock().seconds();
        if self.timelines.play_songs() {
            self.music.fade_out(now);
        }
        self.music.settle(now);
    }

    fn new_timeline(&self, group: &str, name: &str) -> Result<(), String> {
        let groups = self.show.catalog.groups();
        let group = groups.iter().find(|other| other.name == group).ok_or_else(|| format!("no group {}", group))?;
        self.timelines.create(&group.folder, name)
    }

    /// The show's folders looked at again.
    fn rescan(&mut self) {
        match self.show.catalog.rescan() {
            Ok(count) => {
                log::info!("rescan: {} scenes", count);
                self.find_timelines();
            }
            Err(e) => log::warn!("rescan: {}", e),
        }
    }

    /// The show's timelines as the catalog has them now.
    pub(super) fn find_timelines(&mut self) {
        let scenes = self.show.catalog.scenes();
        let timelines = scenes.iter().filter(|scene| self.show.sources.is_timeline(scene));
        let left = self.show.state.shared();
        self.timelines.set_scenes(timelines.map(|scene| (scene.id.clone(), scene.file.clone())), left.timeline_positions());
        self.publish_timelines();
        self.find_songs();
    }

    /// The sources that show the timelines and the sound read them as they are now, from their next frame on.
    pub(super) fn publish_timelines(&self) {
        self.show.timelines.set(self.timelines.playing());
    }

    /// The sound files looked for again, on a thread: the timelines' and the music player's.
    fn find_songs(&self) {
        let folders = self.show.state.shared().song_folders().clone();
        let show = self.show.catalog.root().to_path_buf();
        self.song_finder.find(SongSearch { show, folders, timelines: self.timelines.song_search(), music: self.music.playlist() });
    }

    fn set_song_folders(&self, folders: SongFolders) {
        self.show.state.change(|state| state.clone().with_song_folders(folders));
        self.find_songs();
    }

    /// The timelines on air are locked, from the moment they get there. Those on program or preview, or open in an editor, may
    /// play soon: their songs stay in memory.
    pub(super) fn lock_timelines(&mut self) {
        let views: Vec<_> = self.running_mes().map(|me| me.view()).collect();
        self.timelines.set_on_air(|scene| views.iter().any(|view| view.shows(scene)));
        let on_me = views.iter().flat_map(|view| [view.program.as_ref().map(|on| &on.scene), view.preview.as_ref().map(|on| &on.scene)]).flatten();
        let edited = self.operator.edited_timeline(Instant::now());
        self.show.sound.edited(edited.clone());
        let near = on_me.cloned().chain(edited).filter(|scene| self.timelines.has(scene));
        self.show.timelines.set_near(near.collect());
    }

    pub(super) fn show_command(&mut self, command: ShowCommand) {
        let show = self.show.clone();
        match command {
            ShowCommand::Rescan => self.rescan(),
            ShowCommand::NewTimeline { group, name } => match self.new_timeline(&group, &name) {
                Ok(()) => self.rescan(),
                Err(e) => log::warn!("new timeline: {}", e),
            },
            ShowCommand::SetArrangement { arrangement } => show.state.set_arrangement(arrangement),
            ShowCommand::SetLook { scene, look } => {
                show.state.set_look(&scene, look);
                show.controls.look_changed(&scene);
            }
            ShowCommand::Beat(beat) => show.controls.beat(beat),
            ShowCommand::SetSoundOutputs { outputs } => show.state.change(|state| state.clone().with_sound(outputs)),
            ShowCommand::UnlinkSongFolder { name } => self.set_song_folders(show.state.shared().song_folders().without(&name)),
            ShowCommand::TestSound { output } => show.sound.test(output),
            ShowCommand::FindSoundDevices => show.sound.find_devices(),
            ShowCommand::Select { scene } => show.state.set_selected(scene),
            ShowCommand::ActiveMe { me } => self.set_active_me(me),
            ShowCommand::Bank { me, bank } => {
                if let Some(me) = self.me(me) {
                    show.state.set_bank(&me.name, bank);
                }
            }
            ShowCommand::SetEditorReload { reload } => self.set_editor_reload(reload),
            ShowCommand::EditTimeline { scene, view } => self.operator.edit_timeline(scene, view, Instant::now()),
            ShowCommand::CloseTimeline { scene } => self.operator.close_timeline(&scene),
            ShowCommand::SpeedEditorLights { page, lights, wheel, take } => self.operator.speed_editor.light(page, lights, wheel, take, Instant::now()),
            ShowCommand::SetMode { mode } => self.set_mode(mode),
            ShowCommand::AddGroup { id, group } => {
                let answer = self.add_group(&group);
                record(&self.answers, |a| a.with_group(id, answer));
            }
        }
    }

    /// What the show's own parts send: the windows' reports, a hardware controller, the editor.
    pub(super) fn internal_command(&mut self, command: InternalCommand) {
        match command {
            InternalCommand::WindowClosed(window) => self.window_closed(window),
            InternalCommand::Displays(displays) => self.operator.displays = displays,
            InternalCommand::Controller(controller) => self.operator.controller = controller,
            InternalCommand::SpeedEditor(input) => self.operator.speed_editor_input = input,
            InternalCommand::RenderJob(job) => self.operator.render_job = job.map(std::sync::Arc::new),
            InternalCommand::SongAdded => self.find_songs(),
            InternalCommand::LinkSongFolder(folder) => match self.show.state.shared().song_folders().with(folder) {
                Ok(folders) => self.set_song_folders(folders),
                Err(e) => log::warn!("songs: {}", e),
            },
            InternalCommand::SceneSaved(id) => self.route_saved(&id),
            InternalCommand::Live { scene, param, value } => {
                // live in the scene's copies on every ME (on program only when saves reload it too)
                for me in self.running_mes() {
                    me.send(Cmd::Edit { scene: scene.clone(), param: param.clone(), value: value.clone(), reload: self.operator.editor_reload });
                }
            }
        }
    }

    /// The ME controllers act on, if there is one `id`.
    fn set_active_me(&mut self, id: MeId) {
        if let Some(name) = self.me(id).map(|me| me.name.clone()) {
            self.operator.active_me = id;
            log::info!("active ME: {}", name);
        }
    }

    fn set_mode(&mut self, mode: ShowMode) {
        if mode == self.operator.mode {
            return;
        }
        self.operator.mode = mode;
        log::info!("{}", if mode == ShowMode::Setup { "setup mode: outputs, surfaces and the show's settings can be changed" } else { "show mode: outputs, surfaces and the show's settings are locked" });
    }

    fn set_editor_reload(&mut self, reload: EditorReload) {
        self.operator.editor_reload = reload;
        log::info!("{}", if reload == EditorReload::AlsoProgram { "saving in the editor reloads the patch on air too" } else { "saving in the editor reloads the patch on preview only" });
    }
}
