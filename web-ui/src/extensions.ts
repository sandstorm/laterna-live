import { alarms } from "./extensions/alarms/alarms.ts";
import { animations } from "./extensions/animations/animations.ts";
import { apc } from "./extensions/apc/apc.ts";
import { arrange } from "./extensions/arrange/arrange.ts";
import { automix } from "./extensions/automix/automix.ts";
import { awake } from "./extensions/awake/awake.ts";
import { beat } from "./extensions/beat/beat.ts";
import { brightness } from "./extensions/brightness/brightness.ts";
import { colors } from "./extensions/colors/colors.ts";
import { delayMeasure } from "./extensions/delay-measure/delay-measure.ts";
import { grid } from "./extensions/grid/grid.ts";
import { health } from "./extensions/health/health.ts";
import { help } from "./extensions/help/help.ts";
import { images } from "./extensions/images/images.ts";
import { mes } from "./extensions/mes/mes.ts";
import { musicPlayer } from "./extensions/music-player/music-player.ts";
import { pinning } from "./extensions/pinning/pinning.ts";
import { renders } from "./extensions/renders/renders.ts";
import { routing } from "./extensions/routing/routing.ts";
import { sceneStrip } from "./extensions/scene-strip/scene-strip.ts";
import { setupMode } from "./extensions/setup-mode/setup-mode.ts";
import { showMenu } from "./extensions/show-menu/show-menu.ts";
import { showSetup } from "./extensions/show-setup/show-setup.ts";
import { speedEditor } from "./extensions/speed-editor/speed-editor.ts";
import { soundOutputs } from "./extensions/sound-outputs/sound-outputs.ts";
import { timeline } from "./extensions/timeline/timeline.ts";
import { transition } from "./extensions/transition/transition.ts";
import type { Extension } from "./hosts/extension-host/extension-host.ts";

/** What the page is made of. */
export const extensions: readonly Extension[] = [
  grid,
  sceneStrip,
  animations,
  pinning,
  colors,
  images,
  mes,
  musicPlayer,
  beat,
  transition,
  automix,
  brightness,
  alarms,
  showMenu,
  help,
  apc,
  health,
  awake,
  arrange,
  timeline,
  speedEditor,
  routing,
  showSetup,
  renders,
  soundOutputs,
  delayMeasure,
  setupMode,
];
