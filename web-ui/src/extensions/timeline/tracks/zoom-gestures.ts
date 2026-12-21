/** What is zoomed: its scale now, and another one with the place `x` (px from the left edge) staying where it is. */
export interface Zoomed {
  scale(): number;
  zoomTo(scale: number, x: number): void;
}

/** The wheel with Ctrl or Cmd (a trackpad's pinch too), and two fingers, zoom `box`. */
export function followZoomGestures(box: HTMLElement, { scale, zoomTo }: Zoomed): void {
  const inBox = (clientX: number) => clientX - box.getBoundingClientRect().left;
  const onWheel = (event: WheelEvent) => {
    if (!event.ctrlKey && !event.metaKey) return;
    event.preventDefault();
    zoomTo(scale() * Math.exp(-event.deltaY * 0.01), inBox(event.clientX));
  };
  let pinch: { apart: number; scale: number } | null = null;
  const onTouch = ({ touches }: TouchEvent) => {
    pinch = touches.length === 2 ? { apart: apart(touches), scale: scale() } : null;
  };
  const onPinch = (event: TouchEvent) => {
    const { touches } = event;
    if (!pinch || touches.length !== 2) return;
    event.preventDefault();
    zoomTo((pinch.scale * apart(touches)) / pinch.apart, inBox((touches[0].clientX + touches[1].clientX) / 2));
  };
  box.addEventListener("wheel", onWheel, { passive: false });
  box.addEventListener("touchstart", onTouch, { passive: true });
  box.addEventListener("touchmove", onPinch, { passive: false });
}

function apart([a, b]: TouchList): number {
  return Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY);
}
