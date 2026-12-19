// The DeckLink wizard: one question at a time (which connector is which, format, fill + key), run by the show; any
// device that has Setup open shows it.
import { byId, html, fragment, getJson, postJson, morphChildren } from "../common.ts";
import type { CardPicture, SetupMe, WizardAnswer, WizardRequest, WizardResult, WizardScreen, WizardState } from "../generated/index.ts";
import { feedsOf } from "./model.ts";
import { setup, info, load } from "./state.ts";
import { title } from "./words.ts";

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
  const offAirList = cards.map((r) => `${title(r)[1]} (${r.me})`).join(", ");
  shown = "";

  /** Start: the show takes the cards and asks its first question. */
  async function start(): Promise<void> {
    const state = await askWizard({ do: "start", simulate });
    if (state && !state.error) showWizard();
  }

  dialog().replaceChildren(fragment`
    <h3>DeckLink setup</h3>
    <p>Every connector of the card shows a test picture with its name. You say what each monitor shows, then choose the format and what should come out.</p>
    ${simulate ? html`<p class="warn">A simulated card: nothing of the show changes.</p>` : null}
    ${offAir ? html`<p class="warn">Off air until it ends: ${offAirList}. If you cancel, they come back as they are now.</p>` : null}
    <div class="btns">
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

/** Close, once the wizard ended: the routing as it is now. */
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

/** Cancel: the show ends the wizard and puts back what it took off air. */
function cancelWizard(ev: Event): void {
  (ev.currentTarget as HTMLButtonElement).disabled = true;
  askWizard({ do: "cancel" });
}

/** A card's connectors: each with its label and what it shows below; the one asked about marked. */
function cardPicture(picture: CardPicture): HTMLElement {
  const plug = (label: string, below: string, cls: string | null) =>
    html`<div class=${cls}><i class="plug" style="display: block;"></i><b>${label}</b><span>${below}</span></div>`;
  return html`<div class="card">
    ${picture.labels.map((label, k) => plug(label, picture.below[k] || "", picture.current === k ? "now" : null))}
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
  const question = state.question;
  /** Sends the answer to question `n`; the buttons wait for the next question. */
  const answer = (given: WizardAnswer) => {
    for (const button of dialog().querySelectorAll("button")) button.disabled = true;
    askWizard({ do: "answer", n: state.n, answer: given });
  };
  if (!state.running) renderEnd(!!state.ended?.ok, state.ended?.text ?? "");
  else if (!question)
    dialog().replaceChildren(fragment`<h3>One moment…</h3><div class="btns"><button onclick=${cancelWizard}>cancel</button></div>`);
  else if ("result" in question) renderResult(question.result, answer);
  else renderQuestion(question, answer);
}

/** The end: done, or why it ended. */
function renderEnd(ok: boolean, text: string): void {
  dialog().replaceChildren(fragment`
    <h3>${ok ? "Done" : "DeckLink setup ended"}</h3>
    <p class=${ok ? null : "warn"}>${text}</p>
    <div class="btns"><button onclick=${closeWizard}>close</button></div>`);
}

/** A question: what it is about, the connectors, the choices (the likely one marked), ←/→ between connectors. */
function renderQuestion(question: WizardScreen, answer: (given: WizardAnswer) => void): void {
  const choice = (item: WizardScreen["items"][number], k: number) => {
    const why = item.disabled ?? (item.hint || null);
    return html`<button class=${k === question.initial ? "likely" : null} disabled=${!!item.disabled} onclick=${() => answer({ pick: k })}>
      ${item.label}${why ? html`<small>${why}</small>` : null}
    </button>`;
  };
  dialog().replaceChildren(fragment`
    <div class="step">${question.step}</div>
    ${question.text.filter(Boolean).map((text) => html`<p>${text}</p>`)}
    ${question.notes.map((text) => html`<p class="warn">${text}</p>`)}
    ${question.pic ? cardPicture(question.pic) : null}
    <h3>${question.prompt}</h3>
    <div class="choices">${question.items.map(choice)}</div>
    <div class="btns">
      ${question.arrows ? html`<button onclick=${() => answer({ go: "left" })}>← connector</button>` : null}
      ${question.arrows ? html`<button onclick=${() => answer({ go: "right" })}>connector →</button>` : null}
      <button onclick=${cancelWizard}>cancel</button>
    </div>`);
  // the likely one in sight (not scrollIntoView: it would move the page too)
  const choices = dialog().querySelector<HTMLElement>(".choices")!;
  const likely = choices.children[question.initial] as HTMLElement | undefined;
  if (likely) choices.scrollTop = likely.offsetTop - choices.offsetTop - 60;
}

/** The cabling, and what the new outputs show (an ME and its feed): drawn again when another ME is chosen. */
function renderResult(result: WizardResult, answer: (given: WizardAnswer) => void): void {
  let me: SetupMe = info().mes[0];
  let feed = result.goal === "fill" ? "program" : "dsks";

  /** Another ME: its feeds; the feed chosen before stays if it has it. */
  function chooseMe(ev: Event): void {
    me = info().mes.find((m) => m.name === (ev.target as HTMLSelectElement).value)!;
    draw();
  }
  /** Another feed. */
  function chooseFeed(ev: Event): void {
    feed = (ev.target as HTMLSelectElement).value;
  }
  /** Put on air: the outputs with the ME and feed chosen. */
  function finish(): void {
    answer({ me: me.name, feed });
  }

  function draw(): void {
    const feeds = feedsOf(me.dsks ?? 2);
    if (!feeds.some((f) => f.id === feed)) feed = feeds[0].id;
    const fits = new RegExp(`^${me.size[1]}[pi]`).test(result.mode);
    morphChildren(dialog(), fragment`
      <div class="step">Your cables</div>
      <h3>${result.mode}</h3>
      ${cardPicture(result.cables)}
      ${result.lines.map((line) => html`<p>${line}</p>`)}
      ${result.checked ? null : html`<p class="warn">The connectors are the expected ones, not checked with the test picture.</p>`}
      ${result.goal !== "fill" ? html`<p>Set the keyer or mixer to premultiplied (“shaped”) fill.</p>` : null}
      <div class="where">The new outputs show
        <select onchange=${chooseMe}>${info().mes.map((m) => html`<option value=${m.name} selected=${m === me}>${m.name}</option>`)}</select>
        <select onchange=${chooseFeed}>${feeds.map((f) => html`<option value=${f.id} selected=${f.id === feed}>${f.label}: ${f.desc}</option>`)}</select>
      </div>
      <p class="warn">${fits ? "" : `${me.name} is ${me.size[0]}×${me.size[1]}: ${result.mode} may not fit`}</p>
      ${result.replaces.length && !result.simulated ? html`<p class="warn">Goes from the show: ${result.replaces.join(", ")}</p>` : null}
      <div class="btns">
        <button onclick=${cancelWizard}>cancel</button>
        <button class="go" onclick=${finish}>${result.simulated ? "finish" : "put on air"}</button>
      </div>`);
  }
  draw();
}
