//! The shell: the one owner of the switcher on the main thread. It starts the MEs, the show clock and the workers
//! beside them (sound input, controller, thumbnails, watchdog), carries out the `Command`s of every surface (keys and
//! `--demo` scripts are its `KeyAction`s), publishes the `Snapshot`, and closes it all again.

use super::*;
use super::multiview::{self, wrap_texture, MULTIVIEW_FPS};

#[derive(Clone, Debug, PartialEq)]
pub(super) enum KeyAction {
    /// for the active ME
    Me(MeCommand),
    /// the n-th scene (0..) to PVW, straight to PGM
    CueNth(usize),
    ProgramNth(usize),
    /// key k: the n-th scene as its source
    KeySourceNth(usize, usize),
    /// the scene under the cursor to PVW, the cursor up or down
    Cue,
    Up,
    Down,
    NextMe,
    Rescan,
    /// O / F: the output window of this ME (the one whose window the key was pressed in), else the active one's
    Window(Option<usize>, WindowCommand),
    OnTop,
    /// the scene under the cursor in the editor
    Edit,
    /// P: the multiview into --snap <dir>
    Capture,
    Quit,
    /// quit and start again (as after new MEs from the Outputs page)
    Restart,
}

impl Shell {
    pub(super) fn say(&self, s: impl Into<String>) {
        me::say(&self.log, s.into());
    }

