import { expect, test } from "vitest";
import { html } from "../../../hosts/dom/dom.ts";
import { showRows } from "./kept-rows.ts";

const clip = (id: number, left: number, name = "a") => html`<div class="clip" data-clip=${id} style=${{ left: `${left}px` }}><b>${name}</b></div>`;
const lane = (k: number, ...clips: HTMLElement[]) => html`<div class="tracks__lane" data-lane=${k}>${clips}</div>`;

test("a dragged clip and all others stay the same elements", () => {
  const content = html`<div></div>`;
  showRows(content, [lane(0, clip(1, 0), clip(2, 50)), lane(1)]);
  const [first, second] = content.querySelectorAll<HTMLElement>(".clip");
  const lanes = [...content.children];
  const picture = first.firstChild;
  showRows(content, [lane(0, clip(2, 50), clip(1, 90)), lane(1)]);
  expect([...content.querySelectorAll(".clip")]).toEqual([second, first]);
  expect(first.style.left).toBe("90px");
  expect(first.firstChild).toBe(picture);
  showRows(content, [lane(0, clip(2, 50)), lane(1, clip(1, 90, "b"))]);
  expect(content.children[1].firstChild).toBe(first);
  expect(first.textContent).toBe("b");
  expect([...content.children]).toEqual(lanes);
});

test("what is gone goes, what is new comes", () => {
  const content = html`<div></div>`;
  const line = html`<i></i>`;
  showRows(content, [lane(0, clip(1, 0)), line]);
  showRows(content, [lane(0, clip(3, 10)), html`<div class="value-lane"></div>`, lane(1), line]);
  expect(content.innerHTML).toBe('<div class="tracks__lane" data-lane="0"><div class="clip" data-clip="3" style="left: 10px;"><b>a</b></div></div><div class="value-lane"></div><div class="tracks__lane" data-lane="1"></div><i></i>');
});
