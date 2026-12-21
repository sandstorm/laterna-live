/** What an ME sends out (laterna_core::route::Feed). */
export interface FeedInfo {
  readonly id: string;
  readonly label: string;
  readonly description: string;
  /** the layers its pictogram shows */
  readonly layers: readonly Layer[];
}

/** The background, and two DSKs. */
export type Layer = "background" | "key1" | "key2";

const MOST_DSKS = 8;

/** An ME's feeds: program, clean, one per DSK, all DSKs. */
export function feedsOf(dsks: number): FeedInfo[] {
  const dskFeeds = Array.from({ length: dsks }, (_, k): FeedInfo => ({
    id: `dsk${k + 1}`,
    label: `DSK ${k + 1}`,
    description: `DSK ${k + 1} alone, on transparent`,
    layers: [k % 2 ? "key2" : "key1"],
  }));
  return [
    { id: "program", label: "PROGRAM", description: "everything on air", layers: ["background", "key1", "key2"] },
    { id: "clean", label: "CLEAN", description: "without the DSKs", layers: ["background"] },
    ...dskFeeds,
    { id: "dsks", label: "DSKS", description: dsks === 2 ? "both DSKs, on transparent" : "all DSKs, on transparent", layers: ["key1", "key2"] },
  ];
}

export function feedLabel(feed: string): string {
  return feedsOf(MOST_DSKS).find(({ id }) => id === feed)?.label ?? feed;
}