    /// Starts the MEs (sharing textures with `gl`), the multiview and the web page.
    pub(super) fn init(&mut self, gl: OffscreenGlContext, mv_window: Option<(WindowSurface, Window)>, el: Option<&ActiveEventLoop>) -> Result<(), String> {
        crate::display::stay_awake();
        if let Some(n) = me_config::note() {
            self.say(n);
        }
        let renderer = gl.gl.string(gl::RENDERER);
        self.say(format!("renderer: {}", renderer));
        // ANGLE on its OpenGL backend breaks with contexts used from several threads at once: take turns there
        // (LATERNA_GL_SERIAL=1 / 0 forces it on / off)
        let serial = match std::env::var("LATERNA_GL_SERIAL").as_deref() {
            Ok("1") => true,
            Ok("0") => false,
            _ => renderer.contains("ANGLE") && renderer.contains("OpenGL"),
        };
        gl::SERIALIZE.store(serial, Ordering::Relaxed);
        if serial {
            self.say("GL serialized: the MEs take turns on the GPU (ANGLE OpenGL backend)");
        }
        let group = gl.share_group();
        let multi = self.specs.len() > 1;
        // the routing as show.json / the command line gave it (the Outputs page shows and changes it)
        let mut routes: Vec<route::Route> = self.specs.iter().flat_map(|s| s.routes.iter().cloned()).collect();
        let legacy: Vec<(String, std::path::PathBuf)> = self.specs.iter().filter_map(|s| Some((s.name.clone(), s.folder.clone()?))).collect();
        let show = crate::show_folder::open(self.opts.root.clone(), self.opts.groups.clone(), self.opts.restart_at_take, &legacy)?;
        let groups = show.catalog.groups().len();
        self.say(format!("{} scenes in {} group{}", show.catalog.scenes().len(), groups, if groups == 1 { "" } else { "s" }));
        show.state.measuring.store(self.opts.measure.is_some(), Ordering::Relaxed);
        if !self.opts.restore {
            show.state.forget_last();
        }
        self.show = Some(show.clone());
        // the show clock: an ME drives it, or a thread
        let clock = Arc::new(clock::Clock::default());
        let master = match self.opts.clock.as_deref() {
            Some("internal") => None,
            Some(name) => Some(self.specs.iter().position(|s| s.name == name).ok_or(format!("clock: no ME {}", name))?),
            None if self.specs.len() == 1 => Some(0),
            None => self.specs.iter().position(|s| s.routes.iter().any(|r| r.on && matches!(r.sink, route::Sink::DeckLink(_)))),
        };
        match master {
            Some(m) => self.say(format!("show clock: ME {}", self.specs[m].name)),
            None => {
                self.clock = Some(clock.clone());
                self.clock_thread = Some(ClockThread::start(&clock, self.opts.fps));
                self.say(format!("show clock: internal, {} fps", self.opts.fps));
            }
        }
        let mut mes = vec![];
        for (reader, spec) in std::mem::take(&mut self.specs).into_iter().enumerate() {
            // a display that is not connected (the show's HDMI output on a laptop alone): a plain window on the main
            // display instead, so the show still starts
            let mut missing = false;
            let monitor = match (spec.window, el) {
                (Some((Some(i), _)), Some(el)) => match el.available_monitors().nth(i) {
                    Some(m) => Some(m),
                    None => {
                        self.say(format!("{}: display {} is not connected: output window on the main display, not fullscreen", spec.name, i));
                        missing = true;
                        el.primary_monitor().or_else(|| el.available_monitors().next())
                    }
                },
                (_, Some(el)) => el.primary_monitor().or_else(|| el.available_monitors().next()),
                _ => None,
            };
            let settings = MeSettings {
                rate: self.opts.rate,
                automix: matches!(self.opts.demo, Demo::Show),
                fps: spec.config.fps.unwrap_or(self.opts.fps),
                vsync: self.opts.vsync,
                show: show.for_me(),
                clock: clock.clone(),
                master: master == Some(reader),
                reader,
            };
            let fps = settings.fps;
            let own_fps = spec.config.fps.is_some();
            let name = spec.name.clone();
            let off = spec.routes.iter().any(|r| r.sink == route::Sink::Window && !r.on);
            let h = me::start(spec, group, settings, self.opts.make_outputs.clone(), self.log.clone(), multi).map_err(|e| format!("ME {}: {}", name, e))?;
            // framebuffers in this context on the ME's textures
            let _turn = gl.turn();
            let mut read = vec![];
            for &(pgm, pvw) in &h.frames.textures {
                read.push((wrap_texture(&gl.gl, pgm)?, wrap_texture(&gl.gl, pvw)?));
            }
            let full = h.window.is_some_and(|w| w.1) && !missing;
            let open = h.window.is_some() && !off;
            if open {
                self.want_output.push((mes.len(), true, full));
            }
            for r in routes.iter_mut().filter(|r| r.sink == route::Sink::Window && r.me == h.name) {
                r.on = open;
            }
            self.windows.push(OutputWindow { open: open && el.is_some(), has: h.window.is_some(), display: h.window.and_then(|w| w.0) });
            // the brightness it had
            h.send(Cmd::Me(MeCommand::Brightness(show.state.brightness(&h.name) as f32)));
            mes.push(UiMe { h, read, cur: None, out: None, monitor, fps, own_fps, full });
        }
        let (multiview, mv_size) = multiview::target(&gl, &mes)?;
        if let Some((_, w)) = &mv_window {
            let _ = w.request_inner_size(LogicalSize::new(960.0, 960.0 * mv_size.1 as f64 / mv_size.0 as f64));
        }

        if let Some(s) = self.opts.measure.take() {
            // the ME with the largest picture, with an output window: as demanding as it gets
            let me = (0..mes.len()).max_by_key(|&i| mes[i].h.frames.width as i64 * mes[i].h.frames.height as i64).unwrap_or(0);
            if el.is_some() && mes[me].h.window.is_none() {
                self.want_output.push((me, true, false));
            }
            self.measure = Some(measure::Measure::new(me, s, &show.catalog.scenes())?);
        }
        self.workers.start(crate::beat_listener::listen(show.beat.clone()));
        self.cursor = vec![0; mes.len()];
        self.show_mes = self.opts.show_file.as_deref().and_then(laterna_store_folder::show_file::mes_summary);
        let outputs = Arc::new(outputs::Outputs {
            mes: mes.iter().map(|b| (b.h.name.clone(), b.h.sender())).collect(),
            routes: Mutex::new(routes),
            show_file: self.opts.show_file.clone(),
            wizard: self.opts.wizard,
            setup: Default::default(),
            log: self.log.clone(),
        });
        self.outputs = Some(outputs);
        self.running = Some(Running { mes, multiview, mv_size, gl, mv_window });
        // the first snapshot before anyone reads one
        self.publish();
        let log = self.log.clone();
        self.workers.start(apc::start(self.owner.handle(), move |s| me::say(&log, s)));

        // the web page: control surface + editor
        if let Some(addr) = self.opts.web.clone() {
            let editor: Option<web::Fallback> = if self.opts.edit {
                let native = crate::ops::registry().keys().map(|k| k.to_string()).collect();
                match laterna_control_editor::Backend::new(&self.opts.root, native, crate::paths::config_file("editor-settings.json"), self.owner.handle()) {
                    Ok(b) => Some(Box::new(move |req| b.handle(req))),
                    Err(e) => {
                        self.say(format!("editor off: {}", e));
                        None
                    }
                }
            } else {
                None
            };
            // (a measuring run measures, and tests have no player to render with)
            if self.opts.edit && !show.state.measuring.load(Ordering::Relaxed) && !cfg!(test) {
                let r = self.running.as_ref().unwrap();
                let sizes = r.mes.iter().map(|b| (b.h.name.clone(), (b.h.frames.width, b.h.frames.height))).collect();
                self.workers.start(thumbnails::start(show.catalog.clone(), self.opts.root.clone(), sizes, self.owner.handle(), self.log.clone()));
            }
            let pin = web::persistent_pin(self.opts.pin.clone(), crate::paths::config_file("switcher-pin"));
            let config = web::Config {
                addr,
                pin: pin.clone(),
                root: self.opts.root.clone(),
                editor,
                devices: self.opts.devices,
                syphon: cfg!(all(target_os = "macos", feature = "syphon")),
                saves: self.opts.show_file.is_some(),
            };
            match web::start(config, self.owner.handle()) {
                Ok((url, port)) => {
                    self.say(format!("control: {}   (browser / iPad; the PIN is in the address)", url));
                    self.local_web = Some((format!("http://127.0.0.1:{}", port), pin));
                }
                Err(e) => self.say(format!("web page off: {}", e)),
            }
        }
        self.started = Instant::now();
        let r = self.running.as_ref().unwrap();
        let mut watched: Vec<watchdog::Watched> = r.mes.iter().map(|b| watchdog::Watched { name: b.h.name.clone(), mark: b.h.frames.mark.clone(), view: Some(b.h.view.clone()) }).collect();
        watched.push(watchdog::Watched { name: "multiview and control".into(), mark: self.mark.clone(), view: None });
        self.workers.start(watchdog::start(watched, self.log.clone()));
        me_config::started();
        Ok(())
    }

