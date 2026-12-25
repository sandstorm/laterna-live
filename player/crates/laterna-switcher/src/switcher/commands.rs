//! Commands for an ME, a scene's values and the show; the show's own parts' internal ones.

use std::time::Instant;

use std::sync::Arc;

use laterna_show_timeline::TimelineCommand;
use laterna_core::api::command::{InternalCommand, NewTimeline, ShowCommand, SceneCommand};
use laterna_show_mixing::MeCommand;
use laterna_show_music::MusicCommand;
use laterna_show_types::ids::{MeId, MeName, SceneId};
use laterna_show_types::palette::{KeepsColors, Palette};
use laterna_core::show::settings::{EditorReload, ShowMode};
use laterna_core::show::state::SongFolders;

use crate::me::{Cmd, MeHandle};
use super::desk::{record, Desk};
use super::song_finder::SongSearch;

impl Desk {
    pub(super) fn me_command(&mut self, me: MeId, command: MeCommand) {
        let Some(handle) = self.me(me) else { return log::warn!("no ME {}", me.index()) };
        if let MeCommand::Brightness { brightness } = &command {
            self.state.keep_me(&handle.name, self.state.shared().on_air(&handle.name).with_brightness(*brightness));
        }
        if let MeCommand::KeepColors { on } = &command {
            return self.keep_colors(me, *on);
        }
        if let MeCommand::Automix { automix } = &command {
            return self.set_automix(me, *automix);
        }
        self.linked_command(me, &command);
        self.mes[me.index()].automix.operator(&command);
        if let Some(handle) = self.me(me) {
            handle.send(Cmd::Me(command));
        }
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
        self.keep_palette(&handle.name, palette);
    }

    /// The colours ME `me` keeps from now on (None: each scene in its own again).
    fn keep_palette(&self, me: &MeName, palette: Option<Palette>) {
        self.state.keep_me(me, self.state.shared().on_air(me).with_palette(palette));
    }

    /// The colours of the background on program (None: it has none, or black).
    fn program_colors(&self, me: &MeHandle) -> Option<Palette> {
        let view = me.view();
        let scene = &view.program.as_ref()?.scene;
        let background = !self.state.per_frame().is_key(scene);
        background.then(|| self.controls.palette_of(scene)).flatten()
    }

    /// The MEs that wait for colours to keep: from the scene on program, once that has some.
    pub(super) fn wait_for_colors(&self) {
        let per_frame = self.state.per_frame();
        for me in self.running_mes().filter(|me| per_frame.keeps_colors(&me.name) == KeepsColors::Waiting) {
            if let Some(palette) = self.program_colors(me) {
                log::info!("{}: keeps the colours of its program", me.name);
                self.keep_palette(&me.name, Some(palette));
            }
        }
    }

    /// The colours the active ME keeps, and its name, when it shows `scene` in them (not a key).
    pub(super) fn kept_colors(&self, scene: &SceneId) -> Option<(MeName, Arc<Palette>)> {
        let per_frame = self.state.per_frame();
        let me = self.me(self.operator.active_me)?;
        let palette = per_frame.palette(&me.name).filter(|_| !per_frame.is_key(scene))?;
        Some((me.name.clone(), palette.clone()))
    }

    /// While the active ME keeps its own colours, a command for a colour of `scene` changes those instead. Whether it did.
    pub(super) fn changed_kept_colors(&self, scene: &SceneId, command: &SceneCommand) -> bool {
        let Some((me, kept)) = self.kept_colors(scene) else { return false };
        let Some(palette) = self.controls.palette_after(&kept, scene, command) else { return false };
        self.keep_palette(&me, Some(palette));
        true
    }

