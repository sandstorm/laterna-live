import type { UploadReply } from "../../generated/index.ts";
import type { ParamOf } from "../../core/params/params.ts";
import type { Control, ControlTarget } from "../../hosts/controls/controls.ts";
import { html } from "../../hosts/dom/dom.ts";
import "./images.css";

/** The images of the scene's folder and the show's as thumbnails; an upload goes to the show's images/ and is chosen. */
export function imageControl(param: ParamOf<"image">, target: ControlTarget, { extras, onError }: { extras: readonly HTMLElement[]; onError: (message: string) => void }): Control {
  const text = html`<span class="control__value"></span>`;
  const { scene } = target;
  const choose = (choice: string) => {
    if (target.isMoved(param)) return;
    show(choice);
    target.set(param, choice);
  };
  const thumbnails = (scene.images ?? []).map((choice) => ({ choice, button: thumbnail(scene.id, choice, () => choose(choice)) }));
  const show = (chosen: unknown) => {
    text.textContent = shortName(String(chosen ?? ""));
    for (const { choice, button } of thumbnails) button.classList.toggle("image-choice--chosen", choice === chosen);
  };
  const element = html`<div class="control control--wide image-control" data-param=${param.name}>
    <div class="control__head"><b class="control__name">${param.label}</b>${text}${extras}</div>
    <div class="image-control__choices">${thumbnails.map(({ button }) => button)}${uploadButton(choose, onError)}</div>
  </div>`;
  return { element, param, fader: null, sync: () => show(target.valueOf(param)) };
}

function thumbnail(scene: string, choice: string, choose: () => void): HTMLElement {
  const address = `/api/image?id=${encodeURIComponent(scene)}&f=${encodeURIComponent(choice)}`;
  return html`<button class="image-choice" title=${choice} onclick=${choose}>
    <img class="image-choice__picture" loading="lazy" src=${address}><span class="image-choice__name">${shortName(choice)}</span>
  </button>`;
}

/** A file picked is uploaded, then chosen. */
function uploadButton(choose: (choice: string) => void, onError: (message: string) => void): HTMLElement {
  const label = html`<span>＋ upload</span>`;
  const picked = async (event: Event) => {
    const input = event.target as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    label.textContent = "uploading…";
    try {
      choose(await upload(file));
    } catch (error) {
      onError(`upload: ${error instanceof Error ? error.message : error}`);
    }
    label.textContent = "＋ upload";
    input.value = "";
  };
  return html`<label class="image-choice image-choice--upload">${label}<input type="file" accept="image/png,image/jpeg,image/webp" onchange=${picked} hidden></label>`;
}

/** Uploads an image into the show's images/; its choice. */
async function upload(file: File): Promise<string> {
  const response = await fetch(`/api/upload?name=${encodeURIComponent(file.name)}`, { method: "POST", body: file });
  const reply = (await response.json()) as UploadReply;
  if (!reply.ok || reply.value == null) throw new Error(reply.error ?? "the show did not take it");
  return reply.value;
}

/** An image's name without the show's folder. */
function shortName(choice: string): string {
  return choice.replace(/^show:images\//, "");
}
