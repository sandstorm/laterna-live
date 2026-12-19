// The JSON the switcher and the Web UI exchange, written by hand after the Rust side (ui_state.rs, parse.rs and what
// they call). Named after it; one file, so that types generated from the Rust structs can replace it later.

// ---- Operate: ui_state::state (GET /api/state, pushed on the socket) ------------------------------------------------

/** ui_state::state: the whole show as Operate sees it */
export interface UiState {
  build: string;
  groups: Group[];
  /** the scenes (one column each), in the catalog's order */
  entries: Scene[];
  layout: Layout | null;
  mes: Me[];
  /** the ME Operate works on (index into `mes`) */
  active: number;
  log: string[];
  /** the cables editor is there */
  editor: boolean;
  controller: Controller;
  /** the selected scene (SEL), shared with the APC */
  sel: string | null;
  beat: BeatPage | null;
  /** the DeckLink wizard runs and has taken the DeckLink outputs off air */
  setupOffAir: boolean;
  reloadPgm: boolean;
  onTop: boolean;
  /** there is a multiview window */
  multiview: boolean;
}

/** laterna_core::show_config::Group: a folder of scenes */
export interface Group {
  name: string;
  restart: boolean | null;
}

export type Role = "background" | "key";

/** a scene of the catalog with what its source says about it (laterna_core::snapshot::SceneInfo) */
export interface Scene {
  id: string;
  name: string;
  /** index into `UiState.groups` */
  group: number;
  role: Role;
  /** restart on take, as the scene's folder says (the layout may say otherwise) */
  restart: boolean;
  cost: Cost | null;
  note: string | null;
  /** "cables", "isf", "shadertoy" */
  kind: string;
  params: Param[];
  /** an image control's choices; null without one */
  images?: string[] | null;
  values: Record<string, ParamValue>;
  /** what a value follows (beat or sound) */
  anims: Record<string, Follow>;
  /** the values as they move now */
  animValues?: Record<string, ParamValue>;
  /** where a colour's hue fader is */
  hues?: Record<string, number>;
  /** the 14 preset slots (null: empty) */
  presets: (Record<string, ParamValue> | null)[];
  /** the source has told its controls (a cables patch: once loaded) */
  paramsKnown: boolean;
  /** the editor's address of a cables scene */
  edit: string | null;
  /** its screenshot */
  thumb: string | null;
}

/** laterna_algo_frametime::Cost: what a frame of the scene takes */
export interface Cost {
  ms: number;
  cpuMs: number;
  maxMs: number;
  turnMs: number;
  fps: number;
  gpuMs: number | null;
  /** measured in the last seconds (it runs) */
  live: boolean;
}

export type ParamValue = number | boolean | string | number[] | null;

/** laterna_source::Param::to_json: one control of a scene */
export type Param = FloatParam | PointParam | ChoiceParam | PlainParam;
interface ParamBase {
  name: string;
  label: string;
  default: ParamValue;
}
export interface FloatParam extends ParamBase {
  kind: "float";
  min: number | null;
  max: number | null;
}
export interface PointParam extends ParamBase {
  kind: "point";
  min: number[] | null;
  max: number[] | null;
}
export interface ChoiceParam extends ParamBase {
  kind: "choice";
  values: ParamValue[];
  labels: string[];
}
export interface PlainParam extends ParamBase {
  kind: "bool" | "color" | "text" | "event" | "image";
}

/** laterna_core's follow: what a value follows instead of staying fixed */
export type Follow = BeatFollow | SoundFollow;
interface FollowBase {
  /** the two ends it moves between (numbers, or colours) */
  from: number | number[];
  to: number | number[];
  /** soft steps (for curves and hits that jump) */
  soft: boolean;
}
export interface BeatFollow extends FollowBase {
  mode: "beat";
  curve: string;
  beats: number;
}
export interface SoundFollow extends FollowBase {
  mode: "audio";
  band: string;
  /** what a hit does: "level" (it follows the level), "switch", "random", "randomColor" */
  each?: string;
}

/** laterna_core::show_state::Layout: how the page arranges the scenes, shared by every ME */
export interface Layout {
  /** column order by scene id (the rest as the catalog lists them) */
  order: string[];
  /** restart on take, by scene */
  restart: Record<string, boolean>;
  /** frame rate cap, by scene */
  cap: Record<string, FrameRateCap>;
  /** render resolution, by scene */
  scale: Record<string, Scale>;
  /** visible buttons: by ME name or "*", by row ("pvw", "pgm", "key1"…), by scene */
  vis: Record<string, Record<string, Record<string, boolean>>>;
  /** each ME's banks, by ME name */
  banks: Record<string, MeBanks>;
  /** the scenes' own names */
  names: Record<string, string>;
}

