import { html } from "../../../hosts/dom/dom.ts";
import "./dialog.css";

/** Opens a dialog over the page, in `host`; it goes from there when it is closed. */
export function openDialog(host: HTMLElement, content: Node, name = ""): HTMLDialogElement {
  const dialog = html<HTMLDialogElement>`<dialog class=${`dialog ${name}`.trim()}>${content}</dialog>`;
  dialog.addEventListener("close", () => dialog.remove());
  host.append(dialog);
  dialog.showModal();
  return dialog;
}