    pub(super) fn run_headless(&mut self) -> Result<(), String> {
        let gl = OffscreenGlContext::new(16, 16)?;
        self.init(gl, None, None)?;
        let fps = self.opts.fps;
        let start = Instant::now();
        for k in 1u64.. {
            self.step();
            if self.quit {
                break;
            }
            #[cfg(all(target_os = "macos", feature = "syphon"))]
            laterna_io_syphon::pump(0.0);
            let next = k as f64 / fps;
            let now = start.elapsed().as_secs_f64();
            if next > now {
                std::thread::sleep(std::time::Duration::from_secs_f64(next - now));
            }
        }
        Ok(())
    }

    pub(super) fn me_count(&self) -> usize {
        self.running.as_ref().map_or(0, |r| r.mes.len())
    }

    pub(super) fn scenes(&self) -> Arc<Vec<laterna_core::catalog::Scene>> {
        self.show.as_ref().map(|s| s.catalog.scenes()).unwrap_or_default()
    }

    /// A command from the page, the controller, the editor or the keys.
    pub(super) fn command(&mut self, c: Command) {
        match c {
            Command::Me(MeId(me), c) => self.me_command(me, c),
            Command::Values(id, c) => self.values(id, c),
            Command::Outputs(c) => self.outputs_command(c),
            Command::Show(c) => self.show_command(c),
        }
    }

    pub(super) fn me_command(&mut self, me: usize, c: MeCommand) {
        let Some(r) = &self.running else { return };
        let Some(b) = r.mes.get(me) else { return self.say(format!("no ME {}", me)) };
        match &c {
            MeCommand::Brightness(v) => {
                if let Some(show) = &self.show {
                    show.state.set_brightness(&b.h.name, *v as f64);
                }
            }
            // the keys' cursor follows what is switched
            MeCommand::Cue(id) | MeCommand::Program(id) => {
                if let Some(i) = self.scenes().iter().position(|s| s.id == id.as_str()) {
                    self.cursor[me] = i;
                }
            }
            _ => {}
        }
        b.h.send(Cmd::Me(c));
    }

    /// A scene's control values: kept in the state, sent to its running sources.
    pub(super) fn values(&mut self, id: SceneId, c: ValueCommand) {
        let Some(show) = &self.show else { return };
        let (controls, id) = (&show.controls, id.as_str());
        match c {
            ValueCommand::Set { name, value } => controls.set_param(id, &name, value),
            ValueCommand::Hue { name, pos } => controls.set_hue(id, &name, pos),
            ValueCommand::Follow { name, follow } => {
                if let Err(e) = controls.set_follow(id, &name, &follow) {
                    self.say(format!("{}: {}", id, e));
                }
            }
            ValueCommand::NextFollow { name } => controls.next_anim(id, &name),
            ValueCommand::StorePreset(k) => controls.store_preset(id, k),
            ValueCommand::RecallPreset(k) => controls.recall_preset(id, k),
            ValueCommand::Reset => controls.reset(id),
            ValueCommand::Randomize => controls.randomize(id),
            ValueCommand::Live { param, value } => {
                // live in the scene's copies on every ME (on air only when saves reload on air too)
                for b in self.running.iter().flat_map(|r| &r.mes) {
                    b.h.send(Cmd::Edit { scene: id.to_string(), param: param.clone(), value: value.clone(), on_air: self.reload_on_air });
                }
            }
        }
    }

