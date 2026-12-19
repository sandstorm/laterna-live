// An image control in the SEL strip: the scene's and the show's images as thumbnails, and an upload.
import { byId, html } from "../common.ts";
import type { Scene, UploadReply } from "../generated/index.ts";
import { asControl, type Control, type ParamOf, type Send } from "./controls.ts";

/** Uploads an image into the show's images/; its choice, or the error in the hint. */
async function upload(file: File): Promise<string | null> {
  try {
    const response = await fetch(`/api/upload?name=${encodeURIComponent(file.name)}`, { method: "POST", body: file });
    const answer = (await response.json()) as UploadReply;
    if (answer.ok) return answer.value ?? null;
    byId("hint").textContent = answer.error ?? "";
  } catch (error) {
    byId("hint").textContent = "upload: " + error;
  }
  return null;
}

/** an image's name without the show's folder */
const shortName = (choice: string) => choice.replace(/^show:images\//, "");

/** Images: the scene folder's images and the show's (images/), as thumbnails; an upload goes to the show's
 *  images/. */
export function imageControl(scene: Scene, param: ParamOf<"image">, send: Send): Control {
  const thumbnail = (choice: string) => `/api/image?id=${encodeURIComponent(scene.id)}&f=${encodeURIComponent(choice)}`;
  /** an image chosen: shown and sent */
  const choose = (choice: string) => {
    control.sync(choice);
    send(choice);
  };
  const buttons = (scene.images ?? []).map(
    (choice) =>
      html`<button title=${choice} data-choice=${choice} onclick=${() => choose(choice)}><img loading="lazy" src=${thumbnail(choice)}><span>${shortName(choice)}</span></button>`,
  );
  /** a file picked: uploaded, then chosen */
  const picked = async (ev: Event) => {
    const file = ev.target as HTMLInputElement;
    const chosen = file.files?.[0];
    if (!chosen) return;
    picker.firstChild!.textContent = "uploading…";
    const uploaded = await upload(chosen);
    if (uploaded !== null) choose(uploaded);
    picker.firstChild!.textContent = "＋ upload";
    file.value = "";
  };
  const picker = html`<label>＋ upload<input type="file" accept="image/png,image/jpeg,image/webp" onchange=${picked}></label>`;
  const valueText = html`<span></span>`;
  const box = html`<div class="ctrl wide other image" data-name=${param.name}>
    <div class="cl"><b>${param.label}</b>${valueText}</div>
    <div class="imgs">${buttons}${picker}</div>
  </div>`;
  const control = asControl(box, (value) => {
    valueText.textContent = shortName(String(value ?? ""));
    for (const b of buttons) b.classList.toggle("on", b.dataset.choice === value);
  });
  return control;
}