    pub(super) fn timeline_command(&mut self, id: SceneId, command: TimelineCommand) {
        // (only the monitor hears it: the timeline does not move, nor is it locked for it)
        if let TimelineCommand::Scrub { at, moment } = command {
            if at.is_finite() && moment.is_finite() {
                self.sound.scrub(id, at.max(0.0), moment, Instant::now());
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
        self.music.set_held_by(self.timelines.songs_on_air().cloned());
        if let Err(e) = self.music.command(command, now) {
            log::warn!("music: {}", e);
        }
        // (also one that was refused may have moved it)
        self.publish_music();
        if self.music.take_started() {
            self.timelines.fade_out_songs(now);
            self.publish_timelines();
        }
        if self.music.take_new_songs() {
            self.find_songs();
        }
    }

    /// One music at a time: a timeline that plays its songs ends that of the player.
    pub(super) fn play_music(&mut self) {
        let now = self.clock.clock().seconds();
        if self.timelines.play_songs() {
            self.music.fade_out(now);
        }
        self.music.settle(now);
        self.publish_music();
    }

    /// The player's playlist is kept, and the threads that play it read what it plays now.
    pub(super) fn publish_music(&self) {
        self.state.keep_music(self.music.playlist());
        self.playing_music.set_if_new(self.music.playing());
    }

    /// An empty timeline on the disk, and among the show's scenes.
    fn new_timeline(&mut self, NewTimeline { group, name }: &NewTimeline) -> Result<(), String> {
        let groups = self.catalog.groups();
        let group = groups.iter().find(|other| other.name == *group).ok_or_else(|| format!("no group {}", group))?;
        self.timelines.create(&group.folder, name)?;
        self.rescan()
    }

    /// The show's folders looked at again.
    fn rescan(&mut self) -> Result<(), String> {
        let count = self.catalog.rescan()?;
        log::info!("rescan: {} scenes", count);
        self.find_timelines();
        Ok(())
    }

    /// The show's timelines as the catalog has them now.
    pub(super) fn find_timelines(&mut self) {
        let scenes = self.catalog.scenes();
        let timelines = scenes.iter().filter(|scene| self.sources.is_timeline(scene));
        let left = self.state.shared();
        self.timelines.set_scenes(timelines.map(|scene| (scene.id.clone(), scene.file.clone())), left.timeline_positions());
        self.publish_timelines();
        self.find_songs();
    }

    /// The sources that show the timelines and the sound read them as they are now, from their next frame on.
    pub(super) fn publish_timelines(&self) {
        self.playing_timelines.set(self.timelines.playing());
    }

    /// The sound files looked for again, on a thread: the timelines' and the music player's.
    fn find_songs(&self) {
        let folders = self.state.shared().song_folders().clone();
        let show = self.catalog.root().to_path_buf();
        self.song_finder.find(SongSearch { show, folders, timelines: self.timelines.song_search(), music: self.music.files() });
    }

    fn set_song_folders(&self, folders: SongFolders) {
        self.state.set_song_folders(folders);
        self.find_songs();
    }

    /// The timelines on air are locked, from the moment they get there. Those on program or preview, or open in an editor, may
    /// play soon: their songs stay in memory.
    pub(super) fn lock_timelines(&mut self) {
        let views: Vec<_> = self.running_mes().map(|me| me.view()).collect();
        self.timelines.set_on_air(|scene| views.iter().any(|view| view.shows(scene)));
        let on_me = views.iter().flat_map(|view| [view.program.as_ref().map(|on| &on.scene), view.preview.as_ref().map(|on| &on.scene)]).flatten();
        let edited = self.operator.edited_timeline(Instant::now());
        self.sound.edited(edited.clone());
        let near = on_me.cloned().chain(edited).filter(|scene| self.timelines.has(scene));
        self.near_timelines.set_if_new(near.collect());
    }

    pub(super) fn show_command(&mut self, command: ShowCommand) {
        match command {
            ShowCommand::Rescan => {
                if let Err(e) = self.rescan() {
                    log::warn!("rescan: {}", e);
                }
            }
            ShowCommand::NewTimeline { id, timeline } => {
                let answer = self.new_timeline(&timeline);
                if let Err(e) = &answer {
                    log::warn!("new timeline: {}", e);
                }
                record(&self.answers, |a| a.with_timeline(id, answer));
            }
            ShowCommand::SetArrangement { arrangement } => self.state.set_arrangement(arrangement),
            ShowCommand::SetLook { scene, look } => {
                self.state.set_look(&scene, look);
                self.controls.look_changed(&scene);
            }
            ShowCommand::Beat(beat) => self.controls.beat(beat),
            ShowCommand::SetSoundOutputs { outputs } => self.state.set_sound_outputs(outputs),
            ShowCommand::UnlinkSongFolder { name } => self.set_song_folders(self.state.shared().song_folders().without(&name)),
            ShowCommand::TestSound { output } => self.sound.test(output),
            ShowCommand::FindSoundDevices => self.sound.find_devices(),
            ShowCommand::Select { scene } => self.state.set_selected(scene),
            ShowCommand::ActiveMe { me } => self.set_active_me(me),
            ShowCommand::Bank { me, bank } => {
                if let Some(me) = self.me(me) {
                    self.state.set_bank(&me.name, bank);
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
            InternalCommand::LinkSongFolder(folder) => match self.state.shared().song_folders().with(folder) {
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