    pub(super) fn outputs_command(&mut self, c: OutputCommand) {
        let n = self.me_count();
        let Some(o) = self.outputs.clone() else { return };
        match c {
            OutputCommand::Route(req, reply) => {
                let answer = |e: String| RouteAnswer { error: Some(e), ..Default::default() };
                if o.setup.running() {
                    return reply.send(answer("the DeckLink setup is running".into()));
                }
                let names: Vec<String> = o.mes.iter().map(|m| m.0.clone()).collect();
                let plan = match outputs::plan(&req, &names, &self.windows, self.displays.len()) {
                    Ok(p) => p,
                    Err(e) => return reply.send(answer(e)),
                };
                self.route(o, req, plan, reply);
            }
            OutputCommand::Identify(asks) => {
                for b in self.running.iter().flat_map(|r| &r.mes) {
                    b.h.send(Cmd::Identify(asks.clone()));
                }
            }
            OutputCommand::Retry(reply) => {
                if o.setup.running() {
                    return reply.send(Err("the DeckLink setup is running".into()));
                }
                // (waits for every ME)
                std::thread::spawn(move || reply.send(me::retry_outputs(&o.mes)));
            }
            OutputCommand::ShowFps(fps) => self.set_show_fps(fps),
            OutputCommand::Window(MeId(i), _) if i >= n => {}
            OutputCommand::Window(MeId(i), w) => match w {
                WindowCommand::Toggle => {
                    let open = self.running.as_ref().and_then(|r| r.mes[i].out.as_ref()).is_some_and(|o| o.visible);
                    self.want_output.push((i, !open, false));
                }
                WindowCommand::Fullscreen => self.want_output.push((i, true, true)),
                WindowCommand::Show { open, display } => self.want_windows.push((i, open, display)),
            },
            OutputCommand::OnTop(on) => {
                self.on_top = on;
                if let Some((_, w)) = self.running.as_ref().and_then(|r| r.mv_window.as_ref()) {
                    w.set_window_level(if on { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal });
                }
                self.say(if on { "multiview: always on top" } else { "multiview: normal window" });
            }
            OutputCommand::DisplayRate(MeId(i)) if i < n => self.display_rate(i),
            OutputCommand::ShowRate(MeId(i)) if i < n => self.show_rate(i),
            OutputCommand::DisplayRate(_) | OutputCommand::ShowRate(_) => {}
            OutputCommand::Setup(req, reply) => {
                // (an answer to the wizard waits for its next question)
                std::thread::spawn(move || reply.send(decklink_wizard::request(&o, req)));
            }
        }
    }

    /// A routing from the Outputs page: the windows as planned at once (what the page asks for next), applied on a
    /// thread of its own (it waits for every ME), then the windows opened or closed and the frame rate set.
    pub(super) fn route(&mut self, o: Arc<outputs::Outputs>, req: RouteRequest, plan: outputs::Plan, reply: laterna_core::command::Reply<RouteAnswer>) {
        let before = self.windows.clone();
        if let Some(w) = &plan.windows {
            self.windows = w.clone();
        }
        let show = self.owner.handle();
        std::thread::spawn(move || {
            let mut answer = outputs::put_routes(&o, &plan.routes, &plan.configs);
            if answer.error.is_none() || answer.partly {
                for (i, w) in plan.windows.iter().flatten().enumerate() {
                    if (w.open, w.display) != (before[i].open, before[i].display) {
                        show.send(Command::Outputs(OutputCommand::Window(MeId(i), WindowCommand::Show { open: w.open, display: w.display.filter(|_| w.has) })));
                    }
                }
                if let Some(fps) = req.fps {
                    show.send(Command::Outputs(OutputCommand::ShowFps(fps)));
                    if let Err(e) = outputs::save_fps(&o, fps) {
                        answer = RouteAnswer { error: Some(e), partly: true, saved: false };
                    }
                }
            }
            reply.send(answer);
        });
    }

    pub(super) fn show_command(&mut self, c: ShowCommand) {
        let Some(show) = self.show.clone() else { return };
        match c {
            ShowCommand::Rescan => {
                let scenes = show.catalog.scenes();
                let at: Vec<Option<String>> = self.cursor.iter().map(|&i| scenes.get(i).map(|s| s.id.clone())).collect();
                match show.catalog.rescan() {
                    Ok(n) => {
                        let now = show.catalog.scenes();
                        // the cursors stay on their scenes
                        for (c, id) in self.cursor.iter_mut().zip(at) {
                            *c = id.and_then(|id| now.iter().position(|s| s.id == id)).unwrap_or(0);
                        }
                        self.say(format!("rescan: {} scenes", n));
                    }
                    Err(e) => self.say(format!("rescan: {}", e)),
                }
            }
            ShowCommand::SceneSaved(id) => self.route_saved(id.as_str()),
            ShowCommand::Layout(l) => show.state.set_layout(l),
            ShowCommand::Beat(b) => show.controls.beat(b),
            ShowCommand::Select(id) => show.state.set_sel(id.map(|i| i.0)),
            ShowCommand::ActiveMe(MeId(i)) => {
                if let Some(b) = self.running.as_ref().and_then(|r| r.mes.get(i)) {
                    self.active = i;
                    self.say(format!("active ME: {}", b.h.name));
                }
            }
            ShowCommand::Layer(MeId(i), n) => {
                if let Some(b) = self.running.as_ref().and_then(|r| r.mes.get(i)) {
                    show.state.set_layer(&b.h.name, n);
                }
            }
            ShowCommand::ReloadOnAir(on) => {
                self.reload_on_air = on;
                self.say(if on { "saving in the editor reloads the patch on air too" } else { "saving in the editor reloads the patch on preview only" });
            }
            ShowCommand::Mes(mes, reply) => {
                let r = self.outputs.as_ref().map_or(Err("starting".into()), |o| outputs::save_mes(o, &show.state, &mes));
                self.restart |= r.is_ok();
                reply.send(r);
            }
            ShowCommand::Controller(c) => self.controller = c,
        }
    }

