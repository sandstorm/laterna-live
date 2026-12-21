import { html } from "../../hosts/dom/dom.ts";

/** The show's last log lines. It stays at its end, unless it was scrolled up. */
export class LogView {
  readonly element = html`<div class="menu-log"></div>`;

  show(lines: readonly string[]): void {
    const text = lines.join("\n");
    if (this.element.textContent === text) return;
    const { scrollTop, clientHeight, scrollHeight } = this.element;
    const wasAtEnd = scrollTop + clientHeight >= scrollHeight - 4;
    this.element.textContent = text;
    if (wasAtEnd) this.scrollToEnd();
  }

  scrollToEnd(): void {
    this.element.scrollTop = this.element.scrollHeight;
  }
}
