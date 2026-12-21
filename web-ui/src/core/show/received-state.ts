import type { StateParts, UiState } from "../../generated/index.ts";

/**
 * `state` with the parts that came in. `controls` come only for the scenes that changed; those of a scene the show does
 * not have any more go.
 */
export function withParts(state: UiState, parts: StateParts): UiState {
  const next = { ...state, ...withoutMissing(parts) };
  if (!parts.controls && !parts.show) return next;
  const controls = { ...state.controls, ...parts.controls };
  const ids = new Set(next.show.scenes.map((scene) => scene.id));
  return { ...next, controls: Object.fromEntries(Object.entries(controls).filter(([id]) => ids.has(id))) };
}

function withoutMissing(parts: StateParts): Partial<UiState> {
  return Object.fromEntries(Object.entries(parts).filter(([, part]) => part != null));
}