    /// A key in the windows or a --demo script.
    pub(super) fn key(&mut self, k: KeyAction) {
        let n = self.me_count();
        if n == 0 {
            return;
        }
        if k != KeyAction::Quit {
            self.quit_armed = None;
        }
        let me = self.active.min(n - 1);
        let scenes = self.scenes();
        // the n-th scene for the active ME (there is none: nothing happens)
        let on_nth = |i: usize, c: &dyn Fn(SceneId) -> MeCommand| scenes.get(i).map(|s| Command::Me(MeId(me), c(SceneId(s.id.clone()))));
        let c = match k {
            KeyAction::Me(c) => Some(Command::Me(MeId(me), c)),
            KeyAction::CueNth(i) => on_nth(i, &MeCommand::Cue),
            KeyAction::ProgramNth(i) => on_nth(i, &MeCommand::Program),
            KeyAction::KeySourceNth(k, i) => on_nth(i, &|id| MeCommand::Key(k, KeyCommand::Source(id))),
            KeyAction::Cue => on_nth(self.cursor[me], &MeCommand::Cue),
            KeyAction::Up | KeyAction::Down => {
                let len = scenes.len().max(1);
                let c = &mut self.cursor[me];
                *c = if k == KeyAction::Up { (*c + len - 1) % len } else { (*c + 1) % len };
                return;
            }
            KeyAction::NextMe => Some(Command::Show(ShowCommand::ActiveMe(MeId((me + 1) % n)))),
            KeyAction::Rescan => Some(Command::Show(ShowCommand::Rescan)),
            KeyAction::Window(at, w) => Some(Command::Outputs(OutputCommand::Window(MeId(at.unwrap_or(me)), w))),
            KeyAction::OnTop => Some(Command::Outputs(OutputCommand::OnTop(!self.on_top))),
            KeyAction::Edit => return self.edit(me),
            KeyAction::Capture => {
                self.snap_pending = true;
                return;
            }
            KeyAction::Restart => {
                self.restart = true;
                return;
            }
            KeyAction::Quit => {
                if self.quit_armed.is_some_and(|t| t.elapsed().as_secs_f64() < 2.0) {
                    self.quit = true;
                } else {
                    self.quit_armed = Some(Instant::now());
                    self.say("press Q again to quit");
                }
                return;
            }
        };
        if let Some(c) = c {
            self.command(c);
        }
    }

    /// Opens the editor for the scene under ME `i`'s cursor in the browser on this machine.
    pub(super) fn edit(&self, i: usize) {
        let Some((base, pin)) = &self.local_web else { return self.say("editor: the web page is off") };
        let Some(e) = self.scenes().get(self.cursor[i]).cloned() else { return };
        let url = format!("{}/edit/{}?pin={}", base, e.id.replace(' ', "%20"), pin);
        let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
        match std::process::Command::new(opener).arg(&url).spawn() {
            Ok(_) => self.say(format!("editor: {}", url)),
            Err(e) => self.say(format!("{} {}: {}", opener, url, e)),
        }
    }

    /// A saved patch (its path below the editor root: the scene id) goes to every ME.
    pub(super) fn route_saved(&self, id: &str) {
        let Some(r) = &self.running else { return };
        for b in &r.mes {
            b.h.send(Cmd::Saved(if self.reload_on_air { format!("pgm:{}", id) } else { id.to_string() }));
        }
    }

