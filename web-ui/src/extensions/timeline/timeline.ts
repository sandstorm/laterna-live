import type { TimelineContent } from "../../generated/index.ts";
import { Disposable } from "../../core/disposable/disposable.ts";
import { getJson } from "../../hosts/connection/connection.ts";
import type { Extension, ExtensionContext } from "../../hosts/extension-host/extension-host.ts";
import { confirmInterruption } from "../../hosts/dialog/dialog.ts";
import { folderServer } from "../../hosts/linked-folders/linked-folders.ts";
import { fetchPeaks } from "../../hosts/sound-files/sound-files.ts";
import { cutActions } from "./cut-actions.ts";
import { Editor } from "./editor/editor.ts";
import { EditedTimeline } from "./screen/edited-timeline.ts";
import { TimelinesScreen } from "./screen/timelines-screen.ts";
import { StripTransport } from "./transport/strip-transport.ts";

const SCREEN = "timelines";

/**
 * The screen "Timelines": scenes at set times, as in a video editor. A timeline is a scene itself: it goes to PVW from here, and
 * on air on the live screen, whose strip has its transport.
 */
export const timeline: Extension = {
  id: "timeline",
  activate(context) {
    const { show, window, controls, subscriptions } = context;
    const editor = new Editor(show, {
      fetchContent: (scene) => getJson<TimelineContent>(`/api/timeline?scene=${encodeURIComponent(scene)}`),
      fetchPeaks,
      nextFrame: (run) => requestAnimationFrame(run),
      say: (message) => window.showMessage(message),
      ask: (interruption) => confirmInterruption(document.body, interruption),
    });
    const screen = new TimelinesScreen(editor, window, {
      controls,
      server: folderServer,
    });
    const strip = new StripTransport(editor);
    const edited = new EditedTimeline(editor);
    subscriptions.push(screen.sceneView);
    const draw = () => {
      const isShown = window.screen === SCREEN;
      if (isShown) screen.draw();
      edited.follow(isShown ? editor.view.now.scene : null);
    };
    subscriptions.push(
      edited,
      window.registerScreen({ id: SCREEN, title: "Timelines", hint: "scenes at set times: made and played here", order: 20, element: screen.element }),
      controls.registerSceneExtra((scene) => strip.of(scene)),
      show.onDidChange(["show", "controls", "live", "timelines", "sound"], draw),
      editor.onDidChange(draw),
      window.onDidChangeScreen(draw),
      everyFrame(() => (window.screen === SCREEN ? screen.tick() : strip.tick())),
      ...keys(context, editor, screen),
      ...cutActions(context.actions, editor, { isShown: () => window.screen === SCREEN, fitAll: () => screen.fitAll() }),
    );
    addEventListener("resize", draw);
    subscriptions.push(new Disposable(() => removeEventListener("resize", draw)));
    draw();
  },
};

/** The keys on this screen: Space plays, S splits, N snaps, V opens the values, Z fits the selected clip, the arrows go by seconds, T
 *  dissolves at the nearest edit, comma and period make a dissolve shorter and longer, K keys the camera (Shift K: the key goes, [ and ]:
 *  the camera key before, the next); in the 3D view F frames the path and 0 looks through the shot camera, … */
function keys({ window, actions }: ExtensionContext, editor: Editor, screen: TimelinesScreen): Disposable[] {
  const when = () => window.screen === SCREEN && editor.view.now.scene !== null;
  const all: [name: string, keys: { key: string; shift?: boolean; repeats?: boolean }[], act: () => void][] = [
    ["play", [{ key: " " }], () => editor.playOrStop()],
    ["snap", [{ key: "n" }], () => editor.toggleSnaps()],
    ["values", [{ key: "v" }], () => editor.toggleLanes()],
    ["fitSelected", [{ key: "z" }], () => screen.fitSelected()],
    ["split", [{ key: "s" }], () => editor.split()],
    ["delete", [{ key: "delete" }, { key: "backspace" }], () => editor.remove()],
    ["start", [{ key: "home" }], () => editor.seek(0)],
    ["secondBefore", [{ key: "arrowleft", repeats: true }], () => editor.step(-1)],
    ["nextSecond", [{ key: "arrowright", repeats: true }], () => editor.step(1)],
    ["deselect", [{ key: "escape" }], () => editor.deselect()],
    ["undo", [{ key: "mod+z", shift: false, repeats: true }], () => editor.session.undo()],
    ["redo", [{ key: "mod+z", shift: true, repeats: true }], () => editor.session.redo()],
    ["dissolve", [{ key: "t" }], () => editor.transitions.dissolve()],
    ["cut", [], () => editor.transitions.cut()],
    ["smoothCut", [], () => editor.transitions.smoothCut()],
    ["keyCamera", [{ key: "k", shift: false }], () => editor.cameraKeys.key()],
    ["removeCameraKey", [{ key: "k", shift: true }], () => editor.cameraKeys.remove()],
    ["cameraKeyBefore", [{ key: "[" }], () => editor.cameraKeys.go(-1)],
    ["nextCameraKey", [{ key: "]" }], () => editor.cameraKeys.go(1)],
  ];
  const in3d = () => when() && screen.sceneView.isShown;
  const view3d: [name: string, key: string, act: () => void][] = [
    ["frame3d", "f", () => screen.sceneView.frame()],
    ["shotCamera3d", "0", () => screen.sceneView.lookThrough()],
  ];
  const length = [{ key: ",", by: -1 }, { key: ".", by: 1 }].map(({ key, by }) => actions.registerKey({ key, action: "timeline.transitionLength", args: [by], when }));
  return [
    ...all.flatMap(([name, bindings, act]) => {
      const action = `timeline.${name}`;
      return [actions.register(action, act), ...bindings.map((binding) => actions.registerKey({ repeats: false, ...binding, action, when }))];
    }),
    // (by steps: quarter beats when snapping, else frames; the Speed Editor's jog gives several at once)
    actions.register("timeline.transitionLength", (by: number) => editor.transitions.changeLength(by)),
    ...length,
    ...view3d.flatMap(([name, key, act]) => [actions.register(`timeline.${name}`, act), actions.registerKey({ key, action: `timeline.${name}`, when: in3d, repeats: false })]),
  ];
}

/** Calls `run` with every frame. */
function everyFrame(run: () => void): Disposable {
  let frame = 0;
  const tick = () => {
    run();
    frame = requestAnimationFrame(tick);
  };
  tick();
  return new Disposable(() => cancelAnimationFrame(frame));
}
