// Drives headless Chrome over the DevTools protocol, using Node's built-in WebSocket.
import { spawn, type ChildProcess } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const CHROME_FLAGS = [
  "--headless=new", "--use-mock-keychain", "--password-store=basic", "--remote-debugging-port=0", "--no-first-run", "--no-default-browser-check",
  "--disable-background-networking", "--disable-component-update", "--disable-sync", "--disable-default-apps",
  "--ignore-gpu-blocklist", "--mute-audio", "--autoplay-policy=no-user-gesture-required",
  // Frames are stepped by hand; keep Chrome from throttling a page it thinks is hidden.
  "--disable-background-timer-throttling", "--disable-renderer-backgrounding", "--disable-backgrounding-occluded-windows",
];

type Pending = { resolve: (v: any) => void; reject: (e: Error) => void };

export class Chrome {
  #proc: ChildProcess;
  #ws!: WebSocket;
  #profile: string;
  #nextId = 1;
  #pending = new Map<number, Pending>();
  #listeners: ((method: string, params: any, sessionId?: string) => void)[] = [];

  private constructor(proc: ChildProcess, profile: string) {
    this.#proc = proc;
    this.#profile = profile;
  }

  static async launch(executable = process.env.CHROME ?? "google-chrome"): Promise<Chrome> {
    const profile = mkdtempSync(join(tmpdir(), "cables-conf-"));
    const proc = spawn(executable, [...CHROME_FLAGS, `--user-data-dir=${profile}`, "about:blank"], { stdio: ["ignore", "ignore", "pipe"] });
    const chrome = new Chrome(proc, profile);
    const wsUrl = await new Promise<string>((ok, fail) => {
      let err = "";
      const timer = setTimeout(() => fail(new Error("Chrome did not start:\n" + err)), 20000);
      proc.stderr!.on("data", (d: Buffer) => {
        err += d.toString();
        const m = err.match(/DevTools listening on (ws:\/\/\S+)/);
        if (m) { clearTimeout(timer); ok(m[1]); }
      });
      proc.on("exit", (code) => fail(new Error(`Chrome exited (${code}):\n${err}`)));
    });
    chrome.#ws = new WebSocket(wsUrl);
    await new Promise((ok, fail) => { chrome.#ws.onopen = ok; chrome.#ws.onerror = fail; });
    chrome.#ws.onmessage = (ev) => chrome.#onMessage(JSON.parse(String(ev.data)));
    return chrome;
  }

  #onMessage(msg: any) {
    if (msg.id !== undefined) {
      const p = this.#pending.get(msg.id);
      this.#pending.delete(msg.id);
      if (msg.error) p?.reject(new Error(`${msg.error.message} ${msg.error.data ?? ""}`));
      else p?.resolve(msg.result);
    } else {
      for (const l of this.#listeners) l(msg.method, msg.params, msg.sessionId);
    }
  }

  send(method: string, params: object = {}, sessionId?: string): Promise<any> {
    const id = this.#nextId++;
    this.#ws.send(JSON.stringify({ id, method, params, sessionId }));
    return new Promise((resolve, reject) => this.#pending.set(id, { resolve, reject }));
  }

  /** Returns a function that removes the listener. */
  on(fn: (method: string, params: any, sessionId?: string) => void): () => void {
    this.#listeners.push(fn);
    return () => { this.#listeners = this.#listeners.filter((l) => l !== fn); };
  }

  get alive() {
    return this.#proc.exitCode === null && this.#proc.signalCode === null;
  }

  /** A page in its own browser context (fresh cache, storage and cookies), so pages don't share state. */
  async newPage(width: number, height: number): Promise<Page> {
    const { browserContextId } = await this.send("Target.createBrowserContext", { disposeOnDetach: true });
    const { targetId } = await this.send("Target.createTarget", { url: "about:blank", browserContextId });
    const { sessionId } = await this.send("Target.attachToTarget", { targetId, flatten: true });
    const page = new Page(this, sessionId, browserContextId);
    page.unlisten = this.on((method, params, sid) => { if (sid === sessionId) page.handleEvent(method, params); });
    await page.send("Page.enable");
    await page.send("Runtime.enable");
    await page.send("Network.enable");
    await page.send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false });
    await page.send("Emulation.setFocusEmulationEnabled", { enabled: true });
    return page;
  }

  async close() {
    const exited = new Promise((ok) => (this.#proc.exitCode !== null ? ok(null) : this.#proc.once("exit", ok)));
    try { await Promise.race([this.send("Browser.close"), new Promise((ok) => setTimeout(ok, 3000))]); } catch { /* already gone */ }
    this.#ws.close();
    this.#proc.kill();
    await Promise.race([exited, new Promise((ok) => setTimeout(ok, 5000))]);
    try { rmSync(this.#profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }); } catch { /* helper processes may still be exiting; it is a temp dir */ }
  }
}

export class Page {
  #chrome: Chrome;
  #session: string;
  #context: string;
  #loadWaiters: (() => void)[] = [];
  unlisten = () => {};
  log: string[] = [];

  constructor(chrome: Chrome, session: string, context: string) {
    this.#chrome = chrome;
    this.#session = session;
    this.#context = context;
  }

  /** Closes the page and drops its browser context. */
  async close() {
    this.unlisten();
    await this.#chrome.send("Target.disposeBrowserContext", { browserContextId: this.#context });
  }

  send(method: string, params: object = {}) {
    return this.#chrome.send(method, params, this.#session);
  }

  handleEvent(method: string, params: any) {
    if (method === "Page.loadEventFired") this.#loadWaiters.splice(0).forEach((f) => f());
    else if (method === "Runtime.consoleAPICalled" && params.type === "error") {
      this.log.push("console.error: " + params.args.map((a: any) => a.value ?? a.description ?? "").join(" ").slice(0, 400));
    } else if (method === "Runtime.exceptionThrown") {
      this.log.push("exception: " + (params.exceptionDetails.exception?.description ?? params.exceptionDetails.text).slice(0, 400));
    } else if (method === "Network.responseReceived" && params.response.status >= 400 && !params.response.url.endsWith("/favicon.ico")) {
      this.log.push(`http ${params.response.status}: ${params.response.url}`);
    }
  }

  addInitScript(source: string) {
    return this.send("Page.addScriptToEvaluateOnNewDocument", { source });
  }

  async goto(url: string) {
    const loaded = new Promise<void>((ok) => this.#loadWaiters.push(ok));
    await this.send("Page.navigate", { url });
    await loaded;
  }

  /** Evaluates an expression in the page; awaits promises and returns plain values. */
  async eval<T = any>(expression: string): Promise<T> {
    const r = await this.send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
    if (r.exceptionDetails) {
      throw new Error("page: " + (r.exceptionDetails.exception?.description ?? r.exceptionDetails.text));
    }
    return r.result.value as T;
  }

  /** Calls `fn` in the page with JSON-serialisable arguments. */
  call<T = any>(fn: string, ...args: unknown[]): Promise<T> {
    return this.eval<T>(`(${fn})(...${JSON.stringify(args)})`);
  }
}
