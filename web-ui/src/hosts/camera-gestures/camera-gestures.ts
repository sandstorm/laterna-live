import { Disposable } from "../../core/disposable/disposable.ts";

/** What a hand does on a surface that moves a camera, in parts of the surface's height (dx right, dy up). */
export interface CameraHand {
  /** A pointer went down (the first of a gesture), `at` from the surface's middle (parts of its height, y up). */
  begin(at: { x: number; y: number }): void;
  /** One finger or the mouse moved. `shift`: Shift held (pan), `alt`: Alt held. */
  drag(move: { dx: number; dy: number; shift: boolean; alt: boolean }): void;
  /** Two fingers moved: their middle by dx, dy, and spread apart by `spread` (2: twice as far apart). */
  twoFingers(move: { dx: number; dy: number; spread: number }): void;
  /** The wheel or a trackpad's pinch: `steps` towards the user (positive: back / out). */
  wheel(steps: number): void;
  /** The last pointer is let go. */
  end(): void;
}

/** A wheel delta of this many pixels is one step. */
const WHEEL_PX = 100;

/** Follows mice and fingers on `surface` as camera moves (orbit, pan, dolly or fly; the hand decides). */
export function cameraGestures(surface: HTMLElement, hand: CameraHand): Disposable {
  const pointers = new Map<number, { x: number; y: number }>();
  const listening = new AbortController();
  const { signal } = listening;
  const size = () => surface.getBoundingClientRect().height || 1;
  const middle = () => {
    const all = [...pointers.values()];
    const x = all.reduce((sum, p) => sum + p.x, 0) / all.length;
    const y = all.reduce((sum, p) => sum + p.y, 0) / all.length;
    const spread = all.length > 1 ? Math.hypot(all[0].x - all[1].x, all[0].y - all[1].y) : 0;
    return { x, y, spread };
  };
  const from = (event: MouseEvent) => {
    const box = surface.getBoundingClientRect();
    const h = box.height || 1;
    return { x: (event.clientX - box.left - box.width / 2) / h, y: -(event.clientY - box.top - box.height / 2) / h };
  };
  surface.addEventListener("pointerdown", (event) => {
    if (!pointers.size) hand.begin(from(event));
    surface.setPointerCapture(event.pointerId);
    pointers.set(event.pointerId, { x: event.clientX, y: event.clientY });
    event.preventDefault();
  }, { signal });
  surface.addEventListener("pointermove", (event) => {
    const was = pointers.get(event.pointerId);
    if (!was) return;
    const before = middle();
    pointers.set(event.pointerId, { x: event.clientX, y: event.clientY });
    const after = middle();
    const h = size();
    if (pointers.size === 1) hand.drag({ dx: (event.clientX - was.x) / h, dy: -(event.clientY - was.y) / h, shift: event.shiftKey, alt: event.altKey });
    else hand.twoFingers({ dx: (after.x - before.x) / h, dy: -(after.y - before.y) / h, spread: before.spread > 0 ? after.spread / before.spread : 1 });
  }, { signal });
  const up = (event: PointerEvent) => {
    if (!pointers.delete(event.pointerId)) return;
    if (!pointers.size) hand.end();
  };
  surface.addEventListener("pointerup", up, { signal });
  surface.addEventListener("pointercancel", up, { signal });
  surface.addEventListener("wheel", (event) => {
    event.preventDefault();
    hand.begin(from(event));
    // (a trackpad's pinch comes as a wheel with Ctrl, in finer steps)
    hand.wheel((event.deltaY / WHEEL_PX) * (event.ctrlKey ? 4 : 1));
    hand.end();
  }, { signal, passive: false });
  surface.style.touchAction = "none";
  return new Disposable(() => listening.abort());
}
