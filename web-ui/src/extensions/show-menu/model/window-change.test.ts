import { describe, expect, it } from "vitest";
import type { Me, UiState } from "../../../generated/index.ts";
import { testMe, testState } from "../../../testing/testing.ts";
import { toggleFullScreen, toggleWindow } from "./window-change.ts";

function withMe(more: Partial<Me>): UiState {
  const state = testState();
  return { ...state, live: { ...state.live, mes: [testMe("STAGE", more)] } };
}

describe("the output window keys", () => {
  it("ask before an open window of an ME on air closes or changes", () => {
    const close = toggleWindow(withMe({ windowOpen: true }));
    expect(close.command).toEqual({ do: "showWindow", me: 0, open: false });
    expect(close.interruption?.onAir).toEqual(["STAGE"]);
    expect(toggleFullScreen(withMe({ windowOpen: true, windowFullScreen: true })).interruption?.onAir).toEqual(["STAGE"]);
  });

  it("do not ask when nothing seen goes away", () => {
    expect(toggleWindow(withMe({ windowOpen: false })).interruption).toBeNull();
    expect(toggleFullScreen(withMe({ windowOpen: false })).interruption).toBeNull();
    expect(toggleWindow(withMe({ windowOpen: true, program: null })).interruption).toBeNull();
    expect(toggleWindow(withMe({ windowOpen: true, fadeToBlack: { on: true } } as Partial<Me>)).interruption).toBeNull();
  });
});