/** laterna_core::show_state::FrameRateCap */
export interface FrameRateCap {
  fps: number;
  /** crossfade between renders (else hold) */
  blend: boolean;
}

/** laterna_core::show_state::Scale: a half or a quarter of the ME's size */
export interface Scale {
  div: number;
  dither: boolean;
}

/** laterna_core::show::banks: an ME's 8 banks of columns */
export interface MeBanks {
  cols?: number;
  /** per bank, per column: a scene id or null; missing: the scenes one after the other */
  slots?: (string | null)[][];
  names?: string[];
}

/** an ME as ui_state::state shows it (laterna_core::snapshot::MeView) */
export interface Me {
  name: string;
  size: [number, number];
  pgm: OnAir | null;
  pvw: Cued | null;
  /** an AUTO running: how far (0..1); null: none */
  mix: number | null;
  /** AUTO's duration in seconds */
  rate: number;
  ftb: number;
  ftbOn: boolean;
  brightness: number;
  /** beats between automix takes; 0: off */
  automix: number;
  bank: number;
  fps: number;
  error: string | null;
  warnings: string[];
  loading: string[];
  down: DownOutput[];
  /** seconds until the failed outputs are tried again */
  retryIn: number | null;
  /** the display refreshes at this rate, which does not fit the ME's */
  wrongHz: number | null;
  targetFps: number;
  gpuParts: GpuParts | null;
  health: Health | null;
  timing: Timing | null;
  keys: KeyLayer[];
}

export interface OnAir {
  name: string;
  ms: number;
}
export interface Cued extends OnAir {
  /** held at its first frame until taken */
  held: boolean;
}

/** a key layer of an ME */
export interface KeyLayer {
  src: string | null;
  on: boolean;
  level: number;
  /** armed: goes on air with the next take */
  tie: boolean;
  rate: number;
}

/** ui_state::gpu_parts: the GPU's load by the scenes on air and on preview only */
export interface GpuParts {
  air: number;
  preview: number;
}

/** ui_state::health */
export interface Health {
  /** dropped frames in the last minute */
  dropped: number;
  /** dropped frames per second, the last 60 seconds */
  recent: number[];
  lastDrop: number | null;
  cause: string | null;
  smooth: boolean;
  unevenHz: number | null;
  paceMs: number;
  /** what a frame's time leaves (0..1) */
  headroom: number | null;
  /** what limits it: "GPU", "CPU", … */
  limit: string | null;
  load: Load | null;
}
export interface Load {
  patch: number;
  patchWork: number;
  mixer: number;
  gpu: number | null;
}

/** ui_state::timing: a second of an ME's frames */
export interface Timing {
  fps: number;
  late: number;
  worstMs: number;
  periodMs: number;
  work: number;
  worstWork: number;
  gpu: number | null;
  stages: { name: string; idle: boolean; mean: number; worst: number; gpu: number | null }[];
}

/** ui_state::controller: the APC */
export interface Controller {
  /** the device's name; null: none connected */
  device: string | null;
  me: string;
  /** 1-based */
  bank: number;
  sel: string | null;
  /** faders 1..9 (the last one the ME's brightness); null: a fader with nothing on it */
  faders: (ControllerFader | null)[];
}
export interface ControllerFader {
  label: string;
  value: number;
  /** where the hardware fader is */
  hw: number | null;
  /** it has picked up the value */
  caught: boolean;
}

/** laterna_core::beat::Beat::to_json: tempo, sound input and its settings */
export interface BeatPage {
  bpm: number | null;
  beat: number | null;
  auto: boolean;
  confidence: number;
  /** bass, mid, high, all (0..1) */
  levels: number[];
  devices: { name: string; channels: number }[];
  error: string | null;
  silent: boolean;
  input: string;
  channels: string;
  attack: number;
  release: number;
}

// ---- Operate's messages (parse::message; the socket, or POST /api/message) ----------------------------------------

/** parse::act: what Operate's buttons and keys do */
export interface Act {
  action: string;
  me: number;
  id?: string;
  key?: number;
  value?: number;
}

/** parse::beat */
export type BeatMessage =
  | { tap: true }
  | { resync: true }
  | { scale: number }
  | { bpm: number }
  | { auto: boolean }
  | { look: true }
  | { input: string; channels: string }
  | { channels: string }
  | { attack: number }
  | { release: number };

