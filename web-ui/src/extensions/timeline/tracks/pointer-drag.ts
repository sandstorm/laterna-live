/** A pointer that moved less (px) is a click. */
const CLICK_PX = 4;

/** What a drag does. */
export interface PointerDrag {
  move(event: PointerEvent): void;
  /** The pointer is let go. `isDrag` false: it was a click; `isKept` false: the system took the pointer away, or a second finger
   *  came to zoom. */
  done(end: { isDrag: boolean; isKept: boolean }): void;
}

/** Follows the pointer from `down` until it is let go. `holder` keeps it meanwhile: what was pressed is drawn anew, and the finger
 *  must not lose the drag. */
export function followPointer(down: PointerEvent, holder: HTMLElement, drag: PointerDrag): void {
  let isDrag = false;
  const listening = new AbortController();
  const onMove = (event: PointerEvent) => {
    if (event.pointerId !== down.pointerId) return;
    if (!isDrag) {
      if (Math.hypot(event.clientX - down.clientX, event.clientY - down.clientY) < CLICK_PX) return;
      isDrag = true;
      if (event.isTrusted) holder.setPointerCapture(event.pointerId);
    }
    drag.move(event);
  };
  const onEnd = (event: PointerEvent) => {
    if (event.pointerId !== down.pointerId) return;
    listening.abort();
    drag.done({ isDrag, isKept: event.type === "pointerup" });
  };
  const onSecondFinger = (event: PointerEvent) => {
    if (event.pointerType !== "touch" || event.pointerId === down.pointerId) return;
    listening.abort();
    drag.done({ isDrag: true, isKept: false });
  };
  const { signal } = listening;
  addEventListener("pointerdown", onSecondFinger, { signal, capture: true });
  addEventListener("pointermove", onMove, { signal });
  addEventListener("pointerup", onEnd, { signal });
  addEventListener("pointercancel", onEnd, { signal });
}
