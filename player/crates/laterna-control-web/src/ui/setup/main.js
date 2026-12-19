// Setup: the routing of MEs and feeds to outputs, the MEs, the DeckLink wizard.
import { $ } from "../common.js";
import { load, refreshDown, setFps, undoLast } from "./state.js";
import { drawWires } from "./board.js";
import "./identify.js";
import "./wizard.js";

$("fps").onchange = () => setFps(+$("fps").value);
$("undo").onclick = undoLast;
setInterval(refreshDown, 2000);
window.addEventListener("resize", () => requestAnimationFrame(drawWires));
load();
