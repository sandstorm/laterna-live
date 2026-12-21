import type { Command, ServerMessage, StateParts } from "../../generated/index.ts";

/** Who hears from the connection. */
export interface ConnectionListener {
  onState(parts: StateParts): void;
  /** A command was wrong: why. */
  onError(message: string): void;
  onOnline(online: boolean): void;
}

/** How often the state is asked for while the socket is down (ms). */
const POLL_MS = 500;

/**
 * The way to the show: a WebSocket (state when it changes, commands on it), and HTTP while that is down. A show with
 * another build of the page loads the page again.
 */
export class Connection {
  readonly #page = document.documentElement.dataset;
  readonly #listener: ConnectionListener;
  #socket: WebSocket | null = null;
  #failures = 0;
  #polling = false;

  constructor(listener: ConnectionListener) {
    this.#listener = listener;
  }

  start(): void {
    void this.#poll();
    this.#connect();
    setInterval(() => void this.#poll(), POLL_MS);
  }

  /** Sends the commands, to be carried out in this order. */
  send(commands: Command[]): void {
    const body = JSON.stringify(commands.length === 1 ? commands[0] : commands);
    if (this.#isOpen()) this.#socket!.send(body);
    else void this.#post(body);
  }

  #isOpen(): boolean {
    return this.#socket?.readyState === WebSocket.OPEN;
  }

  #connect(): void {
    const pin = document.cookie.match(/(?:^|; )cnpin=([^;]*)/)?.[1] ?? "";
    let opening: WebSocket;
    try {
      opening = new WebSocket(`ws://${location.hostname}:${this.#page.wsPort}/?pin=${encodeURIComponent(pin)}`);
    } catch {
      setTimeout(() => this.#connect(), 2000);
      return;
    }
    opening.onopen = () => {
      this.#socket = opening;
      this.#failures = 0;
      this.#listener.onOnline(true);
    };
    opening.onmessage = (event) => this.#take(JSON.parse(event.data) as ServerMessage);
    opening.onclose = () => this.#closed(opening);
  }

  #closed(socket: WebSocket): void {
    if (this.#socket === socket) this.#socket = null;
    // (the show was started again, with another socket port: the page says which)
    if (++this.#failures >= 3) void reloadIfServed();
    setTimeout(() => this.#connect(), 1000);
  }

  #take(message: ServerMessage): void {
    if (message.type === "reply") {
      if (message.error) this.#listener.onError(message.error);
      return;
    }
    const build = message.parts.show?.build;
    if (build && build !== this.#page.build) location.reload();
    else this.#listener.onState(message.parts);
  }

  async #post(body: string): Promise<void> {
    try {
      await fetch("/api/command", { method: "POST", headers: { "Content-Type": "application/json" }, body });
      await this.#poll();
    } catch {
      // (the next poll says that the show is not there)
    }
  }

  async #poll(): Promise<void> {
    if (this.#polling || this.#isOpen()) return;
    this.#polling = true;
    try {
      const response = await fetch("/api/state", { cache: "no-store" });
      if (response.status === 403) location.reload();
      const message = (await response.json()) as ServerMessage;
      this.#listener.onOnline(true);
      this.#take(message);
    } catch {
      this.#listener.onOnline(false);
    }
    this.#polling = false;
  }
}

/** POST `body` as JSON; the answer as JSON. */
export async function postJson<T>(url: string, body: unknown): Promise<T> {
  const response = await fetch(url, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });
  return (await response.json()) as T;
}

/** GET past the browser's cache, as JSON. */
export async function getJson<T>(url: string): Promise<T> {
  const response = await fetch(url, { cache: "no-store" });
  return (await response.json()) as T;
}

async function reloadIfServed(): Promise<void> {
  const response = await fetch("/", { cache: "no-store" }).catch(() => null);
  if (response?.ok) location.reload();
}