    /// The snapshot of everything as it is now, for the page, the controller, the editor and a measuring run.
    pub(super) fn publish(&mut self) {
        self.published = Instant::now();
        let (Some(show), Some(r)) = (&self.show, &self.running) else { return };
        let scenes = show.catalog.scenes();
        let per_frame = show.state.per_frame();
        let groups = show.catalog.groups();
        let info = scenes
            .iter()
            .map(|e| SceneInfo {
                kind: show.sources.loader().kind(&e.file),
                params: show.controls.param_defs(&e.id),
                params_known: show.controls.params_known(&e.id),
                follow_values: show.controls.follow_values(&e.id),
                hues: show.controls.hues(&e.id),
                restart: per_frame.restart(e, groups),
                note: show.sources.note(&e.id),
                cost: show.costs.get(&e.id),
            })
            .collect();
        let state = show.state.shared();
        let mes = r
            .mes
            .iter()
            .enumerate()
            .map(|(i, b)| MeSnapshot {
                name: b.h.name.clone(),
                size: (b.h.frames.width, b.h.frames.height),
                view: b.h.view.lock().unwrap().clone(),
                layer: show.state.layer(&b.h.name),
                window: self.windows.get(i).copied(),
            })
            .collect();
        let log = self.log.lock().unwrap();
        let o = self.outputs.as_ref();
        self.owner.publish(Snapshot {
            mes,
            active: self.active,
            groups: groups.to_vec(),
            info,
            per_frame,
            beat: show.beat.view(),
            log: log.iter().skip(log.len().saturating_sub(40)).cloned().collect(),
            reload_on_air: self.reload_on_air,
            on_top: self.on_top,
            multiview: !self.opts.no_window,
            outputs: OutputsView {
                routes: o.map(|o| o.routes.lock().unwrap().clone()).unwrap_or_default(),
                displays: self.displays.clone(),
                fps: self.opts.fps,
                show_mes: self.show_mes.clone(),
                setup: o.filter(|o| o.wizard.is_some()).map(|o| SetupView { running: o.setup.running(), off_air: o.setup.off_air() }),
            },
            controller: self.controller.clone(),
            scenes,
            state,
        });
    }

    /// One UI frame: commands, keys, the MEs' newest frames into the multiview and the output windows.
    pub(super) fn step(&mut self) {
        if self.running.is_none() {
            return;
        }
        self.mark.fetch_add(0x100, Ordering::Relaxed);
        if self.restart {
            me_config::again();
            self.quit = true;
            return;
        }
        let now = self.started.elapsed().as_secs_f64();
        if self.opts.seconds.is_some_and(|s| now >= s) || crate::stop::asked() {
            self.quit = true;
            return;
        }
        let commands: Vec<Command> = self.owner.commands().collect();
        let asked = !commands.is_empty();
        for c in commands {
            // a measuring run alone switches
            if self.measure.is_some() && matches!(c, Command::Me(..)) {
                continue;
            }
            self.command(c);
        }
        for k in std::mem::take(&mut self.pending) {
            self.key(k);
        }
        self.measure_step();
        // values changed without the page (a brightness from the script or a controller) are kept too
        if let Some(show) = &self.show {
            for b in self.running.iter().flat_map(|r| &r.mes) {
                let on = b.h.view.lock().unwrap().on();
                if let Some(on) = on {
                    show.state.set_last_on(&b.h.name, on);
                }
            }
        }
        // shader folders reload like a save in the editor
        for id in self.show.as_ref().map(|show| show.changed_shaders()).unwrap_or_default() {
            self.route_saved(&id);
        }
        let mut snap = std::mem::take(&mut self.snap_pending);
        while self.script.first().is_some_and(|(t, _)| *t <= now) {
            let (_, k) = self.script.remove(0);
            match k.as_str() {
                "snap" => snap = true, // after this frame's multiview
                k => {
                    if let Some(a) = script_key(k) {
                        self.key(a);
                    }
                }
            }
        }
        if asked || self.published.elapsed() >= PUBLISH {
            self.publish();
        }
        self.draw(snap);
    }

    /// Lets go of everything, the outputs above all; a second call does nothing.
    pub(super) fn close(&mut self) {
        if std::mem::replace(&mut self.closed, true) {
            return;
        }
        // the workers in reverse order: the watchdog first, the controller goes dark, the sound input stops
        self.workers = Workers::default();
        self.measure_report();
        // a stuck patch can hold the GL turn all of this waits for
        let _ = std::thread::Builder::new().name("quit".into()).spawn(|| {
            std::thread::sleep(QUIT_WAIT);
            eprintln!("quit: something hangs, ending anyway");
            me_config::start_again_if_asked();
            std::process::exit(1);
        });
        if let Some(show) = &self.show {
            show.state.flush();
        }
        if let Some(r) = self.running.take() {
            // dropping the ME handles ends their threads (outputs closed, GL objects freed)
            self.say("quitting: closing the outputs");
            drop(r);
            self.say("outputs closed");
        }
        // (after the MEs: one that follows the clock waits for its ticks)
        self.clock_thread = None;
    }
}

/// How long quitting may take before the process ends anyway (longer than the sources' own wait).
pub(super) const QUIT_WAIT: std::time::Duration = std::time::Duration::from_secs(20);

