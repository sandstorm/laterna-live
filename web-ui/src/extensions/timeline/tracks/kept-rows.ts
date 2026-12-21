/** `content` shows `rows` from now on. The clips, songs and tracks that were there stay the same elements, only what is different on
 *  them changes: while something is dragged this is done with every move, and a clip built anew loses its picture for a moment. */
export function showRows(content: HTMLElement, rows: readonly HTMLElement[]): void {
  const known = new Map<string, HTMLElement>();
  for (const element of content.querySelectorAll<HTMLElement>("[data-clip], [data-song], [data-lane], [data-songs], .tracks__ruler")) known.set(keyOf(element)!, element);
  place(content, rows.map((row) => kept(known, row)));
}

/** What stays the same element; null: it is new each time. */
function keyOf({ dataset, classList }: HTMLElement): string | null {
  if (dataset.clip !== undefined) return `clip ${dataset.clip}`;
  if (dataset.song !== undefined) return `song ${dataset.song}`;
  if (dataset.lane !== undefined) return `lane ${dataset.lane}`;
  if (dataset.songs !== undefined) return "songs";
  return classList.contains("tracks__ruler") ? "ruler" : null;
}

/** The element that is there already, made to look like `next`; `next` itself if there is none. */
function kept(known: ReadonlyMap<string, HTMLElement>, next: HTMLElement): HTMLElement {
  const old = known.get(keyOf(next) ?? "");
  const element = old ?? next;
  if (old && old !== next) for (const { name, value } of next.attributes) if (old.getAttribute(name) !== value) old.setAttribute(name, value);
  const isTrack = next.dataset.lane !== undefined || next.dataset.songs !== undefined;
  if (isTrack) place(element, [...next.children].map((child) => kept(known, child as HTMLElement)));
  else if (element.innerHTML !== next.innerHTML) element.replaceChildren(...next.childNodes);
  return element;
}

/** `parent` has these children; one that is in its place already is not touched. */
function place(parent: HTMLElement, children: readonly Element[]): void {
  const wanted = new Set<Node>(children);
  for (const child of [...parent.childNodes]) if (!wanted.has(child)) child.remove();
  children.forEach((child, k) => {
    if (parent.childNodes[k] !== child) parent.insertBefore(child, parent.childNodes[k] ?? null);
  });
}
