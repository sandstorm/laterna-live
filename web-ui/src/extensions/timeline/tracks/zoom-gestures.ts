/** What is zoomed: its scale now, and another one with the place `x` (px from the left edge) staying where it is. */
export interface Zoomed {
  scale(): number;
  zoomTo(scale: number, x: number): void;
}

/** Safari's event for two fingers on a trackpad; other browsers send a wheel with Ctrl. */
interface GestureEvent extends UIEvent {
  readonly scale: number;
  readonly clientX: number;
}

/**
 * Two fingers apart and together zoom `box`, on the glass and on a trackpad; so does the wheel with Ctrl or Cmd, and over what
 * `ruler` selects without them: two fingers up and down there.
 */
export function followZoomGestures(box: HTMLElement, ruler: string, zoomed: Zoomed): void {
  followWheel(box, ruler, zoomed);
  followTouches(box, zoomed);
  followTrackpad(box, zoomed);
}

const inBox = (box: HTMLElement, clientX: number) => clientX - box.getBoundingClientRect().left;

function followWheel(box: HTMLElement, ruler: string, { scale, zoomTo }: Zoomed): void {
  const onWheel = (event: WheelEvent) => {
    const isUpOrDown = Math.abs(event.deltaY) > Math.abs(event.deltaX);
    const isOnRuler = isUpOrDown && !!(event.target as Element).closest(ruler);
    if (!event.ctrlKey && !event.metaKey && !isOnRuler) return;
    event.preventDefault();
    zoomTo(scale() * Math.exp(-event.deltaY * 0.01), inBox(box, event.clientX));
  };
  box.addEventListener("wheel", onWheel, { passive: false });
}

/** (Listens on what the fingers are on: zooming draws it anew, and its events no longer pass `box` then.) */
function followTouches(box: HTMLElement, { scale, zoomTo }: Zoomed): void {
  let pinching: AbortController | null = null;
  const end = () => {
    pinching?.abort();
    pinching = null;
    box.style.overflowX = "";
  };
  const onStart = ({ touches }: TouchEvent) => {
    end();
    if (touches.length !== 2) return;
    pinching = new AbortController();
    const { signal } = pinching;
    const from = { apart: Math.max(1, apart(touches)), scale: scale() };
    const onMove = (event: TouchEvent) => {
      if (event.touches.length !== 2) return;
      if (event.cancelable) event.preventDefault();
      const [a, b] = event.touches;
      zoomTo((from.scale * apart(event.touches)) / from.apart, inBox(box, (a.clientX + b.clientX) / 2));
    };
    // (a scroll the first finger began would go on)
    box.style.overflowX = "hidden";
    for (const { target } of touches) {
      target.addEventListener("touchmove", onMove as EventListener, { passive: false, signal });
      target.addEventListener("touchend", end, { signal });
      target.addEventListener("touchcancel", end, { signal });
    }
  };
  box.addEventListener("touchstart", onStart, { passive: true });
}

function followTrackpad(box: HTMLElement, { scale, zoomTo }: Zoomed): void {
  let from = 1;
  // (an iPad sends these beside the touches: there they are only kept from zooming the page)
  const hasTouches = "ontouchstart" in window;
  const onGesture = (event: Event) => {
    event.preventDefault();
    if (hasTouches) return;
    const { type, scale: factor, clientX } = event as GestureEvent;
    if (type === "gesturestart") from = scale();
    else zoomTo(from * factor, inBox(box, clientX));
  };
  box.addEventListener("gesturestart", onGesture);
  box.addEventListener("gesturechange", onGesture);
}

function apart([a, b]: TouchList): number {
  return Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY);
}