impl ApplicationHandler for Shell {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.running.is_some() {
            return;
        }
        if let Err(e) = self.open_windows(el) {
            self.error = Some(e);
            el.exit();
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(r) = self.running.as_ref() else { return };
        let mv_id = r.mv_window.as_ref().map(|w| w.1.id());
        let out_me = r.mes.iter().position(|b| b.out.as_ref().is_some_and(|o| o.window.id() == id));
        match event {
            // closing an output window hides it; closing the multiview is a quit request like Q
            WindowEvent::CloseRequested if out_me.is_some() => self.want_output.push((out_me.unwrap(), false, false)),
            WindowEvent::CloseRequested => self.pending.push(KeyAction::Quit),
            WindowEvent::ScaleFactorChanged { .. } => {
                if let Some(o) = out_me.and_then(|i| r.mes[i].out.as_ref()) {
                    crate::window::plain_output(&o.window);
                }
            }
            WindowEvent::ModifiersChanged(m) => self.ctrl = m.state().control_key() || m.state().super_key(),
            WindowEvent::KeyboardInput { event: KeyEvent { logical_key, state: ElementState::Pressed, .. }, .. } => {
                if let Some(a) = window_key(&logical_key, self.ctrl) {
                    // O / F in an output window act on that window's ME
                    self.pending.push(match a {
                        KeyAction::Window(None, w) => KeyAction::Window(out_me, w),
                        a => a,
                    });
                }
            }
            WindowEvent::RedrawRequested if Some(id) == mv_id => {
                self.step();
                if self.quit {
                    el.exit();
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let wanted = std::mem::take(&mut self.want_windows);
        for (i, open, display) in wanted {
            let Some(b) = self.running.as_mut().and_then(|r| r.mes.get_mut(i)) else { continue };
            if let Some(m) = display.and_then(|d| el.available_monitors().nth(d)) {
                // to another display: closed first (that one gets its mode back)
                if b.monitor.as_ref() != Some(&m) && b.out.as_ref().is_some_and(|o| o.visible) {
                    self.want_output.push((i, false, false));
                }
                (b.monitor, b.full) = (Some(m), true);
            }
            self.want_output.push((i, open, b.full));
        }
        if Instant::now() >= self.next_displays {
            self.next_displays = Instant::now() + std::time::Duration::from_secs(1);
            let main = el.primary_monitor();
            self.displays = el
                .available_monitors()
                .enumerate()
                .map(|(k, m)| {
                    let (name, s) = (m.name().unwrap_or(format!("display {}", k)), m.size());
                    format!("{} {}×{}{}", name, s.width, s.height, if main.as_ref() == Some(&m) { " (main display)" } else { "" })
                })
                .collect();
        }
        for (i, open, full) in std::mem::take(&mut self.want_output) {
            let name = self.running.as_ref().and_then(|r| r.mes.get(i)).map(|b| b.h.name.clone()).unwrap_or_default();
            match self.set_output(el, i, open, full) {
                Ok(()) => self.say(format!("{}: output window {}", name, if open { "open" } else { "hidden" })),
                Err(e) => self.say(format!("{}: output window: {}", name, e)),
            }
            let is = self.running.as_ref().and_then(|r| r.mes.get(i)).and_then(|b| b.out.as_ref()).is_some_and(|o| o.visible);
            if let Some(w) = self.windows.get_mut(i) {
                w.open = is;
                w.has |= is;
            }
        }
        #[cfg(target_os = "macos")]
        self.check_displays();
        if crate::stop::asked() {
            el.exit();
        }
        if let Some((_, w)) = self.running.as_ref().and_then(|r| r.mv_window.as_ref()) {
            let now = Instant::now();
            if now >= self.next_mv {
                w.request_redraw();
                let period = std::time::Duration::from_secs_f64(1.0 / MULTIVIEW_FPS);
                self.next_mv += period;
                if self.next_mv < now {
                    self.next_mv = now + period;
                }
            }
            el.set_control_flow(ControlFlow::WaitUntil(self.next_mv));
        }
    }

    /// (after Cmd+Q the process ends without coming back from the event loop: the outputs are closed here)
    fn exiting(&mut self, _el: &ActiveEventLoop) {
        self.close();
    }
}

/// `ctrl`: Ctrl (or Cmd) held, Ctrl+digit is the PGM row
pub(super) fn window_key(k: &Key, ctrl: bool) -> Option<KeyAction> {
    Some(match k.as_ref() {
        Key::Named(NamedKey::ArrowUp) => KeyAction::Up,
        Key::Named(NamedKey::ArrowDown) => KeyAction::Down,
        Key::Named(NamedKey::Enter) => KeyAction::Cue,
        Key::Named(NamedKey::Space) => KeyAction::Me(MeCommand::Auto),
        Key::Named(NamedKey::Tab) => KeyAction::NextMe,
        Key::Character(c) => {
            let c = c.chars().next()?;
            return match (ctrl, c) {
                (true, d @ '1'..='9') => Some(KeyAction::ProgramNth(d as usize - '1' as usize)),
                (true, _) => None,
                (false, c) => char_key(c),
            };
        }
        _ => return None,
    })
}

/// A key in a --demo script: space, enter, up, down, tab, ctrl+1..9, key1-src-4 …, bright-50, restart, or the key's
/// character.
pub(super) fn script_key(k: &str) -> Option<KeyAction> {
    match k {
        "space" => Some(KeyAction::Me(MeCommand::Auto)),
        "enter" => Some(KeyAction::Cue),
        "up" => Some(KeyAction::Up),
        "down" => Some(KeyAction::Down),
        "tab" => Some(KeyAction::NextMe),
        "restart" => Some(KeyAction::Restart),
        k if k.starts_with("ctrl+") => k[5..].parse::<usize>().ok().filter(|d| (1..=9).contains(d)).map(|d| KeyAction::ProgramNth(d - 1)),
        k if k.starts_with("key") || k.starts_with("dsk") => key_word(k),
        k if k.starts_with("bright-") => k[7..].parse::<f32>().ok().filter(|p| (0.0..=100.0).contains(p)).map(|p| KeyAction::Me(MeCommand::Brightness(p / 100.0))),
        k => k.chars().next().and_then(char_key),
    }
}

/// A downstream key in a --demo script: key1-src-4 (patch 4 as key 1's source), key1-cut, key1-auto, key2-tie ("dsk1-…" also).
pub(super) fn key_word(w: &str) -> Option<KeyAction> {
    let mut p = w.strip_prefix("key").or(w.strip_prefix("dsk"))?.split('-');
    let k = p.next()?.parse::<usize>().ok().filter(|k| *k >= 1)? - 1;
    let c = match (p.next()?, p.next()) {
        ("src", Some(i)) => return Some(KeyAction::KeySourceNth(k, i.parse::<usize>().ok().filter(|i| *i >= 1)? - 1)),
        ("cut", None) => KeyCommand::Cut,
        ("auto", None) => KeyCommand::Auto,
        ("tie", None) => KeyCommand::Tie,
        _ => return None,
    };
    Some(KeyAction::Me(MeCommand::Key(k, c)))
}

pub(super) fn char_key(c: char) -> Option<KeyAction> {
    let me = |c| Some(KeyAction::Me(c));
    match c.to_ascii_lowercase() {
        ' ' => me(MeCommand::Auto),
        'c' => me(MeCommand::Cut),
        'b' => me(MeCommand::Ftb),
        '+' | '=' => me(MeCommand::RateUp),
        '-' | '_' => me(MeCommand::RateDown),
        'd' => me(MeCommand::Automix(None)),
        's' => Some(KeyAction::Rescan),
        'f' => Some(KeyAction::Window(None, WindowCommand::Fullscreen)),
        'o' => Some(KeyAction::Window(None, WindowCommand::Toggle)),
        'p' => Some(KeyAction::Capture),
        't' => Some(KeyAction::OnTop),
        'q' => Some(KeyAction::Quit),
        'e' => Some(KeyAction::Edit),
        'k' => Some(KeyAction::Up),
        'j' => Some(KeyAction::Down),
        d @ '1'..='9' => Some(KeyAction::CueNth(d as usize - '1' as usize)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_is_parsed_and_sorted() {
        let s = parse_script("2:snap 0.5:2  1:space").unwrap();
        assert_eq!(s, vec![(0.5, "2".to_string()), (1.0, "space".to_string()), (2.0, "snap".to_string())]);
        assert!(parse_script("1-space").is_err());
        assert!(parse_script("x:space").is_err());
    }

    #[test]
    fn script_keys() {
        assert_eq!(key_word("key1-src-4"), Some(KeyAction::KeySourceNth(0, 3)));
        assert_eq!(key_word("key2-auto"), Some(KeyAction::Me(MeCommand::Key(1, KeyCommand::Auto))));
        assert_eq!(key_word("key1-tie"), Some(KeyAction::Me(MeCommand::Key(0, KeyCommand::Tie))));
        assert_eq!(key_word("key0-cut"), None);
        assert_eq!(key_word("key1-src-0"), None);
        assert_eq!(key_word("dsk1-cut-2"), None);
        assert_eq!(script_key("ctrl+3"), Some(KeyAction::ProgramNth(2)));
        assert_eq!(script_key("bright-50"), Some(KeyAction::Me(MeCommand::Brightness(0.5))));
        assert_eq!(script_key("2"), Some(KeyAction::CueNth(1)));
        assert_eq!(script_key("o"), Some(KeyAction::Window(None, WindowCommand::Toggle)));
    }
}
