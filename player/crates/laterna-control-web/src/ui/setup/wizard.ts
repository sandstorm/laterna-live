// The DeckLink wizard: one question at a time (which connector is which, format, fill + key), run by the show; any
// device that has Setup open shows it.
import { byId, html, getJson, postJson } from "../common.ts";
import type { CardPicture, WizardRequest, WizardResult, WizardScreen, WizardState } from "../generated/index.ts";
import { feedsOf } from "./model.ts";
import { setup, info, title, load } from "./state.ts";

/** /setup?simulate: a made-up card */
const simulate = new URLSearchParams(location.search).has("simulate");
/** asks what to show twice a second while the wizard runs */
let lookAgain: ReturnType<typeof setInterval> | undefined;
/** what the dialog shows (the question's number): drawn again only when it changes, so that a tap does not lose its
 *  button and a list keeps its place */
let shown = "";

const dialog = () => byId<HTMLDialogElement>("setup");

/** Asks the show (or tells it an answer) and shows what it says. */
async function askWizard(request?: WizardRequest): Promise<WizardState | undefined> {
  try {
    const state = request ? await postJson<WizardState>("/api/setup", request) : await getJson<WizardState>("/api/setup");
    renderWizard(state);
    return state;
  } catch {
    byId("msg").textContent = "switcher not reachable";
    return undefined;
  }
}

/** The wizard's first page: what it does, which outputs go off air meanwhile; start or cancel. */
export function openWizard(): void {
  const cards = setup.applied.filter((r) => r.decklink !== undefined);
  const offAir = cards.length > 0 && !simulate;
  shown = "";
  const start = async () => {
    const state = await askWizard({ start: true, simulate });
    if (state && !state.error) showWizard();
  };
  const offAirList = cards.map((r) => `${title(r)[1]} (${r.me})`).join(", ");
  dialog().replaceChildren(html`<h3>DeckLink setup</h3>`,
    html`<p>Every connector of the card shows a test picture with its name. You say what each monitor shows, then choose the format and what should come out.</p>`,
    ...(simulate ? [html`<p class="warn">A simulated card: nothing of the show changes.</p>`] : []),
    ...(offAir ? [html`<p class="warn">Off air until it ends: ${offAirList}. If you cancel, they come back as they are now.</p>`] : []),
    html`<div class="btns">
      <button onclick=${() => dialog().close()}>cancel</button>
      <button class="go" onclick=${start}>${offAir ? "take them off air and start" : "start"}</button>
    </div>`);
  dialog().showModal();
}

/** The wizard runs (perhaps started on another device): shows it, and tells the show that someone is there. */
export function showWizard(): void {
  if (!dialog().open) dialog().showModal();
  if (!lookAgain) lookAgain = setInterval(() => askWizard(), 500);
  askWizard();
}

function closeWizard(): void {
  clearInterval(lookAgain);
  lookAgain = undefined;
  shown = "";
  dialog().close();
  load();
}
// Esc must not hide a running wizard
dialog().addEventListener("cancel", (ev) => {
  if (lookAgain) ev.preventDefault();
});

/** A card's connectors: each with its label and what it shows below; the one asked about marked. */
function cardPicture(picture: CardPicture): HTMLElement {
  const plug = (label: string, below: string, cls: string) =>
    html`<div class=${cls || null}><i class="plug" style="display: block;"></i><b>${label}</b><span>${below}</span></div>`;
  return html`<div class="card">
    ${picture.labels.map((label, k) => plug(label, picture.below[k] || "", picture.current === k ? "now" : ""))}
    ${picture.clock ? plug("clock", "", "clock") : null}
  </div>`;
}

/** Draws what the wizard says: a question, the result, its end. */
function renderWizard(state: WizardState): void {
  if (!dialog().open) return;
  if (state.error) {
    dialog().append(html`<p class="warn">${state.error}</p>`);
    return;
  }
  const key = JSON.stringify([state.running, state.question ? state.n : null, state.ended]);
  if (key === shown) return;
  shown = key;
  const cancel = html<HTMLButtonElement>`<button>cancel</button>`;
  cancel.onclick = () => {
    cancel.disabled = true;
    askWizard({ cancel: true });
  };
  if (!state.running) {
    const ok = !!state.ended?.ok;
    dialog().replaceChildren(html`<h3>${ok ? "Done" : "DeckLink setup ended"}</h3>`,
      html`<p class=${ok ? null : "warn"}>${state.ended?.text ?? ""}</p>`,
      html`<div class="btns"><button onclick=${closeWizard}>close</button></div>`);
    return;
  }
  const question = state.question;
  if (!question) {
    dialog().replaceChildren(html`<h3>One moment…</h3>`, html`<div class="btns">${cancel}</div>`);
    return;
  }
  const answer = (a: { pick: number } | { go: "left" | "right" } | { me: string; feed: string }) => {
    for (const b of dialog().querySelectorAll("button")) b.disabled = true;
    askWizard({ n: state.n, answer: a });
  };
  if ("result" in question) renderResult(question.result, answer, cancel);
  else renderQuestion(question, answer, cancel);
}

