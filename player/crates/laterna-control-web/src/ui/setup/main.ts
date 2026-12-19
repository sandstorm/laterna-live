// Setup: the routing of MEs and feeds to outputs, the MEs, the DeckLink wizard.
import { byId } from "../common.ts";
import { load, refreshDown, setFps, undoLast } from "./state.ts";
import { drawWires } from "./board.ts";
import "./identify.ts";
import "./wizard.ts";

const fps = byId<HTMLSelectElement>("fps");
fps.onchange = () => setFps(Number(fps.value));
byId("undo").onclick = undoLast;
setInterval(() => refreshDown(), 2000);
window.addEventListener("resize", () => requestAnimationFrame(drawWires));
load();
