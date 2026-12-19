// An image control in the SEL strip: the scene's and the show's images as thumbnails, and an upload.
import { byId, html } from "../common.ts";
import type { Answer, Scene } from "../types.ts";
import type { Parts } from "./controls.ts";

/** Uploads an image into the show's images/; its choice, or the error in the hint. */
async function upload(file: File): Promise<string | null> {
  try {
    const response = await fetch(`/api/upload?name=${encodeURIComponent(file.name)}`, { method: "POST", body: file });
    const answer = (await response.json()) as Answer & { value?: string };
    if (answer.ok) return answer.value ?? null;
    byId("hint").textContent = answer.error ?? "";
  } catch (error) {
    byId("hint").textContent = "upload: " + error;
  }
  return null;
}

/** Images: the scene folder's images and the show's (images/), as thumbnails; an upload goes to the show's
 *  images/. */
export function imageControl(e: Scene, { box, value, send }: Parts): void {
  box.classList.add("wide");
  const shortName = (choice: string) => choice.replace(/^show:images\//, "");
  const thumbnail = (choice: string) => `/api/image?id=${encodeURIComponent(e.id)}&f=${encodeURIComponent(choice)}`;
  const buttons = (e.images ?? []).map((choice) => {
    const choose = () => {
      box.sync(choice);
      send(choice);
    };
    return html`<button title=${choice} data-choice=${choice} onclick=${choose}><img loading="lazy" src=${thumbnail(choice)}><span>${shortName(choice)}</span></button>`;
  });
  const picker = html<HTMLLabelElement>`<label>＋ upload<input type="file" accept="image/png,image/jpeg,image/webp"></label>`;
  const file = picker.querySelector("input")!;
  file.onchange = async () => {
    const chosen = file.files?.[0];
    if (!chosen) return;
    picker.firstChild!.textContent = "uploading…";
    const uploaded = await upload(chosen);
    if (uploaded !== null) {
      box.sync(uploaded);
      send(uploaded);
    }
    picker.firstChild!.textContent = "＋ upload";
    file.value = "";
  };
  box.append(html`<div class="imgs">${buttons}${picker}</div>`);
  box.sync = (v) => {
    value.textContent = shortName(String(v ?? ""));
    for (const b of buttons) b.classList.toggle("on", b.dataset.choice === v);
  };
}