/** A question: what it is about, the connectors, the choices (the likely one marked), ←/→ between connectors. */
function renderQuestion(q: WizardScreen, answer: (a: { pick: number } | { go: "left" | "right" }) => void, cancel: HTMLButtonElement): void {
  const choices = html`<div class="choices">
    ${q.items.map((item, k) => {
      const why = item.disabled ?? (item.hint || null);
      return html`<button class=${k === q.initial ? "likely" : null} disabled=${!!item.disabled} onclick=${() => answer({ pick: k })}>
        ${item.label}${why ? html`<small>${why}</small>` : null}
      </button>`;
    })}
  </div>`;
  const arrows = q.arrows
    ? [html`<button onclick=${() => answer({ go: "left" })}>← connector</button>`, html`<button onclick=${() => answer({ go: "right" })}>connector →</button>`]
    : [];
  dialog().replaceChildren(html`<div class="step">${q.step}</div>`,
    ...q.text.filter(Boolean).map((t) => html`<p>${t}</p>`),
    ...q.notes.map((t) => html`<p class="warn">${t}</p>`),
    ...(q.pic ? [cardPicture(q.pic)] : []),
    html`<h3>${q.prompt}</h3>`,
    choices,
    html`<div class="btns">${arrows}${cancel}</div>`);
  // the likely one in sight (not scrollIntoView: it would move the page too)
  const likely = choices.children[q.initial] as HTMLElement | undefined;
  if (likely) choices.scrollTop = likely.offsetTop - choices.offsetTop - 60;
}

/** The cabling, and what the new outputs show (an ME and its feed). */
function renderResult(r: WizardResult, answer: (a: { me: string; feed: string }) => void, cancel: HTMLButtonElement): void {
  const meMenu = html<HTMLSelectElement>`<select>${info().mes.map((m) => html`<option value=${m.name}>${m.name}</option>`)}</select>`;
  const feedMenu = html<HTMLSelectElement>`<select></select>`;
  const fit = html`<p class="warn"></p>`;
  /** the feeds of the ME chosen (the one chosen before stays if it has it), and whether the mode fits it */
  const followMe = () => {
    const me = info().mes.find((m) => m.name === meMenu.value)!;
    const before = feedMenu.value || (r.goal === "fill" ? "program" : "keys");
    feedMenu.replaceChildren(...feedsOf(me.keys ?? 2).map((f) => html`<option value=${f.id} selected=${f.id === before}>${f.label}: ${f.desc}</option>`));
    fit.textContent = new RegExp(`^${me.size[1]}[pi]`).test(r.mode) ? "" : `${me.name} is ${me.size[0]}×${me.size[1]}: ${r.mode} may not fit`;
  };
  meMenu.onchange = followMe;
  followMe();
  dialog().replaceChildren(html`<div class="step">Your cables</div>`, html`<h3>${r.mode}</h3>`, cardPicture(r.cables),
    ...r.lines.map((line) => html`<p>${line}</p>`),
    ...(r.checked ? [] : [html`<p class="warn">The connectors are the expected ones, not checked with the test picture.</p>`]),
    ...(r.goal !== "fill" ? [html`<p>Set the keyer or mixer to premultiplied (“shaped”) fill.</p>`] : []),
    html`<div class="where">The new outputs show${meMenu}${feedMenu}</div>`,
    fit,
    ...(r.replaces.length && !r.simulated ? [html`<p class="warn">Goes from the show: ${r.replaces.join(", ")}</p>`] : []),
    html`<div class="btns">
      ${cancel}
      <button class="go" onclick=${() => answer({ me: meMenu.value, feed: feedMenu.value })}>${r.simulated ? "finish" : "put on air"}</button>
    </div>`);
}