/** parse::message */
export type Message =
  | { act: Act }
  | { layout: Layout }
  | { param: { id: string; name: string; value: ParamValue } }
  | { hue: { id: string; name: string; pos: number } }
  | { anim: { id: string; name: string; anim: Follow | null } }
  | { preset: { id: string; slot: number; op: "store" | "recall" } }
  | { reset: string }
  | { randomize: string }
  | { beat: BeatMessage }
  | { sel: string | null }
  | { bank: { me: string; n: number } };

/** what comes back for a message that made no command */
export interface Answer {
  ok: boolean;
  error?: string;
}

// ---- Setup: ui_state::outputs (GET /api/outputs) ------------------------------------------------------------------

/** ui_state::outputs */
export interface Outputs {
  mes: SetupMe[];
  routes: Route[];
  /** per ME: its output window; null: started without windows */
  windows: Record<string, OutputWindow> | null;
  displays: string[] | null;
  fps: number;
  /** the MEs as show.json has them; null: no show.json */
  show: { mes: ShowMe[] } | null;
  /** this run of the process (changes when the MEs start again) */
  run: number;
  down: DownOutput[];
  devices: Device[];
  /** the DeckLink wizard is there */
  setup: { running: boolean } | null;
  syphon: boolean;
  saves: boolean;
}

export interface SetupMe {
  name: string;
  size: [number, number];
  keys: number;
}

/** an ME in show.json */
export interface ShowMe {
  name: string;
  keys?: number | null;
  fps?: number | null;
}

/** laterna_core::route::Route::to_json, with the page's "on" and "display" of a window */
export interface Route {
  window?: true;
  /** "<device>:<mode>:<signal>[:psf]" */
  decklink?: string;
  syphon?: string;
  png?: string;
  frames?: number;
  me: string;
  feed: string;
  ftb: boolean;
  trim?: number;
  on?: boolean;
  display?: number | null;
}

export interface OutputWindow {
  open: boolean;
  /** the ME has an output window */
  has: boolean;
  display: number | null;
}

export interface DownOutput {
  output: Route;
  error: string;
}

/** a DeckLink device */
export interface Device {
  id: string;
  name: string;
  modes: string[];
}

/** POST /api/outputs (parse::routing): a routing, or {retry: true} */
export type RoutingRequest = { routes: Route[]; fps?: number; trim?: boolean } | { retry: true };

/** what POST /api/outputs answers */
export interface RoutingAnswer {
  ok: boolean;
  error?: string;
  saved?: boolean;
  /** applied in part */
  partly?: boolean;
}

/** POST /api/identify (parse::identify) */
export interface IdentifyRequest {
  outputs: { output: Route; lines: [string, string]; flash: boolean }[];
}

/** an ME as POST /api/mes takes it */
export interface MeSettings {
  /** its name before (null: a new one) */
  was: string | null;
  name: string;
  width: number | null;
  height: number | null;
  keys: number | null;
  fps: number | null;
}

// ---- Setup: the DeckLink wizard (GET|POST /api/setup; laterna_core::switcher::setup, laterna_io_decklink::wizard) -

export interface WizardState {
  running: boolean;
  /** the question's number, to answer it */
  n: number;
  question: WizardQuestion | WizardResultQuestion | null;
  ended: { ok: boolean; text: string } | null;
  error?: string;
}

export interface WizardQuestion {
  result?: undefined;
  step: string;
  text: string[];
  notes: string[];
  pic: CardPicture | null;
  prompt: string;
  items: { label: string; hint: string; disabled: string | null }[];
  initial: number;
  /** ←/→ move between connectors */
  arrows: boolean;
}

export interface WizardResultQuestion {
  result: WizardResult;
}

/** the cabling and what the new outputs are */
export interface WizardResult {
  mode: string;
  /** "fill", "synced", … */
  goal: string;
  checked: boolean;
  cables: CardPicture;
  lines: string[];
  replaces: string[];
  simulated: boolean;
}

/** a card's connectors as a picture */
export interface CardPicture {
  labels: string[];
  below: string[];
  clock: boolean;
  /** the connector asked about */
  current: number | null;
}

/** POST /api/setup (parse::setup_request) */
export type WizardRequest =
  | { start: true; simulate: boolean }
  | { cancel: true }
  | { n: number; answer: { pick: number } | { go: "left" | "right" } | { me: string; feed: string } };
