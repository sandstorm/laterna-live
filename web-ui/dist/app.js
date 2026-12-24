// src/core/disposable/disposable.ts
var Disposable = class _Disposable {
  /** One for several: the last one goes first. */
  static from(...disposables) {
    return new _Disposable(() => {
      for (const disposable of [...disposables].reverse()) disposable.dispose();
    });
  }
  #onDispose;
  constructor(onDispose) {
    this.#onDispose = onDispose;
  }
  dispose() {
    const release = this.#onDispose;
    this.#onDispose = null;
    release?.();
  }
};

// src/core/event-emitter/event-emitter.ts
var EventEmitter = class {
  #listeners = /* @__PURE__ */ new Set();
  event = (listener) => {
    const entry = (value) => listener(value);
    this.#listeners.add(entry);
    return new Disposable(() => this.#listeners.delete(entry));
  };
  fire(value) {
    for (const listener of [...this.#listeners]) if (this.#listeners.has(listener)) listener(value);
  }
};

// src/core/json/json.ts
function sameJson(a, b) {
  return a === b || sortedJson(a) === sortedJson(b);
}
function sortedJson(value) {
  return JSON.stringify(withSortedKeys(value));
}
function withSortedKeys(value) {
  if (!value || typeof value !== "object") return value;
  if (Array.isArray(value)) return value.map(withSortedKeys);
  const object = value;
  return Object.fromEntries(
    Object.keys(object).sort().map((key) => [key, withSortedKeys(object[key])])
  );
}

// src/core/show/pending-changes.ts
var HOLDS_MS = 3e3;
var PASSES_MS = 500;
var PendingChanges = class {
  #changes = /* @__PURE__ */ new Map();
  /** `onExpired`: called once the show had its time to answer (one with nothing new to say sends no state). */
  add(shared, value, onExpired) {
    this.#changes.set(shared.key, { shared, value, at: Date.now(), again: this.#changes.has(shared.key) });
    setTimeout(onExpired, HOLDS_MS + 20);
  }
  /** Forgets the changes that `received` has, and those the show did not take. */
  settle(received) {
    for (const [key, change] of this.#changes) {
      const age = Date.now() - change.at;
      const arrived = sameJson(change.shared.of(received), change.value) && (!change.again || age >= PASSES_MS);
      if (arrived || age >= HOLDS_MS) this.#changes.delete(key);
    }
  }
  /** `received` with the changes in it. */
  over(received) {
    return [...this.#changes.values()].reduce((state, { shared, value }) => shared.with(state, value), received);
  }
};

// src/core/show/received-state.ts
function withParts(state, parts) {
  const next = { ...state, ...withoutMissing(parts) };
  if (!parts.controls && !parts.show) return next;
  const controls = { ...state.controls, ...parts.controls };
  const ids = new Set(next.show.scenes.map((scene) => scene.id));
  return { ...next, controls: Object.fromEntries(Object.entries(controls).filter(([id]) => ids.has(id))) };
}
function withoutMissing(parts) {
  return Object.fromEntries(Object.entries(parts).filter(([, part]) => part != null));
}

// src/core/show/show.ts
function isWhole(parts) {
  return !!(parts.show && parts.controls && parts.live && parts.timelines && parts.sound && parts.music && parts.log);
}
var Show = class {
  #delivery;
  #changed = new EventEmitter();
  #pending = new PendingChanges();
  #soon = /* @__PURE__ */ new Map();
  #received;
  #state;
  /** `first`: the first state that came in; there is no show without one. */
  constructor(first, delivery) {
    this.#received = this.#state = first;
    this.#delivery = delivery;
  }
  get state() {
    return this.#state;
  }
  /** The ME this page (and the APC) works on. */
  get activeMe() {
    return this.#state.live.mes[this.#state.show.activeMe];
  }
  /** Calls `listener` after any of `parts` changed. */
  onDidChange(parts, listener) {
    return this.#changed.event((changed) => {
      if (parts.some((part) => changed.has(part))) listener();
    });
  }
  /** Parts that came from the show. */
  receive(parts) {
    this.#received = withParts(this.#received, parts);
    this.#pending.settle(this.#received);
    this.#update();
  }
  send(...commands) {
    if (commands.length) this.#delivery.deliver(commands);
  }
  /** Sends `command` with the next frame; another one for the same `key` before then replaces it. */
  sendSoon(key, command) {
    if (!this.#soon.size) this.#delivery.nextFrame(() => this.#sendCollected());
    this.#soon.set(key, command);
  }
  /** `command` for the active ME. */
  sendToMe(command) {
    this.send({ me: this.#state.show.activeMe, ...command });
  }
  /** `command` for DSK `dsk` (0..) of the active ME. */
  sendToDsk(dsk, command) {
    this.send({ me: this.#state.show.activeMe, dsk, ...command });
  }
  /** `shared` is `value` from now on: seen at once, sent with `command`. */
  change(shared, value, command) {
    this.#pending.add(shared, value, () => {
      this.#pending.settle(this.#received);
      this.#update();
    });
    this.send(command);
    this.#update();
  }
  #sendCollected() {
    const commands = [...this.#soon.values()];
    this.#soon.clear();
    this.send(...commands);
  }
  #update() {
    const before = this.#state;
    this.#state = this.#pending.over(this.#received);
    const parts = Object.keys(this.#state);
    const changed = new Set(parts.filter((part) => before[part] !== this.#state[part]));
    if (changed.size) this.#changed.fire(changed);
  }
};

// src/hosts/connection/connection.ts
var POLL_MS = 500;
var Connection = class {
  #page = document.documentElement.dataset;
  #listener;
  #socket = null;
  #failures = 0;
  #polling = false;
  constructor(listener) {
    this.#listener = listener;
  }
  start() {
    void this.#poll();
    this.#connect();
    setInterval(() => void this.#poll(), POLL_MS);
  }
  /** Sends the commands, to be carried out in this order. */
  send(commands) {
    const body = JSON.stringify(commands.length === 1 ? commands[0] : commands);
    if (this.#isOpen()) this.#socket.send(body);
    else void this.#post(body);
  }
  #isOpen() {
    return this.#socket?.readyState === WebSocket.OPEN;
  }
  #connect() {
    const pin = document.cookie.match(/(?:^|; )cnpin=([^;]*)/)?.[1] ?? "";
    let opening;
    try {
      opening = new WebSocket(`ws://${location.hostname}:${this.#page.wsPort}/?pin=${encodeURIComponent(pin)}`);
    } catch {
      setTimeout(() => this.#connect(), 2e3);
      return;
    }
    opening.onopen = () => {
      this.#socket = opening;
      this.#failures = 0;
      this.#listener.onOnline(true);
    };
    opening.onmessage = (event) => this.#take(JSON.parse(event.data));
    opening.onclose = () => this.#closed(opening);
  }
  #closed(socket) {
    if (this.#socket === socket) this.#socket = null;
    if (++this.#failures >= 3) void reloadIfServed();
    setTimeout(() => this.#connect(), 1e3);
  }
  #take(message) {
    if (message.type === "reply") {
      if (message.error) this.#listener.onError(message.error);
      return;
    }
    const build = message.parts.show?.build;
    if (build && build !== this.#page.build) location.reload();
    else this.#listener.onState(message.parts);
  }
  async #post(body) {
    try {
      await fetch("/api/command", { method: "POST", headers: { "Content-Type": "application/json" }, body });
      await this.#poll();
    } catch {
    }
  }
  async #poll() {
    if (this.#polling || this.#isOpen()) return;
    this.#polling = true;
    try {
      const response = await fetch("/api/state", { cache: "no-store" });
      if (response.status === 403) location.reload();
      const message = await response.json();
      this.#listener.onOnline(true);
      this.#take(message);
    } catch {
      this.#listener.onOnline(false);
    }
    this.#polling = false;
  }
};
async function postJson(url, body) {
  const response = await fetch(url, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });
  return await response.json();
}
async function getJson(url) {
  const response = await fetch(url, { cache: "no-store" });
  return await response.json();
}
async function reloadIfServed() {
  const response = await fetch("/", { cache: "no-store" }).catch(() => null);
  if (response?.ok) location.reload();
}

// node_modules/htl/dist/index.js
function renderHtml(string) {
  const template = document.createElement("template");
  template.innerHTML = string;
  return document.importNode(template.content, true);
}
function renderSvg(string) {
  const g = document.createElementNS("http://www.w3.org/2000/svg", "g");
  g.innerHTML = string;
  return g;
}
var html = Object.assign(hypertext(renderHtml, (fragment2) => {
  if (fragment2.firstChild === null)
    return null;
  if (fragment2.firstChild === fragment2.lastChild)
    return fragment2.removeChild(fragment2.firstChild);
  const span = document.createElement("span");
  span.appendChild(fragment2);
  return span;
}), { fragment: hypertext(renderHtml, (fragment2) => fragment2) });
var svg = Object.assign(hypertext(renderSvg, (g) => {
  if (g.firstChild === null)
    return null;
  if (g.firstChild === g.lastChild)
    return g.removeChild(g.firstChild);
  return g;
}), { fragment: hypertext(renderSvg, (g) => {
  const fragment2 = document.createDocumentFragment();
  while (g.firstChild)
    fragment2.appendChild(g.firstChild);
  return fragment2;
}) });
var CODE_TAB = 9;
var CODE_LF = 10;
var CODE_FF = 12;
var CODE_CR = 13;
var CODE_SPACE = 32;
var CODE_UPPER_A = 65;
var CODE_UPPER_Z = 90;
var CODE_LOWER_A = 97;
var CODE_LOWER_Z = 122;
var CODE_LT = 60;
var CODE_GT = 62;
var CODE_SLASH = 47;
var CODE_DASH = 45;
var CODE_BANG = 33;
var CODE_EQ = 61;
var CODE_DQUOTE = 34;
var CODE_SQUOTE = 39;
var CODE_QUESTION = 63;
var STATE_DATA = 1;
var STATE_TAG_OPEN = 2;
var STATE_END_TAG_OPEN = 3;
var STATE_TAG_NAME = 4;
var STATE_BOGUS_COMMENT = 5;
var STATE_BEFORE_ATTRIBUTE_NAME = 6;
var STATE_AFTER_ATTRIBUTE_NAME = 7;
var STATE_ATTRIBUTE_NAME = 8;
var STATE_BEFORE_ATTRIBUTE_VALUE = 9;
var STATE_ATTRIBUTE_VALUE_DOUBLE_QUOTED = 10;
var STATE_ATTRIBUTE_VALUE_SINGLE_QUOTED = 11;
var STATE_ATTRIBUTE_VALUE_UNQUOTED = 12;
var STATE_AFTER_ATTRIBUTE_VALUE_QUOTED = 13;
var STATE_SELF_CLOSING_START_TAG = 14;
var STATE_COMMENT_START = 15;
var STATE_COMMENT_START_DASH = 16;
var STATE_COMMENT = 17;
var STATE_COMMENT_LESS_THAN_SIGN = 18;
var STATE_COMMENT_LESS_THAN_SIGN_BANG = 19;
var STATE_COMMENT_LESS_THAN_SIGN_BANG_DASH = 20;
var STATE_COMMENT_LESS_THAN_SIGN_BANG_DASH_DASH = 21;
var STATE_COMMENT_END_DASH = 22;
var STATE_COMMENT_END = 23;
var STATE_COMMENT_END_BANG = 24;
var STATE_MARKUP_DECLARATION_OPEN = 25;
var STATE_RAWTEXT = 26;
var STATE_RAWTEXT_LESS_THAN_SIGN = 27;
var STATE_RAWTEXT_END_TAG_OPEN = 28;
var STATE_RAWTEXT_END_TAG_NAME = 29;
var SHOW_COMMENT = 128;
var SHOW_ELEMENT = 1;
var TYPE_COMMENT = 8;
var TYPE_ELEMENT = 1;
var NS_SVG = "http://www.w3.org/2000/svg";
var NS_XLINK = "http://www.w3.org/1999/xlink";
var NS_XML = "http://www.w3.org/XML/1998/namespace";
var NS_XMLNS = "http://www.w3.org/2000/xmlns/";
var svgAdjustAttributes = new Map([
  "attributeName",
  "attributeType",
  "baseFrequency",
  "baseProfile",
  "calcMode",
  "clipPathUnits",
  "diffuseConstant",
  "edgeMode",
  "filterUnits",
  "glyphRef",
  "gradientTransform",
  "gradientUnits",
  "kernelMatrix",
  "kernelUnitLength",
  "keyPoints",
  "keySplines",
  "keyTimes",
  "lengthAdjust",
  "limitingConeAngle",
  "markerHeight",
  "markerUnits",
  "markerWidth",
  "maskContentUnits",
  "maskUnits",
  "numOctaves",
  "pathLength",
  "patternContentUnits",
  "patternTransform",
  "patternUnits",
  "pointsAtX",
  "pointsAtY",
  "pointsAtZ",
  "preserveAlpha",
  "preserveAspectRatio",
  "primitiveUnits",
  "refX",
  "refY",
  "repeatCount",
  "repeatDur",
  "requiredExtensions",
  "requiredFeatures",
  "specularConstant",
  "specularExponent",
  "spreadMethod",
  "startOffset",
  "stdDeviation",
  "stitchTiles",
  "surfaceScale",
  "systemLanguage",
  "tableValues",
  "targetX",
  "targetY",
  "textLength",
  "viewBox",
  "viewTarget",
  "xChannelSelector",
  "yChannelSelector",
  "zoomAndPan"
].map((name) => [name.toLowerCase(), name]));
var svgForeignAttributes = /* @__PURE__ */ new Map([
  ["xlink:actuate", NS_XLINK],
  ["xlink:arcrole", NS_XLINK],
  ["xlink:href", NS_XLINK],
  ["xlink:role", NS_XLINK],
  ["xlink:show", NS_XLINK],
  ["xlink:title", NS_XLINK],
  ["xlink:type", NS_XLINK],
  ["xml:lang", NS_XML],
  ["xml:space", NS_XML],
  ["xmlns", NS_XMLNS],
  ["xmlns:xlink", NS_XMLNS]
]);
function hypertext(render, postprocess) {
  return ({ raw: strings }, ...values) => {
    let state = STATE_DATA;
    let string = "";
    let tagNameStart;
    let tagName;
    let attributeNameStart;
    let attributeNameEnd;
    let nodeFilter = 0;
    for (let j = -1, m = values.length; j < m; ++j) {
      const input = strings[j + 1];
      if (j >= 0) {
        const value = values[j];
        switch (state) {
          case STATE_RAWTEXT: {
            if (value != null) {
              const text = `${value}`;
              if (isEscapableRawText(tagName)) {
                string += text.replace(/[<]/g, entity);
              } else if (new RegExp(`</${tagName}[\\s>/]`, "i").test(string.slice(-tagName.length - 2) + text)) {
                throw new Error(`cannot interpolate </${tagName}> into <${tagName}>`);
              } else {
                string += text;
              }
            }
            break;
          }
          case STATE_DATA: {
            if (value == null) {
            } else if (value instanceof Node || typeof value !== "string" && isIterable(value) || /(?:^|>)$/.test(strings[j]) && /^(?:<|$)/.test(input)) {
              string += `<!--::${j}-->`;
              nodeFilter |= SHOW_COMMENT;
            } else {
              string += `${value}`.replace(/[<&]/g, entity);
            }
            break;
          }
          case STATE_TAG_OPEN:
          case STATE_END_TAG_OPEN:
          case STATE_RAWTEXT_END_TAG_OPEN: {
            const text = `${value}`;
            if (!isValidTagName(text))
              throw new Error(`invalid tag name: ${value}`);
            string += text;
            tagName = text.toLowerCase();
            state = STATE_BEFORE_ATTRIBUTE_NAME;
            break;
          }
          case STATE_BEFORE_ATTRIBUTE_VALUE: {
            state = STATE_ATTRIBUTE_VALUE_UNQUOTED;
            let text;
            if (/^[\s>]/.test(input)) {
              if (value == null || value === false) {
                string = string.slice(0, attributeNameStart - strings[j].length);
                break;
              }
              if (value === true || (text = `${value}`) === "") {
                string += "''";
                break;
              }
              const name = strings[j].slice(attributeNameStart, attributeNameEnd);
              if (name === "style" && isObjectLiteral(value) || typeof value === "function") {
                string += `::${j}`;
                nodeFilter |= SHOW_ELEMENT;
                break;
              }
            }
            if (text === void 0)
              text = `${value}`;
            string += text.replace(/^['"]|[\s>&]/g, entity);
            break;
          }
          case STATE_ATTRIBUTE_VALUE_UNQUOTED: {
            string += `${value}`.replace(/[\s>&]/g, entity);
            break;
          }
          case STATE_ATTRIBUTE_VALUE_SINGLE_QUOTED: {
            string += `${value}`.replace(/['&]/g, entity);
            break;
          }
          case STATE_ATTRIBUTE_VALUE_DOUBLE_QUOTED: {
            string += `${value}`.replace(/["&]/g, entity);
            break;
          }
          case STATE_BEFORE_ATTRIBUTE_NAME: {
            if (isObjectLiteral(value)) {
              string += `::${j}=''`;
              nodeFilter |= SHOW_ELEMENT;
              break;
            }
            const text = `${value}`;
            if (isAttributeString(text)) {
              string += text;
              break;
            }
            throw new Error("interpolated attribute name contains bare '>'");
          }
          case STATE_COMMENT:
            break;
          default:
            throw new Error(`cannot interpolate in state ${state}`);
        }
      }
      for (let i = 0, n = input.length; i < n; ++i) {
        const code = input.charCodeAt(i);
        switch (state) {
          case STATE_DATA: {
            if (code === CODE_LT) {
              state = STATE_TAG_OPEN;
            }
            break;
          }
          case STATE_TAG_OPEN: {
            if (code === CODE_BANG) {
              state = STATE_MARKUP_DECLARATION_OPEN;
            } else if (code === CODE_SLASH) {
              state = STATE_END_TAG_OPEN;
            } else if (isAsciiAlphaCode(code)) {
              tagNameStart = i, tagName = void 0;
              state = STATE_TAG_NAME, --i;
            } else if (code === CODE_QUESTION) {
              state = STATE_BOGUS_COMMENT, --i;
            } else {
              state = STATE_DATA, --i;
            }
            break;
          }
          case STATE_END_TAG_OPEN: {
            if (isAsciiAlphaCode(code)) {
              state = STATE_TAG_NAME, --i;
            } else if (code === CODE_GT) {
              state = STATE_DATA;
            } else {
              state = STATE_BOGUS_COMMENT, --i;
            }
            break;
          }
          case STATE_TAG_NAME: {
            if (isSpaceCode(code)) {
              state = STATE_BEFORE_ATTRIBUTE_NAME;
              tagName = lower(input, tagNameStart, i);
            } else if (code === CODE_SLASH) {
              state = STATE_SELF_CLOSING_START_TAG;
            } else if (code === CODE_GT) {
              tagName = lower(input, tagNameStart, i);
              state = isRawText(tagName) ? STATE_RAWTEXT : STATE_DATA;
            }
            break;
          }
          case STATE_BEFORE_ATTRIBUTE_NAME: {
            if (isSpaceCode(code)) {
            } else if (code === CODE_SLASH || code === CODE_GT) {
              state = STATE_AFTER_ATTRIBUTE_NAME, --i;
            } else if (code === CODE_EQ) {
              state = STATE_ATTRIBUTE_NAME;
              attributeNameStart = i + 1, attributeNameEnd = void 0;
            } else {
              state = STATE_ATTRIBUTE_NAME, --i;
              attributeNameStart = i + 1, attributeNameEnd = void 0;
            }
            break;
          }
          case STATE_ATTRIBUTE_NAME: {
            if (isSpaceCode(code) || code === CODE_SLASH || code === CODE_GT) {
              state = STATE_AFTER_ATTRIBUTE_NAME, --i;
              attributeNameEnd = i;
            } else if (code === CODE_EQ) {
              state = STATE_BEFORE_ATTRIBUTE_VALUE;
              attributeNameEnd = i;
            }
            break;
          }
          case STATE_AFTER_ATTRIBUTE_NAME: {
            if (isSpaceCode(code)) {
            } else if (code === CODE_SLASH) {
              state = STATE_SELF_CLOSING_START_TAG;
            } else if (code === CODE_EQ) {
              state = STATE_BEFORE_ATTRIBUTE_VALUE;
            } else if (code === CODE_GT) {
              state = isRawText(tagName) ? STATE_RAWTEXT : STATE_DATA;
            } else {
              state = STATE_ATTRIBUTE_NAME, --i;
              attributeNameStart = i + 1, attributeNameEnd = void 0;
            }
            break;
          }
          case STATE_BEFORE_ATTRIBUTE_VALUE: {
            if (isSpaceCode(code)) {
            } else if (code === CODE_DQUOTE) {
              state = STATE_ATTRIBUTE_VALUE_DOUBLE_QUOTED;
            } else if (code === CODE_SQUOTE) {
              state = STATE_ATTRIBUTE_VALUE_SINGLE_QUOTED;
            } else if (code === CODE_GT) {
              state = isRawText(tagName) ? STATE_RAWTEXT : STATE_DATA;
            } else {
              state = STATE_ATTRIBUTE_VALUE_UNQUOTED, --i;
            }
            break;
          }
          case STATE_ATTRIBUTE_VALUE_DOUBLE_QUOTED: {
            if (code === CODE_DQUOTE) {
              state = STATE_AFTER_ATTRIBUTE_VALUE_QUOTED;
            }
            break;
          }
          case STATE_ATTRIBUTE_VALUE_SINGLE_QUOTED: {
            if (code === CODE_SQUOTE) {
              state = STATE_AFTER_ATTRIBUTE_VALUE_QUOTED;
            }
            break;
          }
          case STATE_ATTRIBUTE_VALUE_UNQUOTED: {
            if (isSpaceCode(code)) {
              state = STATE_BEFORE_ATTRIBUTE_NAME;
            } else if (code === CODE_GT) {
              state = isRawText(tagName) ? STATE_RAWTEXT : STATE_DATA;
            }
            break;
          }
          case STATE_AFTER_ATTRIBUTE_VALUE_QUOTED: {
            if (isSpaceCode(code)) {
              state = STATE_BEFORE_ATTRIBUTE_NAME;
            } else if (code === CODE_SLASH) {
              state = STATE_SELF_CLOSING_START_TAG;
            } else if (code === CODE_GT) {
              state = isRawText(tagName) ? STATE_RAWTEXT : STATE_DATA;
            } else {
              state = STATE_BEFORE_ATTRIBUTE_NAME, --i;
            }
            break;
          }
          case STATE_SELF_CLOSING_START_TAG: {
            if (code === CODE_GT) {
              state = STATE_DATA;
            } else {
              state = STATE_BEFORE_ATTRIBUTE_NAME, --i;
            }
            break;
          }
          case STATE_BOGUS_COMMENT: {
            if (code === CODE_GT) {
              state = STATE_DATA;
            }
            break;
          }
          case STATE_COMMENT_START: {
            if (code === CODE_DASH) {
              state = STATE_COMMENT_START_DASH;
            } else if (code === CODE_GT) {
              state = STATE_DATA;
            } else {
              state = STATE_COMMENT, --i;
            }
            break;
          }
          case STATE_COMMENT_START_DASH: {
            if (code === CODE_DASH) {
              state = STATE_COMMENT_END;
            } else if (code === CODE_GT) {
              state = STATE_DATA;
            } else {
              state = STATE_COMMENT, --i;
            }
            break;
          }
          case STATE_COMMENT: {
            if (code === CODE_LT) {
              state = STATE_COMMENT_LESS_THAN_SIGN;
            } else if (code === CODE_DASH) {
              state = STATE_COMMENT_END_DASH;
            }
            break;
          }
          case STATE_COMMENT_LESS_THAN_SIGN: {
            if (code === CODE_BANG) {
              state = STATE_COMMENT_LESS_THAN_SIGN_BANG;
            } else if (code !== CODE_LT) {
              state = STATE_COMMENT, --i;
            }
            break;
          }
          case STATE_COMMENT_LESS_THAN_SIGN_BANG: {
            if (code === CODE_DASH) {
              state = STATE_COMMENT_LESS_THAN_SIGN_BANG_DASH;
            } else {
              state = STATE_COMMENT, --i;
            }
            break;
          }
          case STATE_COMMENT_LESS_THAN_SIGN_BANG_DASH: {
            if (code === CODE_DASH) {
              state = STATE_COMMENT_LESS_THAN_SIGN_BANG_DASH_DASH;
            } else {
              state = STATE_COMMENT_END, --i;
            }
            break;
          }
          case STATE_COMMENT_LESS_THAN_SIGN_BANG_DASH_DASH: {
            state = STATE_COMMENT_END, --i;
            break;
          }
          case STATE_COMMENT_END_DASH: {
            if (code === CODE_DASH) {
              state = STATE_COMMENT_END;
            } else {
              state = STATE_COMMENT, --i;
            }
            break;
          }
          case STATE_COMMENT_END: {
            if (code === CODE_GT) {
              state = STATE_DATA;
            } else if (code === CODE_BANG) {
              state = STATE_COMMENT_END_BANG;
            } else if (code !== CODE_DASH) {
              state = STATE_COMMENT, --i;
            }
            break;
          }
          case STATE_COMMENT_END_BANG: {
            if (code === CODE_DASH) {
              state = STATE_COMMENT_END_DASH;
            } else if (code === CODE_GT) {
              state = STATE_DATA;
            } else {
              state = STATE_COMMENT, --i;
            }
            break;
          }
          case STATE_MARKUP_DECLARATION_OPEN: {
            if (code === CODE_DASH && input.charCodeAt(i + 1) === CODE_DASH) {
              state = STATE_COMMENT_START, ++i;
            } else {
              state = STATE_BOGUS_COMMENT, --i;
            }
            break;
          }
          case STATE_RAWTEXT: {
            if (code === CODE_LT) {
              state = STATE_RAWTEXT_LESS_THAN_SIGN;
            }
            break;
          }
          case STATE_RAWTEXT_LESS_THAN_SIGN: {
            if (code === CODE_SLASH) {
              state = STATE_RAWTEXT_END_TAG_OPEN;
            } else {
              state = STATE_RAWTEXT, --i;
            }
            break;
          }
          case STATE_RAWTEXT_END_TAG_OPEN: {
            if (isAsciiAlphaCode(code)) {
              tagNameStart = i;
              state = STATE_RAWTEXT_END_TAG_NAME, --i;
            } else {
              state = STATE_RAWTEXT, --i;
            }
            break;
          }
          case STATE_RAWTEXT_END_TAG_NAME: {
            if (isSpaceCode(code) && tagName === lower(input, tagNameStart, i)) {
              state = STATE_BEFORE_ATTRIBUTE_NAME;
            } else if (code === CODE_SLASH && tagName === lower(input, tagNameStart, i)) {
              state = STATE_SELF_CLOSING_START_TAG;
            } else if (code === CODE_GT && tagName === lower(input, tagNameStart, i)) {
              state = STATE_DATA;
            } else if (!isAsciiAlphaCode(code)) {
              state = STATE_RAWTEXT, --i;
            }
            break;
          }
          default: {
            state = void 0;
            break;
          }
        }
      }
      string += input;
    }
    const root = render(string);
    const walker = document.createTreeWalker(root, nodeFilter, null);
    const removeNodes = [];
    while (walker.nextNode()) {
      const node = walker.currentNode;
      switch (node.nodeType) {
        case TYPE_ELEMENT: {
          const element = node;
          const attributes = element.attributes;
          for (let i = 0, n = attributes.length; i < n; ++i) {
            const { name, value: currentValue } = attributes[i];
            if (/^::/.test(name)) {
              const value = values[+name.slice(2)];
              removeAttribute(element, name), --i, --n;
              for (const key in value) {
                const subvalue = value[key];
                if (subvalue == null || subvalue === false) {
                } else if (typeof subvalue === "function") {
                  element[key] = subvalue;
                } else if (key === "style" && isObjectLiteral(subvalue)) {
                  setStyles(element[key], subvalue);
                } else {
                  setAttribute(element, key, subvalue === true ? "" : subvalue);
                }
              }
            } else if (/^::/.test(currentValue)) {
              const value = values[+currentValue.slice(2)];
              removeAttribute(element, name), --i, --n;
              if (typeof value === "function") {
                element[name] = value;
              } else {
                setStyles(element[name], value);
              }
            }
          }
          break;
        }
        case TYPE_COMMENT: {
          const comment = node;
          if (/^::/.test(comment.data)) {
            const parent = comment.parentNode;
            const value = values[+comment.data.slice(2)];
            if (value instanceof Node) {
              parent.insertBefore(value, comment);
            } else if (typeof value !== "string" && isIterable(value)) {
              if (value instanceof NodeList || value instanceof HTMLCollection) {
                for (let i = value.length - 1, r = comment; i >= 0; --i) {
                  r = parent.insertBefore(value[i], r);
                }
              } else {
                for (const subvalue of value) {
                  if (subvalue == null)
                    continue;
                  parent.insertBefore(subvalue instanceof Node ? subvalue : document.createTextNode(subvalue), comment);
                }
              }
            } else {
              parent.insertBefore(document.createTextNode(value), comment);
            }
            removeNodes.push(comment);
          }
          break;
        }
      }
    }
    for (const node of removeNodes) {
      node.parentNode.removeChild(node);
    }
    return postprocess(root);
  };
}
function entity(character) {
  return `&#${character.charCodeAt(0).toString()};`;
}
function isAsciiAlphaCode(code) {
  return CODE_UPPER_A <= code && code <= CODE_UPPER_Z || CODE_LOWER_A <= code && code <= CODE_LOWER_Z;
}
function isSpaceCode(code) {
  return code === CODE_TAB || code === CODE_LF || code === CODE_FF || code === CODE_SPACE || code === CODE_CR;
}
function isIterable(value) {
  return typeof value === "object" && value ? Symbol.iterator in value : false;
}
function isValidTagName(name) {
  return /^[a-z][a-z0-9-]*$/i.test(name);
}
function isObjectLiteral(value) {
  return value ? value.toString === Object.prototype.toString : false;
}
function isRawText(tagName) {
  return tagName === "script" || tagName === "style" || isEscapableRawText(tagName);
}
function isEscapableRawText(tagName) {
  return tagName === "textarea" || tagName === "title";
}
function isAttributeString(input) {
  let state = STATE_BEFORE_ATTRIBUTE_NAME;
  for (let i = 0, n = input.length; i < n; ++i) {
    const code = input.charCodeAt(i);
    switch (state) {
      case STATE_BEFORE_ATTRIBUTE_NAME: {
        if (isSpaceCode(code)) {
        } else if (code === CODE_SLASH || code === CODE_GT) {
          state = STATE_AFTER_ATTRIBUTE_NAME, --i;
        } else {
          state = STATE_ATTRIBUTE_NAME, --i;
        }
        break;
      }
      case STATE_ATTRIBUTE_NAME: {
        if (isSpaceCode(code) || code === CODE_SLASH || code === CODE_GT) {
          state = STATE_AFTER_ATTRIBUTE_NAME, --i;
        } else if (code === CODE_EQ) {
          state = STATE_BEFORE_ATTRIBUTE_VALUE;
        }
        break;
      }
      case STATE_AFTER_ATTRIBUTE_NAME: {
        if (isSpaceCode(code)) {
        } else if (code === CODE_SLASH) {
          state = STATE_SELF_CLOSING_START_TAG;
        } else if (code === CODE_EQ) {
          state = STATE_BEFORE_ATTRIBUTE_VALUE;
        } else if (code === CODE_GT) {
          return false;
        } else {
          state = STATE_ATTRIBUTE_NAME, --i;
        }
        break;
      }
      case STATE_BEFORE_ATTRIBUTE_VALUE: {
        if (isSpaceCode(code)) {
        } else if (code === CODE_DQUOTE) {
          state = STATE_ATTRIBUTE_VALUE_DOUBLE_QUOTED;
        } else if (code === CODE_SQUOTE) {
          state = STATE_ATTRIBUTE_VALUE_SINGLE_QUOTED;
        } else if (code === CODE_GT) {
          return false;
        } else {
          state = STATE_ATTRIBUTE_VALUE_UNQUOTED, --i;
        }
        break;
      }
      case STATE_ATTRIBUTE_VALUE_DOUBLE_QUOTED: {
        if (code === CODE_DQUOTE) {
          state = STATE_AFTER_ATTRIBUTE_VALUE_QUOTED;
        }
        break;
      }
      case STATE_ATTRIBUTE_VALUE_SINGLE_QUOTED: {
        if (code === CODE_SQUOTE) {
          state = STATE_AFTER_ATTRIBUTE_VALUE_QUOTED;
        }
        break;
      }
      case STATE_ATTRIBUTE_VALUE_UNQUOTED: {
        if (isSpaceCode(code)) {
          state = STATE_BEFORE_ATTRIBUTE_NAME;
        } else if (code === CODE_GT) {
          return false;
        }
        break;
      }
      case STATE_AFTER_ATTRIBUTE_VALUE_QUOTED: {
        if (isSpaceCode(code)) {
          state = STATE_BEFORE_ATTRIBUTE_NAME;
        } else if (code === CODE_SLASH) {
          state = STATE_SELF_CLOSING_START_TAG;
        } else if (code === CODE_GT) {
          return false;
        } else {
          state = STATE_BEFORE_ATTRIBUTE_NAME, --i;
        }
        break;
      }
    }
  }
  return true;
}
function lower(input, start, end) {
  return input.slice(start, end).toLowerCase();
}
function setAttribute(node, name, value) {
  if (node.namespaceURI === NS_SVG) {
    name = name.toLowerCase();
    name = svgAdjustAttributes.get(name) || name;
    if (svgForeignAttributes.has(name)) {
      node.setAttributeNS(svgForeignAttributes.get(name), name, value);
      return;
    }
  }
  node.setAttribute(name, value);
}
function removeAttribute(node, name) {
  if (node.namespaceURI === NS_SVG) {
    name = name.toLowerCase();
    name = svgAdjustAttributes.get(name) || name;
    if (svgForeignAttributes.has(name)) {
      node.removeAttributeNS(svgForeignAttributes.get(name), name);
      return;
    }
  }
  node.removeAttribute(name);
}
function setStyles(style, values) {
  for (const name in values) {
    const value = values[name];
    if (name.startsWith("--"))
      style.setProperty(name, value);
    else
      style[name] = value;
  }
}

// node_modules/idiomorph/dist/idiomorph.esm.js
var Idiomorph = (function() {
  "use strict";
  const noOp = () => {
  };
  const defaults = {
    morphStyle: "outerHTML",
    callbacks: {
      beforeNodeAdded: noOp,
      afterNodeAdded: noOp,
      beforeNodeMorphed: noOp,
      afterNodeMorphed: noOp,
      beforeNodeRemoved: noOp,
      afterNodeRemoved: noOp,
      beforeAttributeUpdated: noOp
    },
    head: {
      style: "merge",
      shouldPreserve: (elt) => elt.getAttribute("im-preserve") === "true",
      shouldReAppend: (elt) => elt.getAttribute("im-re-append") === "true",
      shouldRemove: noOp,
      afterHeadMorphed: noOp
    },
    restoreFocus: true
  };
  function morph(oldNode, newContent, config = {}) {
    const oldElt = normalizeElement(oldNode);
    const newNode = normalizeParent(newContent);
    const ctx = createMorphContext(oldElt, newNode, config);
    return withHeadBlocking(
      ctx,
      oldElt,
      newNode,
      /** @param {MorphContext} ctx */
      (ctx2) => {
        const morphedNodes = saveAndRestoreFocus(ctx2, () => {
          if (ctx2.morphStyle === "innerHTML") {
            morphChildren2(ctx2, oldElt, newNode);
            return Array.from(oldElt.childNodes);
          } else {
            return morphOuterHTML(ctx2, oldElt, newNode);
          }
        });
        ctx2.pantry.remove();
        return morphedNodes;
      }
    );
  }
  function morphOuterHTML(ctx, oldNode, newNode) {
    const oldParent = normalizeParent(oldNode);
    morphChildren2(
      ctx,
      oldParent,
      newNode,
      // these two optional params are the secret sauce
      oldNode,
      // start point for iteration
      oldNode.nextSibling
      // end point for iteration
    );
    return Array.from(oldParent.childNodes);
  }
  function saveAndRestoreFocus(ctx, fn) {
    if (!ctx.config.restoreFocus) return fn();
    let activeElement = (
      /** @type {HTMLInputElement|HTMLTextAreaElement|null} */
      ctx.doc.activeElement
    );
    if (!(is.inputElement(activeElement) || is.textAreaElement(activeElement))) {
      return fn();
    }
    const { id: activeElementId, selectionStart, selectionEnd } = activeElement;
    const results = fn();
    if (activeElementId && activeElementId !== ctx.doc.activeElement?.getAttribute("id")) {
      activeElement = ctx.target.querySelector(
        `[id="${CSS.escape(activeElementId)}"]`
      );
      activeElement?.focus();
    }
    if (activeElement && !activeElement.selectionEnd && selectionEnd) {
      try {
        activeElement.setSelectionRange(selectionStart, selectionEnd);
      } catch {
      }
    }
    return results;
  }
  const morphChildren2 = /* @__PURE__ */ (function() {
    function morphChildren3(ctx, oldParent, newParent, insertionPoint = null, endPoint = null) {
      if (is.templateElement(oldParent) && is.templateElement(newParent)) {
        oldParent = oldParent.content;
        newParent = newParent.content;
      }
      insertionPoint ||= oldParent.firstChild;
      for (const newChild of newParent.childNodes) {
        if (insertionPoint && insertionPoint != endPoint) {
          const bestMatch = findBestMatch(
            ctx,
            newChild,
            insertionPoint,
            endPoint
          );
          if (bestMatch) {
            if (bestMatch !== insertionPoint) {
              removeNodesBetween(ctx, insertionPoint, bestMatch);
            }
            morphNode(bestMatch, newChild, ctx);
            insertionPoint = bestMatch.nextSibling;
            continue;
          }
        }
        if (is.element(newChild)) {
          const newChildId = (
            /** @type {String} */
            newChild.getAttribute("id")
          );
          if (ctx.persistentIds.has(newChildId)) {
            const movedChild = moveBeforeById(
              oldParent,
              newChildId,
              insertionPoint,
              ctx
            );
            morphNode(movedChild, newChild, ctx);
            insertionPoint = movedChild.nextSibling;
            continue;
          }
        }
        const insertedNode = createNode(
          oldParent,
          newChild,
          insertionPoint,
          ctx
        );
        if (insertedNode) {
          insertionPoint = insertedNode.nextSibling;
        }
      }
      while (insertionPoint && insertionPoint != endPoint) {
        const tempNode = insertionPoint;
        insertionPoint = insertionPoint.nextSibling;
        removeNode(ctx, tempNode);
      }
    }
    function createNode(oldParent, newChild, insertionPoint, ctx) {
      if (ctx.callbacks.beforeNodeAdded(newChild) === false) return null;
      if (ctx.idMap.has(newChild)) {
        const newEmptyChild = ctx.doc.createElementNS(
          /** @type {Element} */
          newChild.namespaceURI,
          /** @type {Element} */
          newChild.localName
        );
        oldParent.insertBefore(newEmptyChild, insertionPoint);
        morphNode(newEmptyChild, newChild, ctx);
        ctx.callbacks.afterNodeAdded(newEmptyChild);
        return newEmptyChild;
      } else {
        const newClonedChild = ctx.doc.importNode(newChild, true);
        oldParent.insertBefore(newClonedChild, insertionPoint);
        ctx.callbacks.afterNodeAdded(newClonedChild);
        return newClonedChild;
      }
    }
    const findBestMatch = /* @__PURE__ */ (function() {
      function findBestMatch2(ctx, node, startPoint, endPoint) {
        let softMatch = null;
        let nextSibling = node.nextSibling;
        let siblingSoftMatchCount = 0;
        let cursor = startPoint;
        while (cursor && cursor != endPoint) {
          if (isSoftMatch(cursor, node)) {
            if (isIdSetMatch(ctx, cursor, node)) {
              return cursor;
            }
            if (softMatch === null) {
              if (!ctx.idMap.has(cursor)) {
                softMatch = cursor;
              }
            }
          }
          if (softMatch === null && nextSibling && isSoftMatch(cursor, nextSibling)) {
            siblingSoftMatchCount++;
            nextSibling = nextSibling.nextSibling;
            if (siblingSoftMatchCount >= 2) {
              softMatch = void 0;
            }
          }
          if (ctx.activeElementAndParents.includes(cursor)) break;
          cursor = cursor.nextSibling;
        }
        return softMatch || null;
      }
      function isIdSetMatch(ctx, oldNode, newNode) {
        let oldSet = ctx.idMap.get(oldNode);
        let newSet = ctx.idMap.get(newNode);
        if (!newSet || !oldSet) return false;
        for (const id of oldSet) {
          if (newSet.has(id)) {
            return true;
          }
        }
        return false;
      }
      function isSoftMatch(oldNode, newNode) {
        const oldElt = (
          /** @type {Element} */
          oldNode
        );
        const newElt = (
          /** @type {Element} */
          newNode
        );
        return oldElt.nodeType === newElt.nodeType && oldElt.tagName === newElt.tagName && // If oldElt has an `id` with possible state and it doesn't match newElt.id then avoid morphing.
        // We'll still match an anonymous node with an IDed newElt, though, because if it got this far,
        // its not persistent, and new nodes can't have any hidden state.
        // We can't use .id because of form input shadowing, and we can't count on .getAttribute's presence because it could be a document-fragment
        (!oldElt.getAttribute?.("id") || oldElt.getAttribute?.("id") === newElt.getAttribute?.("id"));
      }
      return findBestMatch2;
    })();
    function removeNode(ctx, node) {
      if (node === ctx.pantry) return;
      if (ctx.idMap.has(node)) {
        moveBefore(ctx.pantry, node, null);
      } else {
        if (ctx.callbacks.beforeNodeRemoved(node) === false) return;
        node.parentNode?.removeChild(node);
        ctx.callbacks.afterNodeRemoved(node);
      }
    }
    function removeNodesBetween(ctx, startInclusive, endExclusive) {
      let cursor = startInclusive;
      while (cursor && cursor !== endExclusive) {
        let tempNode = (
          /** @type {Node} */
          cursor
        );
        cursor = cursor.nextSibling;
        removeNode(ctx, tempNode);
      }
      return cursor;
    }
    function moveBeforeById(parentNode, id, after, ctx) {
      const selector = `[id="${CSS.escape(id)}"]`;
      const target = (
        /** @type {Element} - will always be found */
        // ctx.target.id unsafe because of form input shadowing
        // ctx.target could be a document fragment which doesn't have `getAttribute`
        ctx.target.getAttribute?.("id") === id && ctx.target || ctx.target.querySelector(selector) || ctx.pantry.querySelector(selector)
      );
      removeElementFromAncestorsIdMaps(target, ctx);
      moveBefore(parentNode, target, after);
      return target;
    }
    function removeElementFromAncestorsIdMaps(element, ctx) {
      const id = (
        /** @type {String} */
        element.getAttribute("id")
      );
      while (element = element.parentNode) {
        let idSet = ctx.idMap.get(element);
        if (idSet) {
          idSet.delete(id);
          if (!idSet.size) {
            ctx.idMap.delete(element);
          }
        }
      }
    }
    function moveBefore(parentNode, element, after) {
      if (parentNode.moveBefore) {
        try {
          parentNode.moveBefore(element, after);
        } catch (e) {
          parentNode.insertBefore(element, after);
        }
      } else {
        parentNode.insertBefore(element, after);
      }
    }
    return morphChildren3;
  })();
  const morphNode = /* @__PURE__ */ (function() {
    function morphNode2(oldNode, newContent, ctx) {
      if (ctx.ignoreActive && oldNode === ctx.doc.activeElement) {
        return null;
      }
      if (ctx.callbacks.beforeNodeMorphed(oldNode, newContent) === false) {
        return oldNode;
      }
      if (is.headElement(oldNode) && ctx.head.style === "none") {
      } else if (is.headElement(oldNode) && ctx.head.style !== "morph") {
        handleHeadElement(
          oldNode,
          /** @type {HTMLHeadElement} */
          newContent,
          ctx
        );
      } else {
        morphAttributes(oldNode, newContent, ctx);
        if (!ignoreValueOfActiveElement(oldNode, ctx)) {
          morphChildren2(ctx, oldNode, newContent);
        }
      }
      ctx.callbacks.afterNodeMorphed(oldNode, newContent);
      return oldNode;
    }
    function morphAttributes(oldNode, newNode, ctx) {
      let type = newNode.nodeType;
      if (type === 1) {
        const oldElt = (
          /** @type {Element} */
          oldNode
        );
        const newElt = (
          /** @type {Element} */
          newNode
        );
        const oldAttributes = oldElt.attributes;
        const newAttributes = newElt.attributes;
        for (const newAttribute of newAttributes) {
          if (oldElt.getAttribute(newAttribute.name) === newAttribute.value) {
            continue;
          }
          if (ignoreAttribute(newAttribute.name, oldElt, "update", ctx)) {
            continue;
          }
          oldElt.setAttributeNode(
            /** @type {Attr} */
            newAttribute.cloneNode()
          );
        }
        for (let i = oldAttributes.length - 1; 0 <= i; i--) {
          const oldAttribute = oldAttributes[i];
          if (!oldAttribute) continue;
          if (!newElt.hasAttribute(oldAttribute.name)) {
            if (ignoreAttribute(oldAttribute.name, oldElt, "remove", ctx)) {
              continue;
            }
            oldElt.removeAttribute(oldAttribute.name);
          }
        }
        if (!ignoreValueOfActiveElement(oldElt, ctx)) {
          syncInputValue(oldElt, newElt, ctx);
        }
      }
      if (type === 8 || type === 3) {
        if (oldNode.nodeValue !== newNode.nodeValue) {
          oldNode.nodeValue = newNode.nodeValue;
        }
      }
    }
    function syncInputValue(oldElement, newElement, ctx) {
      if (is.inputElement(oldElement) && is.inputElement(newElement) && newElement.type !== "file") {
        let newValue = newElement.value;
        let oldValue = oldElement.value;
        syncBooleanAttribute(oldElement, newElement, "checked", ctx);
        syncBooleanAttribute(oldElement, newElement, "disabled", ctx);
        if (!newElement.hasAttribute("value")) {
          if (!ignoreAttribute("value", oldElement, "remove", ctx)) {
            oldElement.value = "";
            oldElement.removeAttribute("value");
          }
        } else if (oldValue !== newValue) {
          if (!ignoreAttribute("value", oldElement, "update", ctx)) {
            oldElement.setAttribute("value", newValue);
            oldElement.value = newValue;
          }
        }
      } else if (is.optionElement(oldElement) && is.optionElement(newElement)) {
        syncBooleanAttribute(oldElement, newElement, "selected", ctx);
      } else if (is.textAreaElement(oldElement) && is.textAreaElement(newElement)) {
        let newValue = newElement.value;
        let oldValue = oldElement.value;
        if (ignoreAttribute("value", oldElement, "update", ctx)) {
          return;
        }
        if (newValue !== oldValue) {
          oldElement.value = newValue;
        }
        if (oldElement.firstChild && oldElement.firstChild.nodeValue !== newValue) {
          oldElement.firstChild.nodeValue = newValue;
        }
      }
    }
    function syncBooleanAttribute(oldElement, newElement, attributeName, ctx) {
      const newLiveValue = newElement[attributeName], oldLiveValue = oldElement[attributeName];
      if (newLiveValue !== oldLiveValue) {
        const ignoreUpdate = ignoreAttribute(
          attributeName,
          oldElement,
          "update",
          ctx
        );
        if (!ignoreUpdate) {
          oldElement[attributeName] = newElement[attributeName];
        }
        if (newLiveValue) {
          if (!ignoreUpdate) {
            oldElement.setAttribute(attributeName, "");
          }
        } else {
          if (!ignoreAttribute(attributeName, oldElement, "remove", ctx)) {
            oldElement.removeAttribute(attributeName);
          }
        }
      }
    }
    function ignoreAttribute(attr, element, updateType, ctx) {
      if (attr === "value" && ctx.ignoreActiveValue && element === ctx.doc.activeElement) {
        return true;
      }
      return ctx.callbacks.beforeAttributeUpdated(attr, element, updateType) === false;
    }
    function ignoreValueOfActiveElement(possibleActiveElement, ctx) {
      return !!ctx.ignoreActiveValue && possibleActiveElement === ctx.doc.activeElement && possibleActiveElement !== ctx.doc.body;
    }
    return morphNode2;
  })();
  function withHeadBlocking(ctx, oldNode, newNode, callback) {
    if (ctx.head.block && ctx.head.style !== "none") {
      const oldHead = oldNode.querySelector("head");
      const newHead = newNode.querySelector("head");
      if (oldHead && newHead) {
        const promises = handleHeadElement(oldHead, newHead, ctx);
        return Promise.all(promises).then(() => {
          const newCtx = Object.assign(ctx, {
            head: {
              block: false,
              style: "none"
            }
          });
          return callback(newCtx);
        });
      }
    }
    return callback(ctx);
  }
  function handleHeadElement(oldHead, newHead, ctx) {
    let added = [];
    let removed = [];
    let preserved = [];
    let nodesToAppend = [];
    let srcToNewHeadNodes = /* @__PURE__ */ new Map();
    for (const newHeadChild of newHead.children) {
      srcToNewHeadNodes.set(newHeadChild.outerHTML, newHeadChild);
    }
    for (const currentHeadElt of oldHead.children) {
      let inNewContent = srcToNewHeadNodes.has(currentHeadElt.outerHTML);
      let isReAppended = ctx.head.shouldReAppend(currentHeadElt);
      let isPreserved = ctx.head.shouldPreserve(currentHeadElt);
      if (inNewContent || isPreserved) {
        if (isReAppended) {
          removed.push(currentHeadElt);
        } else {
          srcToNewHeadNodes.delete(currentHeadElt.outerHTML);
          preserved.push(currentHeadElt);
        }
      } else {
        if (ctx.head.style === "append") {
          if (isReAppended) {
            removed.push(currentHeadElt);
            nodesToAppend.push(currentHeadElt);
          }
        } else {
          if (ctx.head.shouldRemove(currentHeadElt) !== false) {
            removed.push(currentHeadElt);
          }
        }
      }
    }
    nodesToAppend.push(...srcToNewHeadNodes.values());
    let promises = [];
    for (const newNode of nodesToAppend) {
      let newElt = (
        /** @type {ChildNode} */
        ctx.doc.createRange().createContextualFragment(newNode.outerHTML).firstChild
      );
      if (ctx.callbacks.beforeNodeAdded(newElt) !== false) {
        if ("href" in newElt && newElt.href || "src" in newElt && newElt.src) {
          let resolve;
          let promise = new Promise(function(_resolve) {
            resolve = _resolve;
          });
          newElt.addEventListener("load", function() {
            resolve();
          });
          promises.push(promise);
        }
        oldHead.appendChild(newElt);
        ctx.callbacks.afterNodeAdded(newElt);
        added.push(newElt);
      }
    }
    for (const removedElement of removed) {
      if (ctx.callbacks.beforeNodeRemoved(removedElement) !== false) {
        oldHead.removeChild(removedElement);
        ctx.callbacks.afterNodeRemoved(removedElement);
      }
    }
    ctx.head.afterHeadMorphed(oldHead, {
      added,
      kept: preserved,
      removed
    });
    return promises;
  }
  const createMorphContext = /* @__PURE__ */ (function() {
    function createMorphContext2(oldNode, newContent, config) {
      const { persistentIds, idMap } = createIdMaps(oldNode, newContent);
      const mergedConfig = mergeDefaults(config);
      const morphStyle = mergedConfig.morphStyle || "outerHTML";
      if (!["innerHTML", "outerHTML"].includes(morphStyle)) {
        throw `Do not understand how to morph style ${morphStyle}`;
      }
      if (morphStyle === "innerHTML" && !oldNode.append) {
        throw `Cannot morph the innerHTML of a ${oldNode.nodeName} node, as it cannot have children`;
      }
      const headStyle = mergedConfig.head.style || "merge";
      if (!["merge", "append", "morph", "none"].includes(headStyle)) {
        throw `Do not understand how to morph head style ${headStyle}`;
      }
      const doc = oldNode.ownerDocument;
      return {
        target: oldNode,
        newContent,
        doc,
        config: mergedConfig,
        morphStyle,
        ignoreActive: mergedConfig.ignoreActive,
        ignoreActiveValue: mergedConfig.ignoreActiveValue,
        restoreFocus: mergedConfig.restoreFocus,
        idMap,
        persistentIds,
        pantry: createPantry(doc),
        activeElementAndParents: createActiveElementAndParents(oldNode, doc),
        callbacks: mergedConfig.callbacks,
        head: mergedConfig.head
      };
    }
    function mergeDefaults(config) {
      let finalConfig = Object.assign({}, defaults);
      Object.assign(finalConfig, config);
      finalConfig.callbacks = Object.assign(
        {},
        defaults.callbacks,
        config.callbacks
      );
      finalConfig.head = Object.assign({}, defaults.head, config.head);
      return finalConfig;
    }
    function createPantry(doc) {
      const pantry = doc.createElement("div");
      pantry.hidden = true;
      doc.documentElement.append(pantry);
      return pantry;
    }
    function createActiveElementAndParents(oldNode, doc) {
      let activeElementAndParents = [];
      let elt = doc.activeElement;
      if (elt?.tagName !== "BODY" && oldNode.contains(elt)) {
        while (elt) {
          activeElementAndParents.push(elt);
          if (elt === oldNode) break;
          elt = elt.parentElement;
        }
      }
      return activeElementAndParents;
    }
    function findIdElements(root) {
      let elements = [];
      const rootElt = (
        /** @type {Partial<Element>} */
        root
      );
      for (const elt of rootElt.querySelectorAll?.("[id]") ?? []) {
        const id = elt.getAttribute("id");
        if (id) elements.push({ elt, id });
      }
      const rootId = rootElt.getAttribute?.("id");
      if (rootId)
        elements.push({ elt: (
          /** @type {Element} */
          root
        ), id: rootId });
      return elements;
    }
    function populateIdMapWithTree(idMap, persistentIds, root, elements) {
      for (const { elt, id } of elements) {
        if (persistentIds.has(id)) {
          let current = elt;
          while (current) {
            let idSet = idMap.get(current);
            if (idSet == null) {
              idSet = /* @__PURE__ */ new Set();
              idMap.set(current, idSet);
            }
            idSet.add(id);
            if (current === root) break;
            current = current.parentElement;
          }
        }
      }
    }
    function createIdMaps(oldContent, newContent) {
      const oldIdElements = findIdElements(oldContent);
      const newIdElements = findIdElements(newContent);
      const persistentIds = createPersistentIds(oldIdElements, newIdElements);
      let idMap = /* @__PURE__ */ new Map();
      populateIdMapWithTree(idMap, persistentIds, oldContent, oldIdElements);
      const newRoot = newContent.__idiomorphRoot || newContent;
      populateIdMapWithTree(idMap, persistentIds, newRoot, newIdElements);
      return { persistentIds, idMap };
    }
    function createPersistentIds(oldIdElements, newIdElements) {
      let duplicateIds = /* @__PURE__ */ new Set();
      let oldIdTagNameMap = /* @__PURE__ */ new Map();
      for (const { elt, id } of oldIdElements) {
        if (oldIdTagNameMap.has(id)) {
          duplicateIds.add(id);
        } else {
          oldIdTagNameMap.set(id, elt.tagName);
        }
      }
      let persistentIds = /* @__PURE__ */ new Set();
      for (const { elt, id } of newIdElements) {
        if (persistentIds.has(id)) {
          duplicateIds.add(id);
        } else if (oldIdTagNameMap.get(id) === elt.tagName) {
          persistentIds.add(id);
        }
      }
      for (const id of duplicateIds) {
        persistentIds.delete(id);
      }
      if (duplicateIds.size) {
        console.warn(
          "[Warning] duplicate ids found during morph, state loss within these elements is possible:",
          Array.from(duplicateIds)
        );
      }
      return persistentIds;
    }
    return createMorphContext2;
  })();
  const { normalizeElement, normalizeParent } = /* @__PURE__ */ (function() {
    const generatedByIdiomorph = /* @__PURE__ */ new WeakSet();
    function normalizeElement2(content) {
      if (is.document(content)) {
        return content.documentElement;
      } else {
        return (
          /** @type {Element} */
          content
        );
      }
    }
    function normalizeParent2(newContent) {
      if (newContent == null) {
        return document.createElement("div");
      } else if (typeof newContent === "string") {
        return normalizeParent2(parseContent(newContent));
      } else if (generatedByIdiomorph.has(
        /** @type {Element} */
        newContent
      )) {
        return (
          /** @type {Element} */
          newContent
        );
      } else if (is.node(newContent)) {
        if (newContent.parentNode) {
          return (
            /** @type {any} */
            new SlicedParentNode(newContent)
          );
        } else {
          const dummyParent = document.createElement("div");
          dummyParent.append(newContent);
          return dummyParent;
        }
      } else {
        const dummyParent = document.createElement("div");
        for (const elt of [...newContent]) {
          dummyParent.append(elt);
        }
        return dummyParent;
      }
    }
    class SlicedParentNode {
      /** @param {Node} node */
      constructor(node) {
        this.originalNode = node;
        this.realParentNode = /** @type {Element} */
        node.parentNode;
        this.previousSibling = node.previousSibling;
        this.nextSibling = node.nextSibling;
      }
      /** @returns {Node[]} */
      get childNodes() {
        const nodes = [];
        let cursor = this.previousSibling ? this.previousSibling.nextSibling : this.realParentNode.firstChild;
        while (cursor && cursor != this.nextSibling) {
          nodes.push(cursor);
          cursor = cursor.nextSibling;
        }
        return nodes;
      }
      /**
       * @param {string} selector
       * @returns {Element[]}
       */
      querySelectorAll(selector) {
        return this.childNodes.reduce(
          (results, node) => {
            if (is.element(node)) {
              if (node.matches(selector)) results.push(node);
              const nodeList = node.querySelectorAll(selector);
              for (let i = 0; i < nodeList.length; i++) {
                results.push(nodeList[i]);
              }
            }
            return results;
          },
          /** @type {Element[]} */
          []
        );
      }
      /**
       * @param {Node} node
       * @param {Node} referenceNode
       * @returns {Node}
       */
      insertBefore(node, referenceNode) {
        return this.realParentNode.insertBefore(node, referenceNode);
      }
      /**
       * @param {Node} node
       * @param {Node} referenceNode
       * @returns {Node}
       */
      moveBefore(node, referenceNode) {
        return this.realParentNode.moveBefore(node, referenceNode);
      }
      /**
       * for later use with populateIdMapWithTree to halt upwards iteration
       * @returns {Node}
       */
      get __idiomorphRoot() {
        return this.originalNode;
      }
    }
    function parseContent(newContent) {
      let parser = new DOMParser();
      let contentWithSvgsRemoved = newContent.replace(
        /<svg(\s[^>]*>|>)([\s\S]*?)<\/svg>/gim,
        ""
      );
      if (contentWithSvgsRemoved.match(/<\/html>/) || contentWithSvgsRemoved.match(/<\/head>/) || contentWithSvgsRemoved.match(/<\/body>/)) {
        let content = parser.parseFromString(newContent, "text/html");
        content.doctype?.remove();
        if (contentWithSvgsRemoved.match(/<\/html>/)) {
          generatedByIdiomorph.add(content);
          return content;
        } else {
          let htmlElement = content.firstChild;
          if (htmlElement) {
            generatedByIdiomorph.add(htmlElement);
          }
          return htmlElement;
        }
      } else {
        let responseDoc = parser.parseFromString(
          "<body><template>" + newContent + "</template></body>",
          "text/html"
        );
        let content = (
          /** @type {HTMLTemplateElement} */
          responseDoc.body.querySelector("template").content
        );
        generatedByIdiomorph.add(content);
        return content;
      }
    }
    return { normalizeElement: normalizeElement2, normalizeParent: normalizeParent2 };
  })();
  const is = /* @__PURE__ */ (function() {
    const element = (value) => value instanceof Element || value?.nodeType === Node.ELEMENT_NODE;
    const htmlElement = (value, localName) => element(value) && value.localName === localName && value.namespaceURI === "http://www.w3.org/1999/xhtml";
    return {
      element,
      /** @param {unknown} value @returns {value is Node} */
      node: (value) => value instanceof Node || typeof /** @type {any} */
      value?.nodeType === "number",
      /** @param {Node | null | undefined} value @returns {value is Document} */
      document: (value) => value instanceof Document || value?.nodeType === Node.DOCUMENT_NODE,
      /** @param {Node | null | undefined} value @returns {value is HTMLTemplateElement} */
      templateElement: (value) => htmlElement(value, "template"),
      /** @param {Node | null | undefined} value @returns {value is HTMLHeadElement} */
      headElement: (value) => htmlElement(value, "head"),
      /** @param {Node | null | undefined} value @returns {value is HTMLInputElement} */
      inputElement: (value) => htmlElement(value, "input"),
      /** @param {Node | null | undefined} value @returns {value is HTMLOptionElement} */
      optionElement: (value) => htmlElement(value, "option"),
      /** @param {Node | null | undefined} value @returns {value is HTMLTextAreaElement} */
      textAreaElement: (value) => htmlElement(value, "textarea")
    };
  })();
  return {
    morph,
    defaults
  };
})();

// src/hosts/dom/dom.ts
function html2(strings, ...values) {
  return html(compact(strings), ...values);
}
function fragment(strings, ...values) {
  return html.fragment(compact(strings), ...values);
}
function svg2(strings, ...values) {
  return svg(compact(strings), ...values);
}
function classes(...names) {
  return names.filter(Boolean).join(" ");
}
function morphChildren(live, next) {
  const roots = Array.isArray(next) ? next : next instanceof DocumentFragment ? [...next.childNodes] : [next];
  const byLabel = takeHandlersOff(roots);
  const callbacks = {
    // an element that stays loses its handlers: those it should have now come with the attribute
    beforeNodeMorphed: (old) => {
      if (old instanceof HTMLElement) for (const name of HANDLERS) old[name] = null;
      return true;
    }
  };
  Idiomorph.morph(live, roots, { morphStyle: "innerHTML", ignoreActiveValue: true, callbacks });
  for (const element of live.querySelectorAll(`[${LABEL}]`)) {
    Object.assign(element, byLabel.get(element.getAttribute(LABEL)));
    element.removeAttribute(LABEL);
  }
}
var HANDLERS = ["onclick", "ondblclick", "onpointerdown", "onpointermove", "onpointerup", "onpointercancel", "onpointerleave", "onchange", "oninput", "onkeydown", "oncontextmenu"];
var LABEL = "data-handlers";
function takeHandlersOff(roots) {
  const byLabel = /* @__PURE__ */ new Map();
  for (const root of roots) {
    if (!(root instanceof Element)) continue;
    for (const element of [root, ...root.querySelectorAll("*")]) {
      const handlers = handlersOf(element);
      if (!Object.keys(handlers).length) continue;
      element.setAttribute(LABEL, String(byLabel.size));
      byLabel.set(String(byLabel.size), handlers);
    }
  }
  return byLabel;
}
function handlersOf(element) {
  return Object.fromEntries(HANDLERS.flatMap((name) => element[name] ? [[name, element[name]]] : []));
}
var compacted = /* @__PURE__ */ new WeakMap();
function compact(strings) {
  const known = compacted.get(strings);
  if (known) return known;
  const raw = strings.raw.map(withoutLineBreaks);
  const made = Object.assign([...raw], { raw });
  compacted.set(strings, made);
  return made;
}
function withoutLineBreaks(text) {
  if (/^\s*$/.test(text)) return text.includes("\n") ? "" : text;
  return text.replace(/>\n\s*/g, ">").replace(/\n\s*</g, "<").replace(/\n\s*/g, " ");
}

// src/hosts/device-storage/device-storage.ts
function kept(key) {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}
function keep(key, value) {
  try {
    if (value === null) localStorage.removeItem(key);
    else localStorage.setItem(key, value);
  } catch {
  }
}

// src/extensions/alarms/model/alarms.ts
function alarmLines(state, noteSeen = false) {
  const { mes: mes2, beat: beat2 } = state.live;
  const black = mes2[fadedToBlack(state) ?? -1];
  const problems = mes2.flatMap((me) => [...me.error ? [`stopped: ${me.error}`] : [], ...me.warnings].map((problem) => `${me.name}: ${problem}`));
  const deaf = beat2.input && (beat2.error || beat2.silent);
  return [
    ...black ? [`${black.name} is faded to black (FTB)`] : [],
    ...state.show.setupOffAir ? ["the DeckLink wizard is running (Routing): the DeckLink outputs are off air until it ends"] : [],
    ...problems,
    ...state.sound.now.warnings,
    ...deaf ? [`no sound from “${beat2.input}”`] : [],
    ...state.show.startNote && !noteSeen ? [state.show.startNote] : []
  ];
}
function startNoteKey({ show: show2 }) {
  return show2.startNote ? `${show2.build}
${show2.startNote}` : null;
}
function fadedToBlack(state) {
  return indexOrNull(state.live.mes.findIndex((me) => me.fadeToBlack.on || me.fadeToBlack.level > 0));
}
function wrongRate(state) {
  const index = state.live.mes.findIndex((me2) => me2.displayFit);
  const me = state.live.mes[index];
  return me?.displayFit ? { me: index, fps: Number(me.frameRate.toFixed(2)), hz: Math.round(me.displayFit.hz) } : null;
}
function secondsToRetry(state) {
  const waits = state.live.mes.filter((me) => me.down.length).map((me) => me.retryIn === "now" ? 0 : me.retryIn.after);
  return waits.length ? Math.min(...waits) : null;
}
function indexOrNull(index) {
  return index < 0 ? null : index;
}

// src/extensions/alarms/alarms.ts
var SEEN_NOTE = "alarms.seenStartNote";
var alarms = {
  id: "alarms",
  activate({ show: show2, window: window3, subscriptions }) {
    const count2 = html2`<b class="alarm__count"></b>`;
    const first = html2`<span class="alarm__text"></span>`;
    const button3 = html2`<button class="alarm opens" hidden onclick=${() => window3.openFlyout(button3, panel)}>${count2}${first}</button>`;
    const panel = html2`<div class="alarm-panel"></div>`;
    const retry = new Retry(window3, () => draw());
    const draw = () => {
      const lines2 = alarmLines(show2.state, isNoteSeen(show2));
      button3.hidden = lines2.length === 0;
      count2.textContent = lines2.length > 1 ? `${lines2.length}` : "";
      first.textContent = lines2[0] ?? "";
      if (!lines2.length && panel.isConnected) window3.closeFlyout();
      morphChildren(panel, [html2`<div>${lines2.map((line) => html2`<div class="alarm-panel__line">${line}</div>`)}</div>`, ...remedies(show2, retry, draw)]);
    };
    subscriptions.push(window3.addTo("topbar", button3, 90), show2.onDidChange(["show", "live", "sound"], draw));
    draw();
  }
};
function isNoteSeen(show2) {
  const key = startNoteKey(show2.state);
  return key === null || kept(SEEN_NOTE) === key;
}
function remedies(show2, retry, draw) {
  const black = fadedToBlack(show2.state);
  const rate = wrongRate(show2.state);
  const seconds2 = secondsToRetry(show2.state);
  const button3 = (text, hint, act) => html2`<button class="alarm-panel__button" title=${hint} onclick=${act}>${text}</button>`;
  const retryButton = button3("try now", "an ME's DeckLink outputs restart together: black for about a second", () => void retry.now());
  retryButton.disabled = retry.running;
  return [
    ...black === null ? [] : [button3("fade up", null, () => show2.send({ me: black, do: "fadeToBlack", on: false }))],
    ...rate === null ? [] : [
      button3(`display → ${rate.fps} Hz`, "the output display goes black for a moment", () => show2.send({ do: "displayRate", me: rate.me })),
      button3(`show → ${rate.hz} fps`, 'until the switcher ends; for good: "frameRate" in show.json', () => show2.send({ do: "showRate", me: rate.me }))
    ],
    ...seconds2 === null ? [] : [html2`<span class="alarm-panel__countdown">${seconds2 > 0 ? `trying again in ${seconds2} s` : "trying again now…"}</span>`, retryButton],
    ...isNoteSeen(show2) ? [] : [button3("seen", "the start note goes", () => {
      keep(SEEN_NOTE, startNoteKey(show2.state));
      draw();
    })]
  ];
}
var Retry = class {
  #window;
  #changed;
  /** They are being tried (the button waits). */
  running = false;
  constructor(window3, changed) {
    this.#window = window3;
    this.#changed = changed;
  }
  async now() {
    this.#set(true);
    try {
      const answer = await postJson("/api/retry", null);
      if (!answer.ok) this.#window.showMessage(`not tried: ${answer.error}`);
    } catch {
      this.#window.showMessage("switcher not reachable");
    }
    this.#set(false);
  }
  #set(running) {
    this.running = running;
    this.#changed();
  }
};

// src/core/params/params.ts
var INTENSITY = "@audio";
function isRanged(param) {
  return param.kind === "float" && param.min !== null && param.max !== null && param.max > param.min;
}
function hasFader(param) {
  return isRanged(param) || param.kind === "color";
}

// src/core/scenes/scenes.ts
function sceneById(state, id) {
  return state.show.scenes.find((scene) => scene.id === id);
}
function nameOf(state, id) {
  const scene = sceneById(state, id);
  return scene?.look.name || scene?.name || id;
}
function restartOf(scene) {
  return scene.look.autoRestart ?? scene.autoRestart;
}
function saveLook(show2, scene, look2) {
  show2.change(lookIn(scene.id), look2, { do: "setLook", scene: scene.id, look: look2 });
}
function selectedScene(state) {
  return sceneById(state, state.show.selected);
}
function selectScene(show2, id) {
  show2.change(SELECTED, id, { do: "select", scene: id });
}
function controlsOf(state, id) {
  return state.controls[id] ?? {};
}
function valueNow(state, id, param) {
  return state.live.scenes[id]?.animationValues?.[param.name] ?? controlsOf(state, id).values?.[param.name] ?? param.default;
}
function setValue(show2, id, name, value) {
  show2.sendSoon(`${id}
${name}`, { scene: id, do: "setValue", name, value });
}
function sendToScene(show2, scene, command) {
  show2.send({ scene, ...command });
}
function isOnAir(state, id) {
  return state.live.mes.some((me) => {
    const mixingIn = me.transitionPosition != null && me.preview?.scene === id;
    return mixingIn || me.program?.scene === id || me.dsks.some((dsk) => dsk.source === id && dsk.level > 0);
  });
}
var SELECTED = {
  key: "selected",
  of: (state) => state.show.selected,
  with: (state, selected) => ({ ...state, show: { ...state.show, selected } })
};
var lookIn = (id) => ({
  key: `look ${id}`,
  of: (state) => sceneById(state, id)?.look,
  with: (state, look2) => {
    const scenes = state.show.scenes.map((scene) => scene.id === id && look2 ? { ...scene, look: look2 } : scene);
    return { ...state, show: { ...state.show, scenes } };
  }
});

// src/core/values/values.ts
function clamp01(x) {
  return Math.min(1, Math.max(0, x));
}
function toHex(color) {
  const channel = (k) => Math.round(clamp01(color?.[k] ?? 0) * 255).toString(16).padStart(2, "0");
  return `#${channel(0)}${channel(1)}${channel(2)}`;
}
function fromHex(hex, alpha = 1) {
  const channel = (at) => parseInt(hex.slice(at, at + 2), 16) / 255;
  return [channel(1), channel(3), channel(5), alpha];
}
function isLight(color) {
  return 0.299 * color[0] + 0.587 * color[1] + 0.114 * color[2] > 0.55;
}
function percent(x) {
  return `${Math.round(x * 100)} %`;
}
function formatValue(value) {
  const size = Math.abs(value);
  return value.toFixed(size >= 100 ? 0 : size >= 10 ? 1 : 2);
}

// src/hosts/widgets/widgets.ts
function segmented(choices, chosen, choose) {
  const buttons2 = choices.map(([value, label3, hint]) => {
    const isChosen = value === chosen;
    return html2`<button class=${classes("segmented__button", isChosen && "segmented__button--chosen")} title=${hint ?? null} aria-pressed=${String(isChosen)} onclick=${() => choose(value)}>${label3}</button>`;
  });
  return html2`<div class="segmented">${buttons2}</div>`;
}
function stepper(value, steps2) {
  return html2`<div class="stepper">
    <button class="stepper__button" onclick=${steps2.less}>−</button>
    <div class="stepper__value">${value}</div>
    <button class="stepper__button" onclick=${steps2.more}>+</button>
  </div>`;
}
function numberInput(range, value, onValue) {
  const { min, max } = range;
  const changed = (event) => {
    const input = event.target;
    fillTrack(input);
    const typed = parseFloat(input.value);
    if (Number.isFinite(typed)) onValue(typed);
  };
  if (min === null || max === null || max <= min) return html2`<input class="field" type="number" step="any" value=${value} oninput=${changed}>`;
  const slider = html2`<input type="range" min=${min} max=${max} step=${(max - min) / 1e3} value=${value} oninput=${changed}>`;
  fillTrack(slider);
  return slider;
}
function fillTrack(slider) {
  if (slider.type !== "range") return;
  const min = Number(slider.min);
  const share = clamp01((Number(slider.value) - min) / (Number(slider.max) - min)) || 0;
  slider.style.setProperty("--p", String(share));
}
function nameField(value, usual, save) {
  const leaveOnEnter = (event) => {
    if (event.key === "Enter") event.target.blur();
  };
  const changed = (event) => {
    const name = event.target.value.trim();
    setTimeout(() => save(name), 250);
  };
  return html2`<input class="field name-field" type="text" maxlength="60" placeholder=${usual} value=${value} enterkeyhint="done" onkeydown=${leaveOnEnter} onchange=${changed}>`;
}
function onPress(button3, act) {
  button3.addEventListener("pointerdown", (event) => {
    if (event.button === 0) act();
  });
  button3.addEventListener("click", (event) => {
    if (event.detail === 0) act();
  });
}
var HOLD_MS = 600;
function holdButton(label3, act) {
  let timer;
  const letGo = () => {
    clearTimeout(timer);
    timer = void 0;
    button3.classList.remove("hold-button--holding");
  };
  const hold = () => {
    letGo();
    act.hold();
    button3.classList.add("hold-button--stored");
    setTimeout(() => button3.classList.remove("hold-button--stored"), 300);
  };
  const press = (event) => {
    event.preventDefault();
    button3.classList.add("hold-button--holding");
    timer = setTimeout(hold, HOLD_MS);
  };
  const release = () => {
    const tapped = timer !== void 0;
    letGo();
    if (tapped) act.tap();
  };
  const noMenu = (event) => event.preventDefault();
  const button3 = html2`<button class="hold-button" title="tap: recall · hold: store" onpointerdown=${press} onpointerup=${release} onpointerleave=${letGo} onpointercancel=${letGo} oncontextmenu=${noMenu}>${label3}</button>`;
  return button3;
}

// src/extensions/animations/model/animation.ts
var MODES = [["fixed", "fixed"], ["beat", "♩ beat"], ["audio", "≋ audio"]];
var BEATS = [[0.25, "1/4"], [0.5, "1/2"], [1, "1"], [2, "2"], [4, "4"], [8, "8"], [16, "16"]];
var BANDS = [["bass", "bass"], ["mid", "mid"], ["high", "high"], ["all", "all"]];
var CURVES = [
  ["sine", "sine"],
  ["triangle", "triangle"],
  ["square", "on / off"],
  ["up", "ramp up"],
  ["down", "ramp down"],
  ["hit", "hit"],
  ["random", "random value"],
  ["randomCurve", "random curve"]
];
function curvesFor(param) {
  if (param.kind !== "color") return CURVES;
  return [...CURVES.map(([curve2, label3]) => [curve2, curve2 === "random" ? "random between" : label3]), ["randomColor", "any colour"]];
}
function movesFor(param) {
  const isColor2 = param.kind === "color";
  const moves = [["level", "with the level"], ["switch", "hit: switch"], ["random", isColor2 ? "hit: random between" : "hit: random"]];
  return isColor2 ? [...moves, ["randomColor", "hit: any colour"]] : moves;
}
function animationText(animation) {
  if (animation.mode === "beat") {
    const curve2 = animation.curve === "randomColor" ? "any colour" : labelOf(CURVES, animation.curve);
    return `♩ ${curve2} · ${labelOf(BEATS, animation.beats)}`;
  }
  const hits = animation.each === "level" ? "" : animation.each === "switch" ? " · switch" : " · random";
  return `≋ ${animation.band}${hits}`;
}
function inMode(mode, before, param, value) {
  if (mode === "fixed") return null;
  const isColor2 = param.kind === "color";
  const kept3 = before ? { from: before.from, to: before.to, soft: before.soft } : { ...startingEnds(param, value), soft: false };
  if (mode === "beat") return { mode, curve: isColor2 ? "randomColor" : "sine", beats: isColor2 ? 1 : 4, ...kept3 };
  return { mode, band: "bass", each: isColor2 ? "randomColor" : "level", ...kept3 };
}
function steps(animation) {
  if (animation.mode === "audio") return animation.each !== "level";
  return animation.curve === "random" || animation.curve === "randomColor";
}
function hasEnds(animation) {
  return (animation.mode === "beat" ? animation.curve : animation.each) !== "randomColor";
}
function startingEnds(param, value) {
  if (param.kind === "color") return colorEnds(value);
  const from2 = Number(value) || 0;
  const range = param.kind === "float" ? param : { min: null, max: null };
  const min = range.min ?? Math.min(0, from2);
  const max = range.max ?? (Math.max(from2 * 2, 0) || 1);
  return { from: from2, to: max - from2 >= from2 - min ? max : min };
}
function colorEnds(value) {
  const color = Array.isArray(value) ? value : [];
  const [red, green, blue] = [0, 1, 2].map((k) => color[k] ?? 0);
  const alpha = color[3] ?? 1;
  return { from: [red, green, blue, alpha], to: [1 - red, 1 - green, 1 - blue, alpha] };
}
function labelOf(options, value) {
  return options.find(([each]) => each === value)?.[1] ?? String(value);
}

// src/extensions/animations/animation-editor.ts
var AnimationEditor = class {
  element = html2`<div class="animation-editor"></div>`;
  #edited;
  #animation;
  constructor(edited) {
    this.#edited = edited;
    this.#animation = edited.animation;
    this.#draw();
  }
  #draw() {
    const { param, value } = this.#edited;
    const animation = this.#animation;
    const setMode = (mode) => this.#choose(inMode(mode, this.#animation, param, value));
    this.element.replaceChildren(fragment`<h4>${param.label}</h4>${segmented(MODES, animation?.mode ?? "fixed", setMode)}${animation ? this.#choices(animation) : null}`);
  }
  #choices(animation) {
    const jumps2 = steps(animation);
    return fragment`${animation.mode === "beat" ? this.#beatChoices(animation) : this.#soundChoices(animation)}
      ${jumps2 ? this.#row("change", [[false, "hard"], [true, "soft"]], animation.soft, (soft) => ({ ...animation, soft })) : null}
      ${hasEnds(animation) ? fragment`<h4>between</h4><div class="animation-editor__ends">${this.#end("from")}${this.#end("to")}</div>` : null}`;
  }
  #beatChoices(animation) {
    return fragment`${this.#row("curve", curvesFor(this.#edited.param), animation.curve, (curve2) => ({ ...animation, curve: curve2 }))}
      ${this.#row("beats", BEATS, animation.beats, (beats) => ({ ...animation, beats }))}`;
  }
  #soundChoices(animation) {
    return fragment`${this.#row("sound", BANDS, animation.band, (band) => ({ ...animation, band }))}
      ${this.#row("it moves", movesFor(this.#edited.param), animation.each, (each) => ({ ...animation, each }))}`;
  }
  /** A title and a row of buttons; `chosenAs`: the animation with that choice. */
  #row(title, options, chosen, chosenAs) {
    return fragment`<h4>${title}</h4>${segmented(options, chosen, (value) => this.#choose(withEndsOf(chosenAs(value), this.#animation)))}`;
  }
  #end(end) {
    const now = this.#animation[end];
    return Array.isArray(now) ? this.#colorEnd(end, now) : this.#numberEnd(end, now);
  }
  #colorEnd(end, color) {
    const picked = (event) => this.#setEnd(end, fromHex(event.target.value, color[3]));
    return fragment`<span>${end}</span><input class="animation-editor__color" type="color" value=${toHex(color)} oninput=${picked}>`;
  }
  #numberEnd(end, value) {
    const { param } = this.#edited;
    const label3 = html2`<span>${end} ${formatValue(value)}</span>`;
    const input = numberInput(param.kind === "float" ? param : { min: null, max: null }, value, (value2) => {
      label3.textContent = `${end} ${formatValue(value2)}`;
      this.#setEnd(end, value2);
    });
    input.classList.add("animation-editor__number");
    return fragment`${label3}${input}`;
  }
  #setEnd(end, value) {
    this.#animation = { ...this.#animation, [end]: value };
    this.#edited.onChange(this.#animation);
  }
  #choose(animation) {
    this.#animation = animation;
    this.#edited.onChange(animation);
    this.#draw();
    this.#edited.onDraw();
  }
};
function withEndsOf(animation, now) {
  return now ? { ...animation, from: now.from, to: now.to } : animation;
}

// src/extensions/animations/animations.ts
var animations = {
  id: "animations",
  activate({ show: show2, window: window3, controls, subscriptions }) {
    subscriptions.push(
      controls.registerControlExtra((scene, param) => {
        if (param.name === INTENSITY) return { element: html2`<span class="animation-button__intensity">intensity</span>`, sync: () => {
        } };
        return param.kind === "float" || param.kind === "color" ? animationButton({ show: show2, window: window3 }, scene, param) : null;
      })
    );
  }
};
function animationButton({ show: show2, window: window3 }, scene, param) {
  const isWide = hasFader(param);
  const still = isWide ? "♩ beat" : "♩";
  const button3 = html2`<button class=${classes("animation-button opens", isWide && "animation-button--wide")} title="fixed, or follow the beat or the sound"
    onclick=${() => openEditor({ show: show2, window: window3 }, { scene, param, button: button3 })}>${still}</button>`;
  const sync = () => {
    const animation = animationOf(show2, scene, param);
    const text = animation ? animationText(animation) : still;
    if (button3.textContent !== text) button3.textContent = text;
    button3.classList.toggle("animation-button--on", !!animation);
  };
  return { element: button3, sync };
}
function openEditor({ show: show2, window: window3 }, { scene, param, button: button3 }) {
  const editor = new AnimationEditor({
    param,
    animation: animationOf(show2, scene, param),
    value: controlsOf(show2.state, scene.id).values?.[param.name] ?? param.default,
    // (at most once a frame: an end is dragged)
    onChange: (animation) => show2.sendSoon(`${scene.id}
${param.name}
animation`, { scene: scene.id, do: "setAnimation", name: param.name, animation }),
    onDraw: () => flyout?.place()
  });
  const flyout = window3.openFlyout(button3, editor.element);
  if (flyout) closeWithScene(show2, scene.id, flyout);
}
function closeWithScene(show2, scene, flyout) {
  const following = show2.onDidChange(["show"], () => {
    if (show2.state.show.selected !== scene) flyout.close();
  });
  flyout.onDidClose(() => following.dispose());
}
function animationOf(show2, scene, param) {
  return controlsOf(show2.state, scene.id).animations?.[param.name] ?? null;
}

// src/extensions/apc/apc.ts
var apc = {
  id: "apc",
  activate({ show: show2, window: window3, subscriptions }) {
    const line = html2`<div class="apc" hidden></div>`;
    const draw = () => {
      const { device, me, bank, firstColumn } = show2.state.live.controller;
      line.hidden = !device;
      line.textContent = `APC · ${me} · bank ${bank + 1}${firstColumn ? ` · ${firstColumn + 1} to ${firstColumn + 8}` : ""}`;
    };
    subscriptions.push(window3.addTo("menu", line, 40), show2.onDidChange(["live"], draw));
    draw();
  }
};

// src/core/arrangement/arrangement.ts
function rowsOf(me) {
  return [...me.dsks.map((_, k) => `dsk${k + 1}`), "pgm", "pvw"];
}
function isDskRow(row6) {
  return row6.startsWith("dsk");
}
function dskIndex(row6) {
  return Number(row6.slice(3)) - 1;
}
function rowLabel(row6) {
  return isDskRow(row6) ? `DSK ${row6.slice(3)}` : row6.toUpperCase();
}
function isVisible(arrangement, me, row6, scene) {
  const settingRow = row6 === "pgm" ? "pvw" : row6;
  const own = arrangement.buttons[me.name]?.[settingRow]?.[scene.id];
  const forAll = arrangement.buttons["*"]?.[settingRow]?.[scene.id];
  return own ?? forAll ?? isDskRow(settingRow) === (scene.look.role === "key");
}
function columnsInOrder(state, group) {
  const { scenes, arrangement } = state.show;
  const indexOf = new Map(scenes.map((scene, i) => [scene.id, i]));
  const ordered = new Set(arrangement.order.flatMap((id) => indexOf.get(id) ?? []));
  scenes.forEach((_, i) => ordered.add(i));
  return [...ordered].filter((i) => group === void 0 || scenes[i].group === group);
}
function saveArrangement(show2, next) {
  const { scenes } = show2.state.show;
  const order = next.order.length ? next.order : columnsInOrder(show2.state).map((i) => scenes[i].id);
  const arrangement = { ...next, order };
  show2.change(ARRANGEMENT, arrangement, { do: "setArrangement", arrangement });
}
var ARRANGEMENT = {
  key: "arrangement",
  of: (state) => state.show.arrangement,
  with: (state, arrangement) => ({ ...state, show: { ...state.show, arrangement } })
};

// src/hosts/window/insert-in-order.ts
function insertInOrder(parent, element, order) {
  element.dataset.order = String(order);
  const next = [...parent.children].find((child) => Number(child.dataset.order ?? -Infinity) > order);
  parent.insertBefore(element, next ?? null);
}

// src/hosts/window/flyouts.ts
var MARGIN = 8;
var GAP = 6;
var Flyouts = class {
  #open = null;
  constructor() {
    document.addEventListener("pointerdown", (event) => this.#onPress(event.target), true);
    document.addEventListener("keydown", (event) => this.#onKey(event), true);
  }
  get isOpen() {
    return this.#open !== null;
  }
  open(anchor, content) {
    const again = this.#open?.anchor === anchor;
    this.close();
    if (again) return null;
    const at = anchor.getBoundingClientRect();
    const element = html2`<div class="flyout">${content}</div>`;
    const closed = new EventEmitter();
    const flyout = { element, onDidClose: closed.event, place: () => place(element, at), close: () => this.#open?.flyout === flyout && this.close() };
    this.#open = { flyout, anchor, closed };
    anchor.classList.add("opens--open");
    document.body.append(element);
    flyout.place();
    return flyout;
  }
  close() {
    const open2 = this.#open;
    if (!open2) return;
    this.#open = null;
    open2.anchor.classList.remove("opens--open");
    open2.flyout.element.remove();
    open2.closed.fire();
  }
  #onPress(target) {
    if (!this.#open) return;
    const { flyout, anchor } = this.#open;
    if (!flyout.element.contains(target) && !anchor.contains(target)) this.close();
  }
  /** Escape closes it, and does nothing else then. */
  #onKey(event) {
    if (!this.#open || event.key !== "Escape" || isField(event.target)) return;
    event.stopPropagation();
    this.close();
  }
};
function isField(target) {
  return target instanceof HTMLElement && ["INPUT", "SELECT", "TEXTAREA"].includes(target.tagName);
}
function place(element, at) {
  const { offsetWidth: width, offsetHeight: height } = element;
  const left = at.left < innerWidth / 2 ? at.left : at.right - width;
  element.style.left = `${Math.max(MARGIN, Math.min(innerWidth - width - MARGIN, left))}px`;
  const below = at.bottom + GAP;
  const above = at.top - GAP - height;
  const lowest = innerHeight - MARGIN - height;
  element.style.top = `${below <= lowest ? below : above >= MARGIN ? above : Math.max(MARGIN, lowest)}px`;
}

// src/hosts/divider/divider.ts
function divider({ begin, reset }) {
  const bar = html2`<div class="divider" title="Drag: height" ondblclick=${reset}><span class="divider__grip"></span></div>`;
  let held = null;
  bar.onpointerdown = (event) => {
    bar.setPointerCapture(event.pointerId);
    held = { y: event.clientY, follow: begin() };
    bar.classList.add("divider--held");
  };
  bar.onpointermove = (event) => held?.follow(event.clientY - held.y);
  bar.onpointerup = bar.onpointercancel = () => {
    held = null;
    bar.classList.remove("divider--held");
  };
  return bar;
}

// src/hosts/window/live-screen.ts
var LOWEST = 0.45;
var HIGHEST = 2.5;
var LOWEST_FADER = 64;
var DESK_FRAME = 24;
var KEPT = "cn-rows";
var LiveScreen = class {
  grid = html2`<div class="live__grid"></div>`;
  side = html2`<div class="live__side"><span class="live__side-space" data-order="50"></span></div>`;
  desk = html2`<div class="live__desk"></div>`;
  #divider = divider({
    begin: () => {
      const from2 = { rows: this.#shown, perRow: this.#stretchable() };
      return (down) => this.#want(from2.rows + down / from2.perRow);
    },
    reset: () => this.#want(1)
  });
  element = html2`<div class="live"><div class="live__deck">${this.grid}${this.side}</div>${this.#divider}${this.desk}</div>`;
  /** as chosen by hand (kept on this device) */
  #wanted = clampRows(Number(kept(KEPT)) || 1);
  #shown = 0;
  constructor() {
    this.#show(this.#wanted);
    if (typeof ResizeObserver !== "undefined") new ResizeObserver(() => this.fitRows()).observe(this.desk);
  }
  fitRows() {
    if (this.desk.clientHeight) this.#show(Math.min(this.#wanted, this.#highest()));
  }
  #show(rows) {
    if (Math.abs(rows - this.#shown) < 2e-3) return;
    this.#shown = rows;
    document.documentElement.style.setProperty("--rows", rows.toFixed(3));
  }
  #want(rows) {
    this.#wanted = Math.min(clampRows(rows), this.#highest());
    this.#show(this.#wanted);
    keep(KEPT, this.#wanted.toFixed(3));
  }
  /** The height of the rows that stretch, at their own size (px): the grid marks their labels with `data-stretches`. */
  #stretchable() {
    const labels2 = [...this.grid.querySelectorAll("[data-stretches]")];
    return Math.max(1, labels2.reduce((sum, label3) => sum + label3.offsetHeight, 0) / this.#shown);
  }
  /** As high as the rows may be so that the desk has room for its head (`data-desk-head`) and a row of faders. */
  #highest() {
    if (matchMedia("(max-height: 560px)").matches) return HIGHEST;
    return clampRows(this.#shown + (this.desk.clientHeight - this.#deskNeeds()) / this.#stretchable());
  }
  #deskNeeds() {
    const item = [...this.desk.children].find((child) => !child.hidden);
    const fader2 = item?.querySelector(".fader");
    const box = fader2?.parentElement;
    if (!fader2 || !box) return 0;
    const controls = box.offsetHeight - fader2.offsetHeight + LOWEST_FADER;
    const head2 = item.querySelector("[data-desk-head]");
    if (!head2) return controls + DESK_FRAME;
    const isBeside = head2.getBoundingClientRect().left >= box.getBoundingClientRect().right;
    const optional = [...head2.querySelectorAll("[data-desk-optional]")].reduce((sum, part) => sum + part.offsetHeight, 0);
    const needed = head2.offsetHeight - optional;
    return (isBeside ? Math.max(needed, controls) : needed + controls) + DESK_FRAME;
  }
};
function clampRows(rows) {
  return LOWEST + clamp01((rows - LOWEST) / (HIGHEST - LOWEST)) * (HIGHEST - LOWEST);
}

// src/hosts/window/logo.ts
var LOGO = () => svg2`<svg class="topbar__logo" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><rect x="3" y="1.2" width="3" height="3"/><rect x="3" y="4.85" width="3" height="3"/><rect x="3" y="8.5" width="3" height="3"/><rect x="3" y="12.15" width="3" height="3"/><rect x="3" y="15.8" width="3" height="3"/><rect x="3" y="19.45" width="3" height="3"/><rect x="6.65" y="19.45" width="3" height="3"/><rect x="10.3" y="19.45" width="3" height="3"/><rect x="13.95" y="19.45" width="3" height="3"/><rect x="6.65" y="15.8" width="3" height="3" opacity="0.8"/><rect x="10.3" y="15.8" width="3" height="3" opacity="0.35"/><rect x="10.3" y="12.15" width="3" height="3" opacity="0.6"/><rect x="13.95" y="12.15" width="3" height="3" opacity="0.4"/><rect x="13.95" y="8.5" width="3" height="3" opacity="0.3"/><rect x="17.6" y="8.5" width="3" height="3" opacity="0.22"/><rect x="17.6" y="4.85" width="3" height="3" opacity="0.14"/></svg>`;

// src/hosts/window/screen-tabs.ts
var ScreenTabs = class {
  #open;
  #tabs = /* @__PURE__ */ new Map();
  #groups = /* @__PURE__ */ new Map();
  top = html2`<div class="topbar__tabs"></div>`;
  ofGroup = html2`<nav class="subtabs"></nav>`;
  /** `open`: a tab was tapped. */
  constructor(open2) {
    this.#open = open2;
  }
  add(screen) {
    const { id, title, hint, order, group } = screen;
    const tab = html2`<button class=${group ? "subtabs__tab" : "topbar__tab"} title=${hint ?? null} onclick=${() => this.#open(id)}>${title}</button>`;
    this.#tabs.set(id, tab);
    if (group) this.#addToGroup(this.#groups.get(group.id) ?? this.#addGroup(group), screen, tab);
    else insertInOrder(this.top, tab, order);
    return new Disposable(() => {
      this.#tabs.delete(id);
      tab.remove();
      if (group) this.#removeFromGroup(group.id, screen);
    });
  }
  /** Marks the tab of `screen`, and its group's with the group's row. */
  show(screen) {
    for (const [id, tab] of this.#tabs) mark(tab, id === screen);
    let hasRow = false;
    for (const group of this.#groups.values()) {
      const shown3 = group.screens.some(({ id }) => id === screen);
      if (shown3) group.last = screen;
      hasRow ||= shown3;
      mark(group.tab, shown3);
      group.row.hidden = !shown3;
    }
    this.ofGroup.hidden = !hasRow;
  }
  /** A group's tab opens the screen that was shown last, else its first. */
  #addGroup({ id, title, order }) {
    const open2 = () => {
      const { last, screens } = this.#groups.get(id);
      this.#open(last ?? screens[0].id);
    };
    const tab = html2`<button class="topbar__tab" onclick=${open2}>${title}</button>`;
    const group = { tab, row: html2`<div class="subtabs__row"></div>`, screens: [], last: null };
    this.#groups.set(id, group);
    insertInOrder(this.top, tab, order);
    this.ofGroup.append(group.row);
    return group;
  }
  #addToGroup(group, screen, tab) {
    group.screens.push(screen);
    group.screens.sort((a, b) => a.order - b.order);
    insertInOrder(group.row, tab, screen.order);
  }
  #removeFromGroup(id, screen) {
    const group = this.#groups.get(id);
    group.screens.splice(group.screens.indexOf(screen), 1);
    if (group.last === screen.id) group.last = null;
    if (group.screens.length) return;
    this.#groups.delete(id);
    group.tab.remove();
    group.row.remove();
  }
};
function mark(tab, shown3) {
  tab.classList.toggle("topbar__tab--shown", shown3 && tab.classList.contains("topbar__tab"));
  tab.classList.toggle("subtabs__tab--shown", shown3 && tab.classList.contains("subtabs__tab"));
  tab.setAttribute("aria-pressed", String(shown3));
}

// src/hosts/window/window.ts
var SETUP = { id: "setup", title: "Setup", order: 30 };
var LIVE = "live";
var SHOW = "show";
var MESSAGE_MS = 1e4;
var AppWindow = class {
  #flyouts = new Flyouts();
  #live = new LiveScreen();
  #screens = /* @__PURE__ */ new Map();
  #tabs = new ScreenTabs((id) => this.showScreen(id));
  #screenChanged = new EventEmitter();
  #menuOpened = new EventEmitter();
  #sign;
  #menu = html2`<div class="menu"></div>`;
  #ofShow = html2`<section class="window__show"></section>`;
  #topbar;
  #body = html2`<main class="window__screens"></main>`;
  #setupBar = html2`<div class="window__setup-bar" hidden></div>`;
  #lockedPressed = new EventEmitter();
  #isLocked = false;
  #message = html2`<div class="window__message" role="status"></div>`;
  #offline = html2`<b class="topbar__offline" role="status" data-order="89" hidden>Switcher not reachable</b>`;
  #screen;
  #messageEnds;
  /** `screen`: the one shown first. */
  constructor(root, screen) {
    this.#screen = screen;
    this.#sign = html2`<button class="topbar__sign opens" aria-label="menu" title="editor, times, windows, log" onclick=${() => this.openMenu()}>${LOGO()}</button>`;
    this.#topbar = html2`<header class="topbar">${this.#sign}${this.#tabs.top}<span class="topbar__space" data-order="80"></span>${this.#offline}</header>`;
    this.#body.addEventListener("click", ({ target }) => this.#pressed(target));
    root.replaceChildren(this.#topbar, this.#tabs.ofGroup, this.#body, this.#setupBar, this.#message);
    this.registerScreen({ id: LIVE, title: "Live", order: 0, element: this.#live.element, takesShowKeys: true });
    this.registerScreen({ id: SHOW, title: "Show", group: SETUP, needsSetup: true, hint: "frame rate, folders of scenes, another show, a tablet", order: 30, element: this.#ofShow });
    document.addEventListener("focusout", () => scrollTo(0, 0));
  }
  get screen() {
    return this.#screen;
  }
  /** Whether the keys that play the show mean that on the screen shown now. */
  get takesShowKeys() {
    return this.#screens.get(this.#screen)?.takesShowKeys ?? false;
  }
  /** Whether the screen shown now changes the installation. */
  get needsSetup() {
    return this.#screens.get(this.#screen)?.needsSetup ?? false;
  }
  /** After another screen is shown. */
  onDidChangeScreen = this.#screenChanged.event;
  /** After the menu was opened: what is drawn only while it is seen draws itself then. */
  onDidOpenMenu = this.#menuOpened.event;
  /** After a press on a locked screen, which does nothing. */
  onDidPressLocked = this.#lockedPressed.event;
  registerScreen(screen) {
    this.#screens.set(screen.id, screen);
    const tab = this.#tabs.add(screen);
    this.#body.append(screen.element);
    this.#drawScreens();
    return new Disposable(() => {
      this.#screens.delete(screen.id);
      tab.dispose();
      screen.element.remove();
    });
  }
  showScreen(id) {
    if (id === this.#screen) return;
    this.#screen = id;
    this.closeFlyout();
    this.#drawScreens();
    this.#screenChanged.fire(id);
  }
  /** The screens that need setup can be looked at only, or are open. */
  lockScreens(locked) {
    this.#isLocked = locked;
    this.#drawScreens();
  }
  /** Puts `element` into `area`, the lower `order` first. */
  addTo(area, element, order) {
    insertInOrder(this.#areaElement(area), element, order);
    this.#drawScreens();
    return new Disposable(() => element.remove());
  }
  /**
   * Opens `content` over the page beside `anchor`, instead of what was open; null when it was open there already: the
   * same button closes it again.
   */
  openFlyout(anchor, content) {
    return this.#flyouts.open(anchor, content);
  }
  /** The menu (Laterna's sign); open already, it closes. */
  openMenu() {
    const flyout = this.openFlyout(this.#sign, this.#menu);
    if (!flyout) return;
    this.#menuOpened.fire();
    flyout.place();
  }
  /** Whether one is open. */
  get hasFlyout() {
    return this.#flyouts.isOpen;
  }
  closeFlyout() {
    this.#flyouts.close();
  }
  /** The grid's rows as high as wanted, or lower where the desk needs the room: after what is on the desk changed. */
  fitRows() {
    this.#live.fitRows();
  }
  /** Says something under the page for a while (an error of the show). */
  showMessage(text) {
    clearTimeout(this.#messageEnds);
    this.#message.textContent = text;
    this.#messageEnds = setTimeout(() => this.#message.textContent = "", MESSAGE_MS);
  }
  setOnline(online) {
    this.#offline.hidden = online;
  }
  #areaElement(area) {
    if (area === "topbar") return this.#topbar;
    if (area === "show") return this.#ofShow;
    if (area === "setupbar") return this.#setupBar;
    return area === "menu" ? this.#menu : this.#live[area];
  }
  #pressed(target) {
    const screen = this.#screens.get(this.#screen);
    if (this.#isLocked && this.needsSetup && target === screen?.element) this.#lockedPressed.fire();
  }
  #drawScreens() {
    for (const [id, screen] of this.#screens) {
      screen.element.hidden = id !== this.#screen;
      if (screen.needsSetup) for (const part of screen.element.children) part.inert = this.#isLocked && !part.hasAttribute("data-always-open");
    }
    this.#setupBar.hidden = !this.needsSetup;
    this.#setupBar.inert = this.#isLocked;
    this.#tabs.show(this.#screen);
  }
};

// src/core/banks/banks.ts
var BANKS = 8;
function columnCount(state, me) {
  return state.show.arrangement.banks[me.name]?.cols ?? 8;
}
function banksOf(state, me) {
  const cols = columnCount(state, me);
  const filled = ownBanks(state, me) ?? banksByGroup(state, me, cols);
  return Array.from({ length: BANKS }, (_, k) => Array.from({ length: cols }, (_2, c) => filled[k]?.[c] ?? null));
}
function sceneIdsInBanks(state, me) {
  return banksOf(state, me).map((bank) => bank.map((i) => i === null ? null : state.show.scenes[i].id));
}
function showBank(show2, n) {
  if (n < 0 || n >= BANKS) return;
  show2.change(bankOfMe(show2.activeMe.name), n, { do: "bank", me: show2.state.show.activeMe, bank: n });
}
function groupsIn(state, bank) {
  const { scenes, groups } = state.show;
  const names = bank.flatMap((i) => i === null ? [] : groups[scenes[i].group]?.name ?? []);
  return [...new Set(names)].join(", ");
}
function bankName(state, me, n, bank) {
  return state.show.arrangement.banks[me.name]?.names?.[n] || groupsIn(state, bank);
}
function setVisible(show2, me, { row: row6, scene, visible }) {
  const { arrangement } = show2.state.show;
  const own = arrangement.banks[me.name];
  const kept3 = { ...own, cols: columnCount(show2.state, me), slots: sceneIdsInBanks(show2.state, me) };
  const banks = own?.slots ? arrangement.banks : { ...arrangement.banks, [me.name]: kept3 };
  const buttons2 = { ...arrangement.buttons[me.name] };
  for (const each of isDskRow(row6) ? [row6] : ["pvw", "pgm"]) buttons2[each] = { ...buttons2[each], [scene.id]: visible };
  saveArrangement(show2, { ...arrangement, banks, buttons: { ...arrangement.buttons, [me.name]: buttons2 } });
}
function ownBanks(state, me) {
  const indexOf = new Map(state.show.scenes.map((scene, i) => [scene.id, i]));
  const slots = state.show.arrangement.banks[me.name]?.slots;
  return slots?.map((bank) => bank.map((id) => id === null ? null : indexOf.get(id) ?? null));
}
function banksByGroup(state, me, cols) {
  const { arrangement, scenes, groups } = state.show;
  const hasButton = (i) => rowsOf(me).some((row6) => isVisible(arrangement, me, row6, scenes[i]));
  const placed3 = groups.flatMap((_, group) => columnsInOrder(state, group)).filter(hasButton);
  return Array.from({ length: BANKS }, (_, k) => placed3.slice(k * cols, (k + 1) * cols));
}
var bankOfMe = (name) => ({
  key: `bank ${name}`,
  of: (state) => state.live.mes.find((me) => me.name === name)?.bank ?? 0,
  with: (state, bank) => {
    const mes2 = state.live.mes.map((me) => me.name === name ? { ...me, bank } : me);
    return { ...state, live: { ...state.live, mes: mes2 } };
  }
});

// src/extensions/arrange/model/arrange-edits.ts
var COLUMN_COUNTS = [8, 10, 12, 16];
function withSlots(state, me, slots, cols = columnCount(state, me)) {
  const own = state.show.arrangement.banks[me.name];
  const all = slots.map((bank, k) => [...bank, ...(own?.slots?.[k] ?? []).slice(bank.length)]);
  return withBanks(state, me, { ...own, cols, slots: all });
}
function withColumns(state, me, cols) {
  return withSlots(state, me, sceneIdsInBanks(state, me), cols);
}
function scenesBeyond(state, me) {
  const ids = new Set(state.show.scenes.map((scene) => scene.id));
  const hidden = (state.show.arrangement.banks[me.name]?.slots ?? []).flatMap((bank) => bank.slice(columnCount(state, me)));
  return hidden.filter((id) => id !== null && ids.has(id)).length;
}
function withBankName(state, me, n, name) {
  const own = state.show.arrangement.banks[me.name];
  const names = Array.from({ length: BANKS }, (_, k) => k === n ? name : own?.names?.[k] ?? "");
  return withBanks(state, me, { ...own, cols: columnCount(state, me), names });
}
function withReset(state, me) {
  const { arrangement, scenes } = state.show;
  const shown3 = Object.entries(arrangement.buttons[me.name] ?? {}).map(([row6, ids]) => [row6, Object.fromEntries(Object.entries(ids).filter(([, visible]) => visible))]);
  const own = Object.fromEntries(shown3);
  const kept3 = { ...arrangement, buttons: { ...arrangement.buttons, [me.name]: own } };
  const hidden = scenes.filter((scene) => !rowsOf(me).some((row6) => isVisible(kept3, me, row6, scene)));
  const again = Object.fromEntries(hidden.map((scene) => [scene.id, true]));
  const buttons2 = hidden.length ? { ...own, pvw: { ...own.pvw, ...again }, pgm: { ...own.pgm, ...again } } : own;
  const cols = COLUMN_COUNTS.find((count2) => count2 >= columnCount(state, me) && count2 * BANKS >= scenes.length) ?? COLUMN_COUNTS.at(-1);
  const { slots: _dropped, ...rest } = arrangement.banks[me.name] ?? {};
  return { ...withBanks(state, me, { ...rest, cols }), buttons: { ...arrangement.buttons, [me.name]: buttons2 } };
}
function rowsBadge(state, me, scene) {
  const on = ["pvw", ...rowsOf(me).filter(isDskRow)].filter((row6) => isVisible(state.show.arrangement, me, row6, scene));
  if (!on.length) return "off";
  if (on.length === 1 && on[0] === "pvw") return "";
  return on.map((row6) => row6 === "pvw" ? "PGM" : `K${row6.slice(3)}`).join(" ");
}
function withBanks({ show: { arrangement } }, me, banks) {
  return { ...arrangement, banks: { ...arrangement.banks, [me.name]: banks } };
}

// src/extensions/arrange/model/slots.ts
function samePlace(a, b) {
  return a === b || !!a && !!b && a.bank === b.bank && a.column === b.column;
}
function placed(old, { id, from: from2, to }) {
  const slots = old.map((bank2) => [...bank2]);
  if (from2) slots[from2.bank][from2.column] = null;
  if (!to) return slots;
  const bank = slots[to.bank];
  if (bank[to.column] !== null) {
    const gap = from2?.bank === to.bank ? from2.column : nearestGap(bank, to.column) ?? gapByMovingLast(slots, to.bank);
    if (gap === null) return null;
    bank.splice(gap, 1);
    bank.splice(to.column, 0, null);
  }
  bank[to.column] = id;
  return slots;
}
function nearestGap(bank, column) {
  const after = bank.indexOf(null, column);
  const gap = after < 0 ? bank.lastIndexOf(null, column) : after;
  return gap < 0 ? null : gap;
}
function gapByMovingLast(slots, n) {
  const next = [...slots.slice(n + 1), ...slots.slice(0, n)].find((bank) => bank.includes(null));
  if (!next) return null;
  const last = slots[n].length - 1;
  next[next.indexOf(null)] = slots[n][last];
  return last;
}
function movedScenes(old, now, { from: from2, to }) {
  const free = placesOf(now).filter((place4) => !samePlace(place4, to));
  return placesOf(old).filter((place4) => !samePlace(place4, from2)).map(({ id, ...place4 }) => {
    const nearest2 = free.filter((each) => each.id === id).sort((a, b) => distance(a, place4) - distance(b, place4))[0];
    if (!nearest2) return { from: place4, to: null };
    free.splice(free.indexOf(nearest2), 1);
    return { from: place4, to: { bank: nearest2.bank, column: nearest2.column } };
  });
}
function placesOf(slots) {
  return slots.flatMap((scenes, bank) => scenes.flatMap((id, column) => id === null ? [] : [{ id, bank, column }]));
}
function distance(a, b) {
  return Math.abs(a.bank - b.bank) * 100 + Math.abs(a.column - b.column);
}

// src/extensions/arrange/tile.ts
function sceneTile({ state }, { me, scene, at, look: look2, grab }) {
  const name = nameOf(state, scene.id);
  const badge = rowsBadge(state, me, scene);
  const picture2 = scene.thumbnail ? `background-image: url("${scene.thumbnail}");` : null;
  return html2`<div class=${classes("tile", scene.id === state.show.selected && "tile--selected", look2 && `tile--${look2}`)} style=${picture2} data-id=${scene.id} title=${name}
      data-bank=${at?.bank ?? null} data-column=${at?.column ?? null} onpointerdown=${grab}>
    <span class="tile__name">${name}</span>
    ${badge ? html2`<i class=${classes("tile__badge", badge === "off" && "tile__badge--off")}>${badge}</i>` : null}
  </div>`;
}
function freeTile(at, look2, put) {
  return html2`<div class=${classes("tile tile--free", look2 && `tile--${look2}`)} data-bank=${at.bank} data-column=${at.column} onclick=${put}></div>`;
}

// src/extensions/arrange/tile-drag.ts
var DRAG_FROM = 8;
var TileDrag = class {
  #options;
  #tile;
  #start;
  #startRect;
  #startScroll;
  #places;
  #hole = html2`<div class="tile-hole" hidden></div>`;
  #listening = new AbortController();
  /** the tile under the pointer; null: not moved far enough yet */
  #ghost = null;
  #target;
  /** `event`: the press on the tile. */
  constructor(event, options) {
    event.preventDefault();
    this.#options = options;
    this.#start = event;
    this.#tile = event.currentTarget;
    this.#startRect = this.#tile.getBoundingClientRect();
    this.#startScroll = options.screen.scrollTop;
    this.#places = [...options.screen.querySelectorAll("[data-bank]")].map((tile) => ({
      tile,
      bank: Number(tile.dataset.bank),
      column: Number(tile.dataset.column),
      rect: tile.getBoundingClientRect()
    }));
    const follow2 = (type, act) => document.addEventListener(type, (each) => each.pointerId === event.pointerId && act(each), { signal: this.#listening.signal });
    follow2("pointermove", (each) => this.#move(each));
    follow2("pointerup", () => this.#end(true));
    follow2("pointercancel", () => this.#end(false));
  }
  #move(pointer) {
    const [dx, dy] = [pointer.clientX - this.#start.clientX, pointer.clientY - this.#start.clientY];
    if (!this.#ghost && Math.hypot(dx, dy) < DRAG_FROM) return;
    this.#ghost ??= this.#lift();
    Object.assign(this.#ghost.style, { left: `${this.#startRect.left + dx}px`, top: `${this.#startRect.top + dy}px` });
    const target = this.#targetAt(pointer);
    if (samePlace(target, this.#target)) return;
    this.#target = target;
    this.#preview();
  }
  #lift() {
    const ghost = this.#tile.cloneNode(true);
    ghost.classList.add("tile--ghost");
    ghost.style.width = `${this.#startRect.width}px`;
    document.body.append(this.#hole, ghost);
    document.body.classList.add("dragging-tile");
    return ghost;
  }
  #end(letGo) {
    this.#listening.abort();
    document.body.classList.remove("dragging-tile");
    this.#options.stock.classList.remove("arrange__stock--over");
    this.#ghost?.remove();
    this.#hole.remove();
    const { id, from: from2 } = this.#options;
    if (letGo && !this.#ghost) this.#options.tapped();
    if (letGo && this.#ghost && this.#target !== void 0) this.#options.dropped({ id, from: from2, to: this.#target });
    this.#options.ended();
  }
  /** How far the screen was scrolled since the drag began. */
  #scrolled() {
    return this.#options.screen.scrollTop - this.#startScroll;
  }
  #targetAt({ clientX: x, clientY }) {
    const y = clientY + this.#scrolled();
    const [first, last] = [this.#places[0].rect, this.#places.at(-1).rect];
    if (y >= first.top - 8 && y <= last.bottom + 4 && x >= first.left - 8 && x <= last.right + 8) return this.#nearestPlace(x, y);
    const below = this.#options.stock.getBoundingClientRect();
    const isOverStock = x >= below.left && x <= below.right && clientY >= below.top && clientY <= below.bottom;
    return this.#options.from && isOverStock ? null : void 0;
  }
  /** (the rows count thrice) */
  #nearestPlace(x, y) {
    const distance2 = ({ rect }) => Math.hypot(x - (rect.left + rect.right) / 2, 3 * (y - (rect.top + rect.bottom) / 2));
    const { bank, column } = this.#places.reduce((best, place4) => distance2(place4) < distance2(best) ? place4 : best);
    return { bank, column };
  }
  /** Shows what a drop here would make of it: the hole where it goes, every other tile moved to its place. */
  #preview() {
    const { slots, id, from: from2, stock } = this.#options;
    const to = this.#target;
    const move2 = { id, from: from2, to: to ?? null };
    const after = to === void 0 ? slots : placed(slots, move2);
    stock.classList.toggle("arrange__stock--over", to === null);
    this.#showHole(after && to ? this.#onPage(to).rect : null);
    if (from2) this.#onPage(from2).tile.style.opacity = to === void 0 ? "" : "0";
    for (const moved4 of movedScenes(slots, after ?? slots, after ? move2 : { ...move2, to: null })) this.#shift(moved4.from, moved4.to);
  }
  #showHole(rect) {
    this.#hole.hidden = !rect;
    if (rect) Object.assign(this.#hole.style, { left: `${rect.left}px`, top: `${rect.top - this.#scrolled()}px`, width: `${rect.width}px`, height: `${rect.height}px` });
  }
  #shift(from2, to) {
    const { tile, rect } = this.#onPage(from2);
    const goal = to && this.#onPage(to).rect;
    tile.style.transform = goal ? `translate(${goal.left - rect.left}px, ${goal.top - rect.top}px)` : "";
  }
  #onPage(at) {
    return this.#places.find((place4) => samePlace(place4, at));
  }
};

// src/extensions/arrange/arrange-view.ts
var APC_COLUMNS = 8;
var ArrangeView = class {
  element = html2`<div class="arrange"></div>`;
  #show;
  #reset;
  #dragEnded;
  #drag = null;
  /** `reset`: builds the RESET button. `dragEnded`: the tiles were moved about, it has to be drawn again. */
  constructor(show2, { reset, dragEnded }) {
    this.#show = show2;
    this.#reset = reset;
    this.#dragEnded = dragEnded;
  }
  /** A tile is in hand, or a bank's name is being typed: it must not be drawn now. */
  get isBusy() {
    return this.#drag !== null || this.element.contains(document.activeElement) && document.activeElement instanceof HTMLInputElement;
  }
  draw() {
    const { state, activeMe } = this.#show;
    const banks = banksOf(state, activeMe);
    morphChildren(this.element, [this.#tools(activeMe), ...banks.map((bank, n) => this.#bankRow(activeMe, bank, n)), this.#gallery(activeMe, new Set(banks.flat()))]);
  }
  /** The line above the banks: the ME, the number of columns and what they hide; the rows of the selected scene. */
  #tools(me) {
    const { state } = this.#show;
    const columns = COLUMN_COUNTS.map((count2) => [count2, `${count2}`]);
    const selected = selectedScene(state);
    return html2`<div class="arrange__tools">
      <span>banks of <b class="arrange__me">${me.name}</b></span>
      <span>columns</span>
      ${segmented(columns, columnCount(state, me), (count2) => saveArrangement(this.#show, withColumns(this.#show.state, me, count2)))}
      <span>${columnsNote(state, me)}</span>
      ${selected ? html2`<div class="arrange__rows"><b class="arrange__selected">${nameOf(state, selected.id)}</b>${this.#rowButtons(me, selected)}</div>` : null}
    </div>`;
  }
  /** The rows of the ME a scene can have a button on, to switch them. */
  #rowButtons(me, scene) {
    return ["pvw", ...rowsOf(me).filter(isDskRow)].map((row6) => {
      const isOn2 = isVisible(this.#show.state.show.arrangement, me, row6, scene);
      const toggle2 = () => setVisible(this.#show, me, { row: row6, scene, visible: !isOn2 });
      return html2`<button class=${classes("arrange__row-button", isOn2 && "arrange__row-button--on")} onclick=${toggle2}>${row6 === "pvw" ? "PGM / PVW" : rowLabel(row6)}</button>`;
    });
  }
  /** A bank: a button that shows it, its name, its places. */
  #bankRow(me, bank, n) {
    const { state } = this.#show;
    const name = state.show.arrangement.banks[me.name]?.names?.[n] ?? "";
    const rename = (next) => saveArrangement(this.#show, withBankName(this.#show.state, me, n, next));
    const places = bank.map((scene, column) => this.#place(me, scene, { bank: n, column }, column === APC_COLUMNS - 1 && bank.length > APC_COLUMNS));
    return html2`<div class="bank-row" style=${{ gridTemplateColumns: `34px minmax(90px, 1.4fr) repeat(${bank.length}, minmax(0, 1fr))` }}>
      <button class=${classes("bank-row__show", n === me.bank && "bank-row__show--shown")} title="show this bank" onclick=${() => showBank(this.#show, n)}>${n + 1}</button>
      ${nameField(name, groupsIn(state, bank) || "name", rename)}
      ${places}
    </div>`;
  }
  #place(me, index, at, isApcEnd) {
    const look2 = isApcEnd && "apc-end";
    if (index !== null) return this.#tile(me, this.#show.state.show.scenes[index], { at, look: look2 });
    return freeTile(at, look2, () => {
      const id = this.#show.state.show.selected;
      if (id) this.#put(me, { id, from: null, to: at });
    });
  }
  #tile(me, scene, { at, look: look2 }) {
    return sceneTile(this.#show, { me, scene, at, look: look2, grab: (event) => this.#grab(event, me, scene.id, at) });
  }
  /** All scenes, group by group (those in a bank dimmed), and RESET. */
  #gallery(me, inBanks) {
    const { state } = this.#show;
    const stock = state.show.groups.flatMap((group, g) => {
      const scenes = columnsInOrder(state, g);
      if (!scenes.length) return [];
      const tiles = scenes.map((i) => this.#tile(me, state.show.scenes[i], { at: null, look: inBanks.has(i) && "in-banks" }));
      return [html2`<h5 class="arrange__group">${group.name}</h5>`, ...tiles];
    });
    return html2`<div class="arrange__gallery"><div class="arrange__stock">${stock}</div>${this.#reset()}</div>`;
  }
  #grab(event, me, id, from2) {
    if (this.#drag || event.button !== 0) return;
    this.#drag = new TileDrag(event, {
      screen: this.element,
      stock: this.element.querySelector(".arrange__stock"),
      slots: sceneIdsInBanks(this.#show.state, me),
      id,
      from: from2,
      tapped: () => selectScene(this.#show, id),
      dropped: (move2) => this.#put(me, move2),
      ended: () => {
        this.#drag = null;
        this.#dragEnded();
      }
    });
  }
  /** (where there is no place for it, nothing changes) */
  #put(me, move2) {
    const { state } = this.#show;
    const slots = placed(sceneIdsInBanks(state, me), move2);
    if (slots) saveArrangement(this.#show, withSlots(state, me, slots));
  }
};
function columnsNote(state, me) {
  const beyond = scenesBeyond(state, me);
  if (beyond) return `${beyond} ${beyond === 1 ? "patch" : "patches"} further right not shown: more columns bring them back`;
  return columnCount(state, me) > APC_COLUMNS ? `the APC has the first ${APC_COLUMNS} (up to the light line)` : "";
}

// src/extensions/arrange/arrange.ts
var SCREEN = "scenes";
var ASKS_MS = 4e3;
var arrange = {
  id: "arrange",
  activate({ show: show2, window: window3, subscriptions }) {
    const reset = new ResetButton(show2, () => draw());
    let drawnFrom = "";
    const draw = () => {
      if (window3.screen !== SCREEN || view.isBusy) return;
      const from2 = whatItIsDrawnFrom(show2, reset.asks);
      if (from2 === drawnFrom) return;
      drawnFrom = from2;
      view.draw();
    };
    const drawAgain = () => {
      drawnFrom = "";
      draw();
    };
    const view = new ArrangeView(show2, { reset: () => reset.build(), dragEnded: drawAgain });
    view.element.addEventListener("focusout", () => setTimeout(draw, 300));
    subscriptions.push(
      window3.registerScreen({ id: SCREEN, title: "Scenes", group: SETUP, hint: "every bank at once: scenes dragged into place, banks named", order: 10, element: view.element, takesShowKeys: true }),
      show2.onDidChange(["show", "live"], draw),
      window3.onDidChangeScreen(draw),
      new Disposable(() => reset.dispose())
    );
    draw();
  }
};
var ResetButton = class {
  #show;
  #changed;
  #forgets;
  /** It was tapped once: a second tap resets. */
  asks = false;
  constructor(show2, changed) {
    this.#show = show2;
    this.#changed = changed;
  }
  build() {
    const { name } = this.#show.activeMe;
    return this.asks ? html2`<button class="arrange__reset arrange__reset--sure" onclick=${() => this.#press()}>REALLY RESET?<small class="arrange__reset-note">the banks of ${name} are arranged anew, group by group</small></button>` : html2`<button class="arrange__reset" onclick=${() => this.#press()}>RESET<small class="arrange__reset-note">put ALL patches into the banks</small></button>`;
  }
  dispose() {
    clearTimeout(this.#forgets);
  }
  #press() {
    clearTimeout(this.#forgets);
    if (this.asks) saveArrangement(this.#show, withReset(this.#show.state, this.#show.activeMe));
    else this.#forgets = setTimeout(() => this.#ask(false), ASKS_MS);
    this.#ask(!this.asks);
  }
  #ask(asks) {
    this.asks = asks;
    this.#changed();
  }
};
function whatItIsDrawnFrom({ state, activeMe }, resetAsks) {
  const { arrangement, groups, selected, activeMe: index, scenes } = state.show;
  const looks = scenes.map((scene) => [scene.id, scene.name, scene.thumbnail, scene.look, scene.group]);
  return sortedJson([index, activeMe.name, activeMe.bank, activeMe.dsks.length, resetAsks, selected, arrangement, groups, looks]);
}

// src/extensions/automix/model/gaps.ts
var GAPS = [null, { every: 4 }, { every: 8 }, { every: 16 }, { every: 32 }, { random: { min: 4, max: 16 } }];
function sameGap(a, b) {
  return beatsOf(a) === beatsOf(b);
}
function beatsOf(gap) {
  if (!gap) return "off";
  return "every" in gap ? `${gap.every}` : `${gap.random.min}–${gap.random.max}`;
}
var LastTakes = class {
  #takes = /* @__PURE__ */ new Map();
  remember(me, automix3) {
    if (automix3) this.#takes.set(me, automix3.take);
  }
  /** The automix of `me` with another gap (null: off). */
  withGap(me, gap) {
    return gap && { gap, take: this.#takes.get(me) ?? "auto" };
  }
};

// src/extensions/automix/automix.ts
var automix = {
  id: "automix",
  activate({ show: show2, window: window3, actions, subscriptions }) {
    const beats = html2`<small class="side-button__note"></small>`;
    const hint = "another scene by itself, on the beat: how often, and with CUT or AUTO (key D)";
    const button3 = html2`<button class="side-button opens" title=${hint} onclick=${() => actions.run("automix.open")}>AUTOMIX${beats}</button>`;
    const panel = html2`<div></div>`;
    const lastTakes = new LastTakes();
    let drawnFrom;
    const draw = () => {
      const { name, automix: now } = show2.activeMe;
      lastTakes.remember(name, now);
      if (drawnFrom !== void 0 && sameJson(drawnFrom, now)) return;
      drawnFrom = now;
      button3.classList.toggle("side-button--on", now !== null);
      beats.textContent = now ? `${beatsOf(now.gap)} beats` : "off";
      morphChildren(panel, settings(show2, lastTakes));
    };
    subscriptions.push(
      window3.addTo("side", button3, 30),
      show2.onDidChange(["show", "live"], draw),
      actions.register("automix.open", () => window3.openFlyout(button3, panel)),
      actions.registerKey({ key: "d", action: "automix.open", when: () => window3.takesShowKeys })
    );
    draw();
  }
};
var TAKES = [["cut", "CUT"], ["auto", "AUTO"], ["random", "CUT or AUTO"]];
function settings(show2, lastTakes) {
  const now = show2.activeMe.automix;
  const run = (next) => show2.sendToMe({ do: "automix", automix: next });
  const gaps = GAPS.map((gap) => [gap, gap && "random" in gap ? `${beatsOf(gap)} random` : beatsOf(gap)]);
  const chosen = GAPS.find((gap) => sameGap(gap, now?.gap ?? null));
  const takes = segmented(TAKES, now?.take ?? null, (take) => {
    const running = show2.activeMe.automix;
    if (running && take) run({ ...running, take });
  });
  for (const button3 of takes.querySelectorAll("button")) button3.disabled = !now;
  return fragment`
    <h4>Another scene by itself, every … beats</h4>${segmented(gaps, chosen, (gap) => run(lastTakes.withGap(show2.activeMe.name, gap ?? null)))}
    <h4>Taken with</h4>${takes}
  `;
}

// src/extensions/awake/silent-video.ts
var SILENT_VIDEO = "data:video/mp4;base64,AAAAIGZ0eXBpc29tAAACAGlzb21pc28yYXZjMW1wNDEAAAjBbW9vdgAAAGxtdmhkAAAAAAAAAAAAAAAAAAAfQAACcQAAAQAAAQAAAAAAAAAAAAAAAAEAAAAAAAAAAAAAAAAAAAABAAAAAAAAAAAAAAAAAABAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAwAAAtN0cmFrAAAAXHRraGQAAAADAAAAAAAAAAAAAAABAAAAAAACcQAAAAAAAAAAAAAAAAAAAAAAAAEAAAAAAAAAAAAAAAAAAAABAAAAAAAAAAAAAAAAAABAAAAAAEAAAABAAAAAAAAkZWR0cwAAABxlbHN0AAAAAAAAAAEAAnEAAAAAAAABAAAAAAJLbWRpYQAAACBtZGhkAAAAAAAAAAAAAAAAAABAAAAFAABVxAAAAAAALWhkbHIAAAAAAAAAAHZpZGUAAAAAAAAAAAAAAABWaWRlb0hhbmRsZXIAAAAB9m1pbmYAAAAUdm1oZAAAAAEAAAAAAAAAAAAAACRkaW5mAAAAHGRyZWYAAAAAAAAAAQAAAAx1cmwgAAAAAQAAAbZzdGJsAAAAunN0c2QAAAAAAAAAAQAAAKphdmMxAAAAAAAAAAEAAAAAAAAAAAAAAAAAAAAAAEAAQABIAAAASAAAAAAAAAABFExhdmM2My4xLjEwMSBsaWJ4MjY0AAAAAAAAAAAAAAAAGP//AAAAMGF2Y0MBQsAK/+EAF2dCwArZBCbARAAAAwAEAAADAAg8SJkgAQAGaMuAZSyAAAAAEHBhc3AAAAABAAAAAQAAABRidHJ0AAAAAAAAAVIAAAAAAAAAGHN0dHMAAAAAAAAAAQAAABQAAEAAAAAAFHN0c3MAAAAAAAAAAQAAAAEAAAAoc3RzYwAAAAAAAAACAAAAAQAAAAoAAAABAAAAAgAAAAEAAAABAAAAZHN0c3oAAAAAAAAAAAAAABQAAAKPAAAACgAAAAsAAAAKAAAACgAAAAoAAAAKAAAACgAAAAoAAAAKAAAACgAAAAoAAAAKAAAACgAAAAoAAAAKAAAACgAAAAoAAAAKAAAACgAAADxzdGNvAAAAAAAAAAsAAAo8AAANKgAADVAAAA16AAANpAAADc4AAA34AAAOHgAADkgAAA5yAAAOnAAABRl0cmFrAAAAXHRraGQAAAADAAAAAAAAAAAAAAACAAAAAAACcQAAAAAAAAAAAAAAAAEBAAAAAAEAAAAAAAAAAAAAAAAAAAABAAAAAAAAAAAAAAAAAABAAAAAAAAAAAAAAAAAAAAkZWR0cwAAABxlbHN0AAAAAAAAAAEAAnEAAAAEAAABAAAAAASRbWRpYQAAACBtZGhkAAAAAAAAAAAAAAAAAAAfQAACdQBVxAAAAAAALWhkbHIAAAAAAAAAAHNvdW4AAAAAAAAAAAAAAABTb3VuZEhhbmRsZXIAAAAEPG1pbmYAAAAQc21oZAAAAAAAAAAAAAAAJGRpbmYAAAAcZHJlZgAAAAAAAAABAAAADHVybCAAAAABAAAEAHN0YmwAAAB+c3RzZAAAAAAAAAABAAAAbm1wNGEAAAAAAAAAAQAAAAAAAAAAAAEAEAAAAAAfQAAAAAAANmVzZHMAAAAAA4CAgCUAAgAEgICAF0AVAAAAAAAfQAAAAQEFgICABRWIVuUABoCAgAECAAAAFGJ0cnQAAAAAAAAfQAAAAQEAAAAgc3R0cwAAAAAAAAACAAAAnQAABAAAAAABAAABAAAAAFhzdHNjAAAAAAAAAAYAAAABAAAATwAAAAEAAAACAAAAAQAAAAEAAAADAAAABwAAAAEAAAAEAAAACAAAAAEAAAAIAAAABwAAAAEAAAAJAAAACAAAAAEAAAKMc3RzegAAAAAAAAAAAAAAngAAABMAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAAQHN0Y28AAAAAAAAADAAACPEAAA0mAAANNAAADVoAAA2EAAANrgAADdgAAA4CAAAOKAAADlIAAA58AAAOpgAAABpzZ3BkAQAAAHJvbGwAAAACAAAAAf//AAAAHHNiZ3AAAAAAcm9sbAAAAAEAAACeAAAAAQAAAGF1ZHRhAAAAWW1ldGEAAAAAAAAAIWhkbHIAAAAAAAAAAG1kaXJhcHBsAAAAAAAAAAAAAAAALGlsc3QAAAAkqXRvbwAAABxkYXRhAAAAAQAAAABMYXZmNjMuMS4xMDEAAAAIZnJlZQAABd1tZGF03ABMYXZjNjMuMS4xMDEAAjBADgEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwAAAnAGBf//bNxF6b3m2Ui3lizYINkj7u94MjY0IC0gY29yZSAxNjUgcjMyMjIgYjM1NjA1YSAtIEguMjY0L01QRUctNCBBVkMgY29kZWMgLSBDb3B5bGVmdCAyMDAzLTIwMjUgLSBodHRwOi8vd3d3LnZpZGVvbGFuLm9yZy94MjY0Lmh0bWwgLSBvcHRpb25zOiBjYWJhYz0wIHJlZj0zIGRlYmxvY2s9MTowOjAgYW5hbHlzZT0weDE6MHgxMTEgbWU9aGV4IHN1Ym1lPTcgcHN5PTEgcHN5X3JkPTEuMDA6MC4wMCBtaXhlZF9yZWY9MSBtZV9yYW5nZT0xNiBjaHJvbWFfbWU9MSB0cmVsbGlzPTEgOHg4ZGN0PTAgY3FtPTAgZGVhZHpvbmU9MjEsMTEgZmFzdF9wc2tpcD0xIGNocm9tYV9xcF9vZmZzZXQ9LTIgdGhyZWFkcz0yIGxvb2thaGVhZF90aHJlYWRzPTEgc2xpY2VkX3RocmVhZHM9MCBucj0wIGRlY2ltYXRlPTEgaW50ZXJsYWNlZD0wIGJsdXJheV9jb21wYXQ9MCBjb25zdHJhaW5lZF9pbnRyYT0wIGJmcmFtZXM9MCB3ZWlnaHRwPTAga2V5aW50PTI1MCBrZXlpbnRfbWluPTEgc2NlbmVjdXQ9NDAgaW50cmFfcmVmcmVzaD0wIHJjX2xvb2thaGVhZD00MCByYz1jcmYgbWJ0cmVlPTEgY3JmPTUxLjAgcWNvbXA9MC42MCBxcG1pbj0wIHFwbWF4PTY5IHFwc3RlcD00IGlwX3JhdGlvPTEuNDAgYXE9MToxLjAwAIAAAAAXZYiEBfyYoAAhfycnJ1111111111114AAAAAGQZo4C/hGAAAAB0GaVAL+EYAAAAAGQZpgF/CMAAAABkGagBfwjAAAAAZBmqAX8IwAAAAGQZrAF/CMAAAABkGa4BfwjAAAAAZBmwAX8IwAAAAGQZsgF/CMARggBwAAAAZBm0AX8IwBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHAAAABkGbYBfwjAEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHAAAABkGbgBfwjAEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHAAAABkGboBfwjAEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHAAAABkGbwBfwjAEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHAAAABkGb4BfwjAEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcAAAAGQZoAF/CMARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcAAAAGQZogF/CMARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcAAAAGQZpAFvCMARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcAAAAGQZpgFfCMARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAc=";

// src/extensions/awake/awake.ts
var awake = {
  id: "awake",
  activate({ subscriptions }) {
    const keeper = new DisplayKeeper();
    const keep2 = () => void keeper.keepOn();
    document.addEventListener("pointerup", keep2);
    document.addEventListener("visibilitychange", keep2);
    subscriptions.push(
      keeper,
      new Disposable(() => {
        document.removeEventListener("pointerup", keep2);
        document.removeEventListener("visibilitychange", keep2);
      })
    );
  }
};
var DisplayKeeper = class {
  #lock = null;
  #video = null;
  async keepOn() {
    if (document.visibilityState === "hidden") return;
    if (await this.#locked()) return;
    if (matchMedia("(pointer: coarse)").matches) this.#play();
  }
  dispose() {
    void this.#lock?.release();
    this.#video?.remove();
  }
  /** Whether the wake lock holds the display on; asks for it. (Left out where the page is not served over https.) */
  async #locked() {
    const wakeLock = navigator.wakeLock;
    if (!wakeLock) return false;
    if (this.#lock && !this.#lock.released) return true;
    try {
      this.#lock = await wakeLock.request("screen");
      return true;
    } catch {
      return false;
    }
  }
  #play() {
    this.#video ??= silentVideo();
    if (this.#video.paused) this.#video.play().catch(() => {
    });
  }
};
function silentVideo() {
  const video = html2`<video class="awake-video" playsinline loop disableremoteplayback src=${SILENT_VIDEO}></video>`;
  document.body.append(video);
  return video;
}

// src/extensions/beat/model/beat-words.ts
var MUSIC_PLAYER = "@music";
function tempoInWords(beat2) {
  if (beat2.fromSong) return "from the song";
  if (!beat2.auto) return "set by hand (TAP or typed): “auto” follows the sound again";
  if (!beat2.input) return "choose a sound input below, or TAP";
  if (hearsNothing(beat2)) return "no sound to follow";
  if (beat2.input === MUSIC_PLAYER) return "from the music player's songs";
  if (beat2.bpm == null) return "listening: the first tempo takes about 4 seconds of music";
  if (beat2.confidence < 0.15) return "keeps the tempo: no clear beat right now";
  return `follows the sound (${Math.round(beat2.confidence * 100)} % sure)`;
}
function hearsNothing(beat2) {
  return !!beat2.input && (!!beat2.error || beat2.silent);
}
function soundProblem(beat2) {
  if (beat2.error) return beat2.error;
  if (!beat2.silent) return "";
  return `“${beat2.input}” is silent: is something playing into it? macOS must also allow the terminal the microphone (System Settings › Privacy & Security › Microphone).`;
}
function inputOptions(beat2) {
  const options = [["", "none"], [MUSIC_PLAYER, "Music player"], ...beat2.devices.map((device) => [device.name, device.name])];
  const isThere = beat2.input === MUSIC_PLAYER || beat2.devices.some((device) => device.name === beat2.input);
  return beat2.input && !isThere ? [...options, [beat2.input, `${beat2.input} (not there)`]] : options;
}
function channelOptions(beat2) {
  const count2 = beat2.devices.find((device) => device.name === beat2.input)?.channels ?? 0;
  const options = [["", "all"]];
  for (let k = 1; k <= count2; k++) options.push([`${k}`, `${k}`]);
  for (let k = 1; k < count2; k += 2) options.push([`${k}-${k + 1}`, `${k} + ${k + 1}`]);
  return options.some(([value]) => value === beat2.channels) ? options : [...options, [beat2.channels, beat2.channels]];
}
function decibels(level) {
  return `${level > 0 ? "+" : ""}${Math.round(level)} dB`;
}

// src/extensions/beat/sound-rows.ts
var LEVEL_HINT = "how loud every scene hears the input: set it once at the sound check (a scene's own “audio” is how strongly that scene reacts)";
var AUTO_HINT = "evens out the loudness of the input: a quiet microphone and a loud desk look alike; the slider then corrects it";
function levelRow(send) {
  const slide2 = () => {
    value.textContent = decibels(Number(range.value));
    fillTrack(range);
    send({ do: "sound", level: Number(range.value) });
  };
  const range = html2`<input class="beat-panel__slider" type="range" min="-20" max="40" step="1" title=${LEVEL_HINT} oninput=${slide2}>`;
  const value = html2`<b class="beat-panel__value"></b>`;
  let evenedOut = false;
  const toggleAuto = () => {
    range.blur();
    send({ do: "sound", autoLevel: !evenedOut });
  };
  const auto = html2`<button class="beat-panel__auto-level" title=${AUTO_HINT} onclick=${toggleAuto}>auto</button>`;
  const heard = heardMeter();
  const show2 = (beat2) => {
    evenedOut = beat2.autoLevel;
    auto.classList.toggle("beat-panel__auto-level--on", evenedOut);
    value.textContent = decibels(beat2.level);
    heard.show(beat2);
    if (document.activeElement === range) return;
    [range.min, range.max] = evenedOut ? ["-12", "12"] : ["-20", "40"];
    range.value = String(beat2.level);
    fillTrack(range);
  };
  return { elements: ["level", html2`<span class="beat-panel__level">${range}${auto}</span>`, value, ...heard.elements], show: show2 };
}
function heardMeter() {
  const bar = html2`<i class="beat-panel__meter-bar"></i>`;
  const meter = html2`<span class="beat-panel__meter">${bar}</span>`;
  const value = html2`<b class="beat-panel__value"></b>`;
  const show2 = ({ loudness, autoLevel }) => {
    bar.style.width = `${loudness ? 100 * (loudness.peak + 60) / 60 : 0}%`;
    bar.className = classes("beat-panel__meter-bar", loudness && meterColor(loudness));
    value.textContent = !loudness ? "–" : loudness.clipping ? "too loud" : `${Math.round(loudness.peak)} dB`;
    meter.title = `how loud the scenes hear the input${autoLevel && loudness ? ` (evened out: ${decibels(loudness.gain)})` : ""}`;
  };
  return { elements: [html2`<span>heard</span>`, meter, value], show: show2 };
}
function meterColor({ clipping, peak }) {
  if (clipping) return "beat-panel__meter-bar--clipping";
  return peak > -3 && "beat-panel__meter-bar--hot";
}
function timeRow(send, { name, hint, longest }) {
  const milliseconds = (seconds2) => `${Math.round(seconds2 * 1e3)} ms`;
  const slide2 = () => {
    const seconds2 = Math.max(1e-3, longest * Number(range.value) ** 3);
    value.textContent = milliseconds(seconds2);
    fillTrack(range);
    send(name === "attack" ? { do: "sound", attack: seconds2 } : { do: "sound", release: seconds2 });
  };
  const range = html2`<input class="beat-panel__slider" type="range" min="0" max="1" step="0.005" title=${hint} oninput=${slide2}>`;
  const value = html2`<b class="beat-panel__value"></b>`;
  const show2 = (beat2) => {
    value.textContent = milliseconds(beat2[name]);
    if (document.activeElement === range) return;
    range.value = String(Math.cbrt(beat2[name] / longest));
    fillTrack(range);
  };
  return { elements: [name, range, value], show: show2 };
}

// src/extensions/beat/beat-panel.ts
var BANDS2 = ["bass", "mid", "high", "all"];
var BeatPanel = class {
  element;
  #parts;
  constructor(send) {
    const tempo = tempoRow(send);
    const says = textLine("beat-panel__says", tempoInWords);
    const levels = levelBars();
    const inputs = inputMenus(send);
    const level = levelRow(send);
    const attack = timeRow(send, { name: "attack", hint: "how fast animated values go up", longest: 1 });
    const release = timeRow(send, { name: "release", hint: "how fast they go down again", longest: 3 });
    const problem = textLine("beat-panel__problem", soundProblem);
    this.#parts = [tempo, says, levels, inputs, level, attack, release, problem];
    this.element = html2`<div class="beat-panel">
      <h4>Tempo</h4>
      ${tempo.element}${says.element}
      <h4>Sound</h4>
      ${levels.element}
      <div class="beat-panel__sound">${inputs.elements}${level.elements}${attack.elements}${release.elements}</div>
      ${problem.element}
    </div>`;
  }
  show(beat2) {
    for (const part of this.#parts) part.show(beat2);
  }
};
function tempoRow(send) {
  const typed = () => {
    if (Number(bpm.value) >= 20) send({ do: "bpm", bpm: Number(bpm.value) });
    bpm.blur();
  };
  const bpm = html2`<input class="beat-panel__bpm" type="number" min="20" max="400" step="any" inputmode="decimal"
    title="the tempo, beats a minute (a typed one turns auto off)" onchange=${typed}>`;
  const button3 = (text, hint, command) => html2`<button class="beat-panel__tempo-button" title=${hint} onclick=${() => send(command())}>${text}</button>`;
  let follows2 = false;
  const auto = button3("auto", "the tempo follows the sound", () => ({ do: "autoTempo", on: !follows2 }));
  const element = html2`<div class="beat-panel__tempo">
    ${bpm}
    ${button3("÷2", "half the tempo", () => ({ do: "scale", scale: "half" }))}
    ${button3("×2", "twice the tempo", () => ({ do: "scale", scale: "double" }))}
    ${button3("1 = now", "now is the one (beat 1)", () => ({ do: "resync" }))}
    ${auto}
  </div>`;
  const show2 = (beat2) => {
    follows2 = beat2.auto;
    auto.classList.toggle("beat-panel__tempo-button--on", follows2);
    if (document.activeElement !== bpm) bpm.value = beat2.bpm == null ? "" : beat2.bpm.toFixed(1);
  };
  return { element, show: show2 };
}
function textLine(name, text) {
  const element = html2`<div class=${name}></div>`;
  return { element, show: (beat2) => void (element.textContent = text(beat2)) };
}
function levelBars() {
  const bars2 = BANDS2.map(() => html2`<i class="beat-panel__band-level"></i>`);
  const element = html2`<div class="beat-panel__bands">${BANDS2.map((band, k) => html2`<span class="beat-panel__band">${bars2[k]}<b class="beat-panel__band-name">${band}</b></span>`)}</div>`;
  const show2 = (beat2) => bars2.forEach((bar, k) => bar.style.height = `${Math.round(beat2.levels[k] * 100)}%`);
  return { element, show: show2 };
}
function inputMenus(send) {
  const input = html2`<select class="beat-panel__menu" onchange=${() => send({ do: "sound", input: input.value, channels: "" })}></select>`;
  const channels = html2`<select class="beat-panel__menu" onchange=${() => send({ do: "sound", channels: channels.value })}></select>`;
  let offered = "";
  const show2 = (beat2) => {
    const offers = JSON.stringify([beat2.devices, beat2.input, beat2.channels]);
    if (offers === offered) return;
    offered = offers;
    setOptions(input, inputOptions(beat2), beat2.input);
    setOptions(channels, channelOptions(beat2), beat2.channels);
    channels.disabled = beat2.input === MUSIC_PLAYER;
  };
  return { elements: ["input", input, "channels", channels], show: show2 };
}
function setOptions(menu3, options, chosen) {
  menu3.replaceChildren(...options.map(([value, label3]) => html2`<option value=${value}>${label3}</option>`));
  menu3.value = chosen;
}

// src/extensions/beat/model/beat-clock.ts
var LIT = 0.6;
var BeatClock = class {
  #told = null;
  /** What the show says at `now` (ms). */
  tell({ beat: beat2, bpm }, now) {
    this.#told = beat2 == null || bpm == null ? null : { beat: beat2, bpm, at: now };
  }
  /** The beat of the bar (0..3) that is lit at `now` (ms); null: none, between two beats or without a tempo. */
  litBeat(now) {
    if (!this.#told) return null;
    const { beat: beat2, bpm, at } = this.#told;
    const current = beat2 + (now - at) / 6e4 * bpm;
    if (current - Math.floor(current) >= LIT) return null;
    return Math.floor((current % 4 + 4) % 4);
  }
};

// src/extensions/beat/beat.ts
var beat = {
  id: "beat",
  activate({ show: show2, window: window3, subscriptions }) {
    const button3 = beatButton();
    const panel = new BeatPanel((command) => show2.send(command));
    const drawPanel = () => {
      if (panel.element.isConnected) panel.show(show2.state.live.beat);
    };
    const open2 = () => {
      const flyout = window3.openFlyout(button3.element, panel.element);
      if (!flyout) return;
      show2.send({ do: "findInputs" });
      drawPanel();
      flyout.place();
    };
    button3.element.onclick = open2;
    const tap = html2`<button class="side-button tap-button" title="Tap: tempo · hold: auto">TAP</button>`;
    tapButton(tap, { tap: () => show2.send({ do: "tap" }), hold: () => show2.send({ do: "autoTempo", on: true }) });
    const draw = () => {
      button3.show(show2.state.live.beat);
      drawPanel();
    };
    subscriptions.push(window3.addTo("topbar", button3.element, 20), window3.addTo("side", tap, 60), show2.onDidChange(["live"], draw), button3);
    draw();
  }
};
var HOLD_MS2 = 600;
function tapButton(button3, act) {
  let timer;
  const letGo = () => {
    clearTimeout(timer);
    button3.classList.remove("tap-button--holding");
  };
  onPress(button3, act.tap);
  button3.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    button3.classList.add("tap-button--holding");
    timer = setTimeout(() => {
      letGo();
      act.hold();
    }, HOLD_MS2);
  });
  for (const name of ["pointerup", "pointercancel", "pointerleave"]) button3.addEventListener(name, letGo);
}
function beatButton() {
  const levels = html2`<span class="beat-button__levels"><i class="beat-button__level"></i><i class="beat-button__level"></i><i class="beat-button__level"></i></span>`;
  const dots = Array.from({ length: 4 }, () => html2`<i class="beat-button__dot"></i>`);
  const tempo = html2`<span class="beat-button__tempo"></span>`;
  const element = html2`<button class="beat-button opens" title="tempo, sound input, level, attack and release">
    ${levels}<span class="beat-button__dots">${dots}</span>${tempo}<small class="beat-button__unit">BPM</small>
  </button>`;
  const clock = new BeatClock();
  const show2 = (now) => {
    clock.tell(now, performance.now());
    tempo.textContent = now.bpm == null ? "–" : now.bpm.toFixed(1);
    tempo.classList.toggle("beat-button__tempo--deaf", now.auto && !now.fromSong && hearsNothing(now));
    [...levels.children].forEach((bar, k) => bar.style.height = `${Math.round(now.levels[k] * 100)}%`);
  };
  let frame = 0;
  const tick = () => {
    const lit = clock.litBeat(performance.now());
    dots.forEach((dot2, k) => dot2.classList.toggle("beat-button__dot--lit", k === lit));
    frame = requestAnimationFrame(tick);
  };
  tick();
  return { element, show: show2, dispose: () => cancelAnimationFrame(frame) };
}

// src/hosts/fader/fader.ts
var CAP = 24;
var Fader = class {
  element;
  /** Under it: which fader of the APC moves it. */
  number = html2`<span class="fader-number"></span>`;
  #hardware = html2`<i class="fader__hardware" hidden></i>`;
  #options;
  #position = 0;
  #drag = null;
  #disabled = false;
  constructor(options) {
    this.#options = options;
    this.element = html2`<div class=${classes("fader", options.look && `fader--${options.look}`)} tabindex="0" role="slider"
        onpointerdown=${(event) => this.#grab(event)} onpointermove=${(event) => this.#move(event)}
        onpointerup=${() => this.#letGo()} onpointercancel=${() => this.#letGo()} onkeydown=${(event) => this.#nudge(event)}>
      <i class="fader__fill"></i>${this.#hardware}<i class="fader__cap"></i>
    </div>`;
    this.show(options.value);
  }
  /** It is in hand: what the show says does not move it. */
  get held() {
    return this.#drag !== null;
  }
  show(value) {
    const { min, max } = this.#options;
    this.#position = clamp01((value - min) / (max - min)) || 0;
    this.element.style.setProperty("--p", String(this.#position));
  }
  /** It does not move (the beat or the sound does). */
  setDisabled(disabled) {
    this.#disabled = disabled;
    this.element.classList.toggle("fader--off", disabled);
  }
  /** Fader `n` of the APC moves it (null: none): where that is until it has picked up the value. */
  mark(hardware, n) {
    this.#hardware.hidden = hardware?.hardware == null || hardware.pickedUp;
    this.#hardware.style.setProperty("--hardware", String(hardware?.hardware ?? 0));
    this.number.textContent = hardware ? `fader ${n}` : "";
    this.number.classList.toggle("fader-number--picked-up", !!hardware?.pickedUp);
  }
  #moveTo(position) {
    const { min, max } = this.#options;
    this.show(min + clamp01(position) * (max - min));
    this.#options.onValue(min + this.#position * (max - min));
  }
  #grab(event) {
    if (this.#disabled) return;
    this.element.setPointerCapture(event.pointerId);
    this.#drag = { y: event.clientY, position: this.#position };
    this.#options.onHold?.(true);
  }
  #move(event) {
    if (!this.#drag || event.clientY === this.#drag.y) return;
    this.#moveTo(this.#drag.position + (this.#drag.y - event.clientY) / (this.element.clientHeight - CAP));
  }
  #letGo() {
    if (!this.#drag) return;
    this.#drag = null;
    this.#options.onHold?.(false);
  }
  /** The arrow keys move it by a hundredth. */
  #nudge(event) {
    const step = event.key === "ArrowUp" ? 0.01 : event.key === "ArrowDown" ? -0.01 : 0;
    if (!step || this.#disabled) return;
    event.preventDefault();
    this.#moveTo(this.#position + step);
  }
};

// src/extensions/brightness/brightness.ts
var SEND_EVERY_MS = 50;
var APC_FADER = 9;
var KEPT2 = "cn-master-fader";
var brightness = {
  id: "brightness",
  activate({ show: show2, window: window3, subscriptions }) {
    let job = kept(KEPT2) === "bright" ? "bright" : "bar";
    const sendBright = throttled((level) => show2.sendToMe({ do: "brightness", brightness: level }));
    const sendBar = throttled((position) => show2.sendToMe({ do: "transitionBar", position }));
    const value = html2`<span class="control__value"></span>`;
    const dragged3 = (level) => {
      if (job === "bright") {
        writeBright(level);
        sendBright(level);
      } else {
        sendBar(level);
      }
    };
    const fader2 = new Fader({ min: 0, max: 1, value: 0, onValue: dragged3 });
    const switchTo = (next) => {
      job = next;
      keep(KEPT2, next);
      draw();
    };
    const choice2 = (to, label3, hint) => html2`<button class=${classes("master-fader__job", `master-fader__job--${to}`)} title=${hint} onclick=${() => switchTo(to)}>${label3}</button>`;
    const jobs = html2`<div class="master-fader__jobs">${choice2("bar", "T-BAR", "Transition")}${choice2("bright", "BRIGHT", "Brightness")}</div>`;
    const element = html2`<div class="control control--vertical brightness master-fader">${jobs}${value}${fader2.element}${fader2.number}</div>`;
    const writeBright = (level) => {
      value.textContent = `${Math.round(level * 100)}%`;
      element.classList.toggle("brightness--dimmed", level < 0.995);
    };
    let apcWas = null;
    function followApc(apc2) {
      const at = apc2?.hardware ?? null;
      if (apc2 && at !== null && apcWas !== null && at !== apcWas) {
        const moves = apcJob(apc2);
        if (moves !== job) {
          job = moves;
          keep(KEPT2, moves);
        }
      }
      apcWas = at;
    }
    function draw() {
      const me = show2.activeMe;
      const { controller } = show2.state.live;
      const apc2 = controller.device ? controller.faders[APC_FADER - 1] ?? null : null;
      followApc(apc2);
      for (const button3 of jobs.children) button3.classList.toggle("master-fader__job--on", button3.classList.contains(`master-fader__job--${job}`));
      element.title = job === "bar" ? "" : "dims everything this ME sends out (not the multiview)";
      fader2.mark(apc2, APC_FADER);
      if (fader2.held) return;
      if (job === "bright") {
        fader2.show(me.brightness);
        writeBright(me.brightness);
      } else {
        fader2.show(barNow(me));
        value.textContent = me.transitionPosition == null ? "" : `${Math.round(me.transitionPosition * 100)}%`;
        element.classList.remove("brightness--dimmed");
      }
    }
    subscriptions.push(window3.addTo("desk", element, 90), show2.onDidChange(["show", "live"], draw));
    draw();
  }
};
function apcJob(apc2) {
  return apc2.label === "transition" ? "bar" : "bright";
}
function barNow({ barRest, transitionPosition }) {
  const mix = transitionPosition ?? 0;
  return barRest > 0.5 ? 1 - mix : mix;
}
function throttled(send) {
  let sentAt = 0;
  let timer;
  return (value) => {
    const now = () => {
      sentAt = Date.now();
      send(value);
    };
    clearTimeout(timer);
    const wait = SEND_EVERY_MS - (Date.now() - sentAt);
    if (wait <= 0) now();
    else timer = setTimeout(now, wait);
  };
}

// src/extensions/colors/model/color-wheel.ts
var HARMONIES = [
  [null, "free", "each colour on its own"],
  ["similar", "similar", "neighbours on the wheel"],
  ["monochrome", "one hue", "all in the hue of colA"],
  ["complementary", "opposite", "colB opposite colA"],
  ["splitComplementary", "split", "colB and colC beside the opposite of colA"],
  ["triad", "triad", "a third of the wheel apart"]
];
var RADIUS = 0.45;
function hsvOf([red, green, blue]) {
  const bright = Math.max(red, green, blue);
  const range = bright - Math.min(red, green, blue);
  if (range < 1e-6) return { hue: 0, strong: 0, bright };
  const sixth = bright === red ? ((green - blue) / range + 6) % 6 : bright === green ? (blue - red) / range + 2 : (red - green) / range + 4;
  return { hue: sixth / 6, strong: range / bright, bright };
}
function colorOf({ hue, strong, bright }, alpha) {
  const channel = (n) => {
    const k = (n + hue * 6) % 6;
    return bright - bright * strong * clamp01(Math.min(k, 4 - k));
  };
  return [channel(5), channel(3), channel(1), alpha];
}
function hsvAfter(before, color) {
  const next = hsvOf(color);
  return { hue: next.strong ? next.hue : before.hue, strong: next.bright ? next.strong : before.strong, bright: next.bright };
}
function placeOf({ hue, strong }) {
  const angle = hue * 2 * Math.PI;
  return { x: 0.5 + RADIUS * strong * Math.sin(angle), y: 0.5 - RADIUS * strong * Math.cos(angle) };
}
function hsvAt({ x, y }, before) {
  const [right, up] = [x - 0.5, 0.5 - y];
  const hue = (Math.atan2(right, up) / (2 * Math.PI) + 1) % 1;
  return { hue, strong: Math.min(1, Math.hypot(right, up) / RADIUS), bright: before.bright < 0.02 ? 1 : before.bright };
}
function typedHex(text) {
  const hex = text.trim().replace(/^#?/, "#");
  return /^#[0-9a-f]{6}$/i.test(hex) ? hex : null;
}
function canConnect(colors2) {
  const roles = colors2.filter(({ label: label3 }) => /^(colA|colB|colC|colBg)$/.test(label3));
  return roles.length > 1 && roles.some(({ label: label3 }) => label3 === "colA");
}
function isColor(param) {
  return param.kind === "color";
}

// src/extensions/colors/color-disc.ts
var ColorDisc = class {
  element;
  #dots;
  #disabled = false;
  constructor(colors2, picked, handlers) {
    this.#dots = new Map(colors2.map((color) => [color.name, dot(color, color.name === picked.name ? null : handlers.onPick)]));
    this.element = html2`<div class="color-disc">${[...this.#dots.values()]}</div>`;
    this.#follow(handlers);
  }
  /** Puts the dot of the colour `name` where `color` is. */
  place(name, hsv, color) {
    const { style } = this.#dots.get(name);
    const { x, y } = placeOf(hsv);
    style.left = `${x * 100}%`;
    style.top = `${y * 100}%`;
    style.background = toHex(color);
  }
  setDisabled(disabled) {
    this.#disabled = disabled;
    this.element.classList.toggle("color-disc--off", disabled);
  }
  #follow({ onTurn, onHold }) {
    const disc = this.element;
    const turn2 = (event) => {
      const at = disc.getBoundingClientRect();
      onTurn({ x: (event.clientX - at.left) / at.width, y: (event.clientY - at.top) / at.height });
    };
    disc.onpointerdown = (event) => {
      if (this.#disabled) return;
      disc.setPointerCapture(event.pointerId);
      onHold(true);
      turn2(event);
    };
    disc.onpointermove = (event) => {
      if (disc.hasPointerCapture(event.pointerId)) turn2(event);
    };
    disc.onpointerup = disc.onpointercancel = () => onHold(false);
  }
};
function dot(color, pick) {
  const press = (event) => {
    event.stopPropagation();
    pick?.(color);
  };
  const name = color.label.replace(/^col(?=.)/, "");
  return html2`<button class=${classes("color-disc__dot", !pick && "color-disc__dot--picked")} title=${color.label} onpointerdown=${press}>${name}</button>`;
}

// src/extensions/colors/color-picker.ts
var ColorPicker = class {
  element;
  #param;
  #target;
  #others;
  #disc;
  #bright = html2`<input class="color-picker__input" type="range" min="0" max="1" step="0.005">`;
  #hex = html2`<input class="color-picker__input color-picker__hex" type="text" maxlength="7" spellcheck="false" autocomplete="off">`;
  #note = html2`<span class="color-picker__note"></span>`;
  #moved = html2`<p class="color-picker__moved"></p>`;
  #harmonies;
  #now = { hue: 0, strong: 0, bright: 1 };
  #alpha = 1;
  /** In hand: what the target says does not move it. */
  #held = false;
  /** `pick`: another colour of the scene is wanted instead. */
  constructor(param, target, pick) {
    this.#param = param;
    this.#target = target;
    const colors2 = target.scene.params.filter(isColor);
    this.#others = colors2.filter(({ name }) => name !== param.name);
    this.#disc = new ColorDisc(colors2, param, {
      onTurn: (place4) => this.#change(hsvAt(place4, this.#now)),
      onHold: (held) => this.#hold(held),
      onPick: pick
    });
    this.#followInputs();
    this.#harmonies = target.harmony && canConnect(colors2) ? harmonyButtons(target.harmony) : [];
    this.element = html2`<div class="color-picker">
      <h4>${param.label}${this.#note}</h4>
      <div class="color-picker__row">${this.#disc.element}<div class="color-picker__side">
        <span>brightness</span>${this.#bright}<span>colour</span>${this.#hex}${this.#moved}
      </div></div>
      ${this.#harmonies.length ? html2`<div class="color-picker__together"><h4>Colours together</h4><div class="segmented color-picker__harmonies">${this.#harmonies}</div></div>` : null}
    </div>`;
    this.sync();
  }
  /** Shows what the target has now; the colour in hand stays. */
  sync() {
    const { harmony, movedNote } = this.#target;
    for (const other of this.#others) {
      const color2 = this.#colorOf(other);
      this.#disc.place(other.name, hsvOf(color2), color2);
    }
    const isMoved2 = this.#target.isMoved(this.#param);
    this.#disc.setDisabled(isMoved2);
    this.#bright.disabled = this.#hex.disabled = isMoved2;
    this.#moved.textContent = isMoved2 ? movedNote ?? "" : "";
    this.#note.textContent = harmony?.note?.() ?? "";
    this.#harmonies.forEach((button3, k) => button3.classList.toggle("segmented__button--chosen", HARMONIES[k][0] === harmony?.now()));
    if (this.#held) return;
    const color = this.#colorOf(this.#param);
    this.#now = hsvAfter(this.#now, color);
    this.#alpha = color[3] ?? 1;
    this.#showNow(color);
  }
  /** Lets go of what is in hand: it is closed, or shows another colour. */
  dispose() {
    this.#hold(false);
  }
  #colorOf(param) {
    const value = this.#target.valueOf(param);
    return Array.isArray(value) ? value : [0, 0, 0, 1];
  }
  #hold(held) {
    if (held === this.#held) return;
    this.#held = held;
    this.#target.hold?.(this.#param, held);
  }
  /** Changed by hand: shown and set. */
  #change(next) {
    const color = colorOf(next, this.#alpha);
    this.#now = next;
    this.#showNow(color);
    this.#target.set(this.#param, color);
  }
  /** Shows the colour `color`, which `#now` is on the wheel. */
  #showNow(color) {
    this.#disc.place(this.#param.name, this.#now, color);
    if (document.activeElement !== this.#hex) this.#hex.value = toHex(color);
    this.#bright.value = String(this.#now.bright);
    fillTrack(this.#bright);
  }
  #followInputs() {
    const [bright, hex] = [this.#bright, this.#hex];
    bright.onpointerdown = () => this.#hold(true);
    bright.onpointerup = bright.onpointercancel = () => this.#hold(false);
    bright.oninput = () => this.#change({ ...this.#now, bright: Number(bright.value) });
    hex.onchange = () => {
      const typed = typedHex(hex.value);
      if (typed) this.#change(hsvOf(fromHex(typed)));
      hex.blur();
      this.#showNow(colorOf(this.#now, this.#alpha));
    };
  }
};
function harmonyButtons(harmony) {
  return HARMONIES.map(([each, label3, hint]) => html2`<button class="segmented__button" title=${hint} onclick=${() => harmony.choose(each)}>${label3}</button>`);
}

// src/extensions/colors/colors.ts
var PARTS = ["show", "controls", "live", "timelines"];
var colors = {
  id: "colors",
  activate({ show: show2, window: window3, controls, subscriptions }) {
    subscriptions.push(
      controls.registerColorPicker((param, target, anchor) => {
        if (isColor(param)) open({ show: show2, window: window3 }, { param, target, anchor });
      })
    );
  }
};
function open({ show: show2, window: window3 }, { param, target, anchor }) {
  const place4 = html2`<div></div>`;
  let picker = null;
  const pick = (next) => {
    picker?.dispose();
    picker = new ColorPicker(next, target, pick);
    place4.replaceChildren(picker.element);
  };
  pick(param);
  const flyout = window3.openFlyout(anchor, place4);
  if (!flyout) return;
  const follow2 = () => {
    if (target.isShown?.() === false || !hasColor(target, param)) flyout.close();
    else picker?.sync();
  };
  const following = Disposable.from(show2.onDidChange(PARTS, follow2), target.onDidChange?.(follow2) ?? new Disposable(() => {
  }));
  flyout.onDidClose(() => {
    following.dispose();
    picker?.dispose();
  });
}
function hasColor(target, { name }) {
  return target.scene.params.some((param) => param.name === name);
}

// src/hosts/dialog/dialog.ts
function openDialog(host, content, name = "") {
  const dialog = html2`<dialog class=${`dialog ${name}`.trim()}>${content}</dialog>`;
  dialog.addEventListener("close", () => dialog.remove());
  host.append(dialog);
  dialog.showModal();
  return dialog;
}
function confirmInterruption(host, { question, effects, onAir, confirm }) {
  return new Promise((answer) => {
    const yes = () => {
      answer(true);
      dialog.close();
    };
    const dialog = openDialog(host, html2`<div>
      <h3 class="dialog__title">${question}</h3>
      ${onAir.length ? html2`<p class="dialog__on-air">ON AIR NOW: ${onAir.join(", ")}</p>` : null}
      <ul class="dialog__effects">${effects.map((effect) => html2`<li class="dialog__effect">${effect}</li>`)}</ul>
      <div class="dialog__buttons">
        <button class="dialog__button" autofocus onclick=${() => dialog.close()}>Cancel</button>
        <button class="dialog__button dialog__button--go" onclick=${yes}>${confirm}</button>
      </div>
    </div>`);
    dialog.addEventListener("close", () => answer(false));
  });
}

// src/extensions/delay-measure/camera.ts
var GRID = { columns: 32, rows: 18 };
var Camera = class {
  video = html2`<video class="delay-measure__video" autoplay muted playsinline></video>`;
  #canvas = html2`<canvas width=${GRID.columns} height=${GRID.rows}></canvas>`;
  #context = this.#canvas.getContext("2d", { willReadFrequently: true });
  #stream = null;
  #recording = null;
  #timing = "expectedDisplayTime";
  /** which opening the frames are of: those of a camera closed since are let go */
  #opened = 0;
  get timing() {
    return this.#timing;
  }
  /** The camera with `deviceId` ("": the first) shows its picture; as many frames a second as it has, up to 60. */
  async open(deviceId) {
    this.close();
    const video = { deviceId: deviceId ? { exact: deviceId } : void 0, frameRate: { ideal: 60 }, width: { ideal: 640 } };
    this.#stream = await navigator.mediaDevices.getUserMedia({ video });
    this.video.srcObject = this.#stream;
    this.#next(++this.#opened);
  }
  record() {
    this.#recording = [];
  }
  /** What it recorded since `record`. */
  stop() {
    const frames = this.#recording ?? [];
    this.#recording = null;
    return frames;
  }
  close() {
    this.#stream?.getTracks().forEach((track) => track.stop());
    this.#stream = null;
    this.video.srcObject = null;
  }
  #next(opened) {
    this.video.requestVideoFrameCallback((now, frame) => this.#frame(opened, now, frame));
  }
  #frame(opened, now, frame) {
    if (opened !== this.#opened || !this.#stream) return;
    this.#next(opened);
    this.#timing = frame.captureTime !== void 0 ? "captureTime" : "expectedDisplayTime";
    if (!this.#recording) return;
    this.#recording.push({ time: frame.captureTime ?? frame.expectedDisplayTime ?? now, cells: this.#cells() });
  }
  /** The mean brightness of each cell (0..255). */
  #cells() {
    this.#context.drawImage(this.video, 0, 0, GRID.columns, GRID.rows);
    const { data } = this.#context.getImageData(0, 0, GRID.columns, GRID.rows);
    return Array.from({ length: GRID.columns * GRID.rows }, (_, i) => 0.299 * data[i * 4] + 0.587 * data[i * 4 + 1] + 0.114 * data[i * 4 + 2]);
  }
};
async function devices(kind) {
  const all = await navigator.mediaDevices.enumerateDevices();
  return all.filter((device) => device.kind === kind).map(({ deviceId, label: label3 }, i) => ({ id: deviceId, label: label3 || `${kind === "videoinput" ? "Camera" : "Microphone"} ${i + 1}` }));
}

// src/extensions/delay-measure/model/robust.ts
var MAD_TO_SIGMA = 1.4826;
var KEPT_WITHIN = 3;
function median(values) {
  const sorted = [...values].sort((a, b) => a - b);
  const middle = sorted.length >> 1;
  return sorted.length % 2 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2;
}
function madSigma(values) {
  const centre2 = median(values);
  return MAD_TO_SIGMA * median(values.map((value) => Math.abs(value - centre2)));
}
function robust(values, tolerance) {
  if (!values.length) return null;
  const centre2 = median(values);
  const within = Math.max(KEPT_WITHIN * madSigma(values), tolerance);
  const kept3 = values.filter((value2) => Math.abs(value2 - centre2) <= within);
  const value = median(kept3);
  const spread = Math.sqrt(kept3.reduce((sum, each) => sum + (each - value) ** 2, 0) / kept3.length);
  return { value, spread, count: kept3.length, dropped: values.length - kept3.length };
}

// src/extensions/delay-measure/model/audio-onsets.ts
var WINDOW = 2e-3;
var QUIET_BEFORE = 0.02;
var BELONGS = 0.25;
var ABOVE_ROOM = 8;
var LEAST = 0.01;
var RISE = 0.25;
var RISE_MOST = 1e-3;
function audioOnsets({ samples, rate, start }) {
  const window3 = Math.max(1, Math.round(WINDOW * rate));
  const loudest = windowPeaks(samples, window3);
  const threshold = Math.max(ABOVE_ROOM * median(loudest), LEAST);
  const quiet = Math.ceil(QUIET_BEFORE * rate / window3);
  const onsets = [];
  let free = 0;
  for (let i = 0; i < samples.length; i++) {
    if (i < free || Math.abs(samples[i]) <= threshold || !quietBefore(loudest.slice(Math.max(0, Math.floor(i / window3) - quiet), Math.floor(i / window3)), threshold)) continue;
    onsets.push(start + riseStart(samples, i, threshold * RISE, Math.round(RISE_MOST * rate)) / rate);
    free = i + Math.round(BELONGS * rate);
  }
  return onsets;
}
function windowPeaks(samples, window3) {
  const peaks = [];
  for (let from2 = 0; from2 < samples.length; from2 += window3) {
    let peak = 0;
    for (let i = from2; i < Math.min(from2 + window3, samples.length); i++) peak = Math.max(peak, Math.abs(samples[i]));
    peaks.push(peak);
  }
  return peaks;
}
function quietBefore(before, threshold) {
  return before.every((peak) => peak <= threshold);
}
function riseStart(samples, i, level, most) {
  let at = i;
  while (at > 0 && i - at < most && Math.abs(samples[at - 1]) > level) at--;
  return at;
}
function joined(chunks, rate) {
  const first = chunks[0]?.frame ?? 0;
  const end = chunks.reduce((most, { frame, samples: samples2 }) => Math.max(most, frame + samples2.length), first);
  const samples = new Float32Array(end - first);
  let filled = 0;
  for (const chunk of chunks) {
    const at = Math.max(chunk.frame - first, filled);
    samples.set(chunk.samples.subarray(at - (chunk.frame - first)), at);
    filled = Math.max(filled, chunk.frame - first + chunk.samples.length);
  }
  return { samples, rate, start: first / rate };
}

// src/extensions/delay-measure/model/clock.ts
function clockOffset(pairs) {
  return median(pairs.map(({ context, page }) => page - context * 1e3));
}
function onPageClock(context, offset) {
  return context * 1e3 + offset;
}

// src/extensions/delay-measure/microphone.ts
var TAP = `registerProcessor("delay-measure-tap", class extends AudioWorkletProcessor {
  constructor() { super(); this.piece = new Float32Array(4096); this.filled = 0; this.frame = 0; }
  process(inputs) {
    const input = inputs[0] && inputs[0][0];
    if (!input) return true;
    if (!this.filled) this.frame = currentFrame;
    this.piece.set(input, this.filled);
    this.filled += input.length;
    if (this.filled > this.piece.length - 128) {
      this.port.postMessage({ frame: this.frame, samples: this.piece.slice(0, this.filled) });
      this.filled = 0;
    }
    return true;
  }
});`;
var CLOCK_EVERY = 50;
var Microphone = class {
  #context = null;
  #stream = null;
  #chunks = null;
  #pairs = [];
  #clock;
  async open(deviceId) {
    this.close();
    const audio = { deviceId: deviceId ? { exact: deviceId } : void 0, echoCancellation: false, noiseSuppression: false, autoGainControl: false, channelCount: 1 };
    this.#stream = await navigator.mediaDevices.getUserMedia({ audio });
    const context = this.#context = new AudioContext({ latencyHint: "interactive" });
    const module = URL.createObjectURL(new Blob([TAP], { type: "text/javascript" }));
    await context.audioWorklet.addModule(module);
    URL.revokeObjectURL(module);
    const tap = new AudioWorkletNode(context, "delay-measure-tap");
    tap.port.onmessage = ({ data }) => this.#chunks?.push(data);
    const silent = new GainNode(context, { gain: 0 });
    context.createMediaStreamSource(this.#stream).connect(tap).connect(silent).connect(context.destination);
    await context.resume();
  }
  record() {
    this.#chunks = [];
    this.#pairs = [];
    this.#readClock();
    this.#clock = setInterval(() => this.#readClock(), CLOCK_EVERY);
  }
  /** When sharp sounds began since `record`, on the page's clock (ms). */
  stop() {
    clearInterval(this.#clock);
    const chunks = this.#chunks ?? [];
    this.#chunks = null;
    if (!this.#context || !chunks.length || !this.#pairs.length) return [];
    const offset = clockOffset(this.#pairs);
    return audioOnsets(joined(chunks, this.#context.sampleRate)).map((context) => onPageClock(context, offset));
  }
  close() {
    clearInterval(this.#clock);
    this.#stream?.getTracks().forEach((track) => track.stop());
    void this.#context?.close();
    [this.#stream, this.#context, this.#chunks] = [null, null, null];
  }
  /** The sound's clock beside the page's: as the browser pairs them for what is heard now (`getOutputTimestamp`), else as they are
   *  read one after the other. Either is off by a constant, which the claps measure with the camera. */
  #readClock() {
    const context = this.#context;
    if (!context) return;
    const stamp = context.getOutputTimestamp?.();
    const paired = stamp?.contextTime && stamp.performanceTime ? { context: stamp.contextTime, page: stamp.performanceTime } : null;
    this.#pairs.push(paired ?? { context: context.currentTime, page: performance.now() });
  }
};

// src/extensions/delay-measure/model/pairs.ts
function pairedDifferences(seen, heard, window3) {
  const candidates = seen.flatMap((picture2, s) => heard.map((sound, h) => ({ s, h, difference: picture2 - sound })));
  const fitting = candidates.filter(({ difference }) => difference >= window3.least && difference <= window3.most);
  fitting.sort((a, b) => Math.abs(a.difference - window3.likely) - Math.abs(b.difference - window3.likely));
  const [pictures, sounds] = [/* @__PURE__ */ new Map(), /* @__PURE__ */ new Set()];
  for (const { s, h, difference } of fitting) {
    if (pictures.has(s) || sounds.has(h)) continue;
    pictures.set(s, difference);
    sounds.add(h);
  }
  return [...pictures].sort(([a], [b]) => a - b).map(([, difference]) => difference);
}

// src/extensions/delay-measure/model/video-events.ts
var BEFORE = 4;
var TOP_PART = 0.05;
var SIGMAS = 8;
var LEAST_RISE = 10;
var LEAST_MOTION = 2;
var ONE_EVENT = 300;
function flashTimes(frames, flashMs) {
  const rises = frames.map((_, i) => i < BEFORE ? 0 : rise(frames, i));
  const runs2 = eventRuns(frames, rises, LEAST_RISE);
  return runs2.map(({ from: from2, to }) => centre(frames, rises, from2 - 1, to + 1) - flashMs / 2);
}
function clapTimes(frames) {
  const motion = frames.map((frame, i) => i ? moved(frames[i - 1], frame) : 0);
  return eventRuns(frames, motion, LEAST_MOTION).map(({ from: from2, to }) => met(frames, Math.max(0, from2 - 2), to));
}
function rise(frames, i) {
  const { cells } = frames[i];
  const rises = cells.map((cell, c) => cell - median(frames.slice(i - BEFORE, i).map((frame) => frame.cells[c])));
  const top = rises.sort((a, b) => b - a).slice(0, Math.max(1, Math.round(cells.length * TOP_PART)));
  return top.reduce((sum, each) => sum + each, 0) / top.length;
}
function moved(before, frame) {
  return frame.cells.reduce((sum, cell, c) => sum + Math.abs(cell - before.cells[c]), 0) / frame.cells.length;
}
function eventRuns(frames, signal, least) {
  const threshold = Math.max(Math.min(median(signal) + SIGMAS * madSigma(signal), Math.max(...signal) / 2), least);
  const runs2 = [];
  signal.forEach((value, i) => {
    if (value <= threshold) return;
    const last = runs2.at(-1);
    if (last && frames[i].time - frames[last.to].time < ONE_EVENT) last.to = i;
    else runs2.push({ from: i, to: i });
  });
  return runs2;
}
function centre(frames, rises, from2, to) {
  let [sum, weights] = [0, 0];
  for (let i = Math.max(0, from2); i <= Math.min(to, frames.length - 1); i++) {
    const weight = Math.max(0, rises[i]);
    sum += weight * frames[i].time;
    weights += weight;
  }
  return sum / weights;
}
function met(frames, base, to) {
  const last = Math.min(to + 2, frames.length - 1);
  const away = frames.slice(base, last + 1).map((frame) => moved(frames[base], frame));
  const farthest = Math.max(...away);
  let steepest = 1;
  for (let k = 2; k < away.length; k++) if (away[k] - away[k - 1] > away[steepest] - away[steepest - 1]) steepest = k;
  const [at, before] = [frames[base + steepest].time, frames[base + steepest - 1].time];
  const slope = (away[steepest] - away[steepest - 1]) / (at - before);
  return at + (farthest - away[steepest]) / slope;
}

// src/extensions/delay-measure/model/delay-measure-model.ts
var FLASHES = 8;
var FLASHES_LAST_MS = (FLASHES + 1.5) * 1e3;
var CLAPS = 5;
var CLAPS_LAST_MS = 9e3;
var DELAY = { least: -500, most: 1e3 };
var CLAP_WINDOW = { least: -50, most: 300, likely: 60 };
var FLASH_REACH = 450;
var TOLERANCE = 8;
function calibrated(frames, onsets) {
  const differences = pairedDifferences(clapTimes(frames), onsets, CLAP_WINDOW);
  const late = robust(differences, TOLERANCE);
  if (!late || late.count < 3) return { failed: `${late?.count ?? 0} claps seen and heard: clap again.` };
  return { late: late.value, spread: late.spread, claps: late.count };
}
function measured(frames, onsets, test) {
  const late = test.camera.late;
  const window3 = { least: late - FLASH_REACH, most: late + FLASH_REACH, likely: late };
  const early = robust(pairedDifferences(flashTimes(frames, test.flashMs), onsets, window3), TOLERANCE);
  if (!early || early.count < FLASHES / 2) return { failed: `${early?.count ?? 0} of ${FLASHES} flashes seen and heard: is the camera on the wall?` };
  const soundEarly = early.value - late;
  const delay = Math.min(Math.max(Math.round(test.delay + soundEarly), DELAY.least), DELAY.most);
  return { soundEarly, spread: Math.hypot(early.spread, test.camera.spread), flashes: early.count, delay };
}
function resultLine({ soundEarly, spread, flashes }) {
  const ms = Math.round(Math.abs(soundEarly));
  const how = ms === 0 ? "Sound on time" : `Sound ${ms} ms ${soundEarly > 0 ? "early" : "late"}`;
  return `${how} · ±${Math.round(spread)} ms · ${flashes} flashes`;
}
function cameraLine({ late, spread, claps }) {
  return `Camera ${Math.round(late)} ms late · ±${Math.round(spread)} ms · ${claps} claps`;
}
function calibrationKey(camera, timing) {
  return `laterna.delay-measure.camera:${camera}:${timing}`;
}
function readCalibration(kept3) {
  try {
    const value = kept3 ? JSON.parse(kept3) : null;
    return value && [value.late, value.spread, value.claps].every(Number.isFinite) ? value : null;
  } catch {
    return null;
  }
}
function outputChoices(routes) {
  return routes.filter((route) => route.open !== false).map((route) => ({ route, label: label(route) }));
}
function label(route) {
  const sink = route.decklink ?? route.syphon ?? (route.window ? `Window ${route.window.id}` : "output");
  const shows2 = route.multiview ? "multiview" : `${route.me} ${route.feed}`;
  return `${route.name ?? sink} · ${shows2}`;
}
function flashInterruption({ route, label: label3 }, mes2) {
  const me = mes2.find(({ name }) => name === route.me);
  const onAir = me && !route.multiview && isSeen(me) ? [me.name] : [];
  return {
    question: "Flash this output?",
    effects: [`${FLASHES} white frames on ${label3}, a second apart, over all it shows.`, "A click on the PA with each."],
    onAir,
    confirm: "flash"
  };
}
function isSeen(me) {
  return (me.program !== null || me.dsks.some(({ onAir }) => onAir)) && !me.fadeToBlack?.on;
}

// src/extensions/delay-measure/delay-dialog.ts
var DelayDialog = class {
  #show;
  #camera = new Camera();
  #microphone = new Microphone();
  #cameras = html2`<select class="delay-measure__select" aria-label="camera"></select>`;
  #microphones = html2`<select class="delay-measure__select" aria-label="microphone"></select>`;
  #outputs = html2`<select class="delay-measure__select" aria-label="output"></select>`;
  #cameraLine = html2`<p class="delay-measure__line">Camera not calibrated.</p>`;
  #result = html2`<p class="delay-measure__line" role="status"></p>`;
  #calibrate = html2`<button class="dialog__button" onclick=${() => void this.#calibrated()}>Calibrate</button>`;
  #measure = html2`<button class="dialog__button dialog__button--go" onclick=${() => void this.#measured()}>Measure</button>`;
  #apply = html2`<button class="dialog__button dialog__button--go" hidden></button>`;
  #dialog = null;
  #choices = [];
  #flashMs = 20;
  #busy = false;
  constructor(show2) {
    this.#show = show2;
  }
  open(host) {
    if (!window.isSecureContext || !navigator.mediaDevices) {
      openDialog(host, elsewhere());
      return;
    }
    const dialog = this.#dialog = openDialog(host, this.#page(), "delay-measure");
    dialog.addEventListener("close", () => this.#close());
    void this.#start();
  }
  #page() {
    const label3 = (text, field) => html2`<label class="delay-measure__field"><span class="delay-measure__label">${text}</span>${field}</label>`;
    this.#cameras.onchange = () => void this.#openCamera();
    this.#microphones.onchange = () => void this.#microphone.open(this.#microphones.value);
    return html2`<div>
      <h3 class="dialog__title">Sound delay</h3>
      <p class="delay-measure__lead">Stand where the audience is.</p>
      ${label3("Camera", this.#cameras)}
      <p class="delay-measure__hint">iPhone as camera (Continuity Camera): iPhone near this Mac, same Apple ID, Wi-Fi and Bluetooth on. It then shows in this list; take its microphone too.</p>
      ${label3("Microphone", this.#microphones)}
      ${this.#camera.video}
      <h4 class="delay-measure__step">1 · Camera</h4>
      ${this.#cameraLine}
      <div class="dialog__buttons delay-measure__buttons">${this.#calibrate}</div>
      <h4 class="delay-measure__step">2 · Flashes</h4>
      ${label3("Output", this.#outputs)}
      ${this.#result}
      <div class="dialog__buttons delay-measure__buttons">${this.#apply}${this.#measure}</div>
      <div class="dialog__buttons"><button class="dialog__button" onclick=${() => this.#dialog?.close()}>Close</button></div>
    </div>`;
  }
  /** The camera and microphone allowed, their lists filled, the outputs looked up. */
  async #start() {
    try {
      await this.#camera.open("");
      await this.#microphone.open("");
    } catch (error) {
      this.#say(`Camera or microphone: ${error instanceof Error ? error.message : error}`);
    }
    fill(this.#cameras, await devices("videoinput"));
    fill(this.#microphones, await devices("audioinput"));
    await this.#microphone.open(this.#microphones.value).catch(() => null);
    await this.#openCamera();
    const outputs = await getJson("/api/outputs").catch(() => null);
    this.#choices = outputChoices(outputs?.routes ?? []);
    this.#flashMs = 1e3 / (outputs?.frameRate || 50);
    this.#outputs.replaceChildren(...this.#choices.map(({ label: label3 }, i) => html2`<option value=${i}>${label3}</option>`));
    this.#drawButtons();
  }
  async #openCamera() {
    await this.#camera.open(this.#cameras.value).catch((error) => this.#say(`Camera: ${error instanceof Error ? error.message : error}`));
    this.#drawLateness();
  }
  /** This camera's lateness as kept on this device. */
  #lateness() {
    return readCalibration(kept(this.#key()));
  }
  #key() {
    return calibrationKey(this.#cameras.selectedOptions[0]?.textContent ?? "", this.#camera.timing);
  }
  #drawLateness() {
    const late = this.#lateness();
    this.#cameraLine.textContent = late ? cameraLine(late) : "Camera not calibrated.";
    this.#drawButtons();
  }
  #drawButtons() {
    const setup = this.#show.state.show.mode === "setup";
    this.#calibrate.disabled = this.#busy;
    this.#measure.disabled = this.#busy || !setup || !this.#lateness() || !this.#choices.length;
    this.#measure.title = !setup ? "Setup only" : !this.#lateness() ? "Calibrate first" : "";
  }
  async #calibrated() {
    this.#apply.hidden = true;
    const recorded = await this.#record(`Clap ${CLAPS}× in front of the camera. Hands still after each.`, CLAPS_LAST_MS, () => {
    });
    const result = calibrated(recorded.frames, recorded.onsets);
    if ("failed" in result) return this.#say(result.failed);
    keep(this.#key(), JSON.stringify(result));
    this.#say("");
    this.#drawLateness();
  }
  async #measured() {
    const [choice2, camera] = [this.#choices[Number(this.#outputs.value)], this.#lateness()];
    if (!choice2 || !camera || !this.#dialog) return;
    if (!await confirmInterruption(this.#dialog, flashInterruption(choice2, this.#show.state.live.mes))) return;
    this.#apply.hidden = true;
    const send = () => this.#show.send({ do: "delayTest", output: choice2.route });
    const recorded = await this.#record("Flashes…", FLASHES_LAST_MS, send);
    const delay = this.#show.state.sound.settings.delay;
    const result = measured(recorded.frames, recorded.onsets, { camera, delay, flashMs: this.#flashMs });
    if ("failed" in result) return this.#say(result.failed);
    this.#say(resultLine(result));
    this.#apply.textContent = `Set delay to ${result.delay} ms`;
    this.#apply.hidden = result.delay === Math.round(delay);
    this.#apply.onclick = () => {
      this.#show.send({ do: "setSoundOutputs", outputs: { ...this.#show.state.sound.settings, delay: result.delay } });
      this.#apply.hidden = true;
    };
  }
  /** What the camera saw and the microphone heard for `ms`, saying `doing`; `begin` once both record. */
  async #record(doing, ms, begin) {
    this.#busy = true;
    this.#drawButtons();
    this.#say(doing);
    this.#camera.record();
    this.#microphone.record();
    begin();
    await new Promise((done) => setTimeout(done, ms));
    const recorded = { frames: this.#camera.stop(), onsets: this.#microphone.stop() };
    this.#busy = false;
    this.#drawButtons();
    return recorded;
  }
  #say(text) {
    this.#result.textContent = text;
  }
  #close() {
    this.#camera.close();
    this.#microphone.close();
    this.#dialog = null;
  }
};
function fill(select, choices) {
  const chosen = select.value;
  select.replaceChildren(...choices.map(({ id, label: label3 }) => html2`<option value=${id} selected=${id === chosen}>${label3}</option>`));
}
function elsewhere() {
  const close = (event) => event.target.closest("dialog")?.close();
  return html2`<div>
    <h3 class="dialog__title">Sound delay</h3>
    <p class="delay-measure__lead">On the Laterna Mac only.</p>
    <p class="delay-measure__hint">There: Laterna menu → Open UI (⌘O). A browser gives camera and microphone only to a page of its own computer.</p>
    <div class="dialog__buttons"><button class="dialog__button" autofocus onclick=${close}>Close</button></div>
  </div>`;
}

// src/extensions/delay-measure/delay-measure.ts
var delayMeasure = {
  id: "delay-measure",
  activate({ show: show2, actions, subscriptions }) {
    subscriptions.push(actions.register("delay-measure.open", () => new DelayDialog(show2).open(document.body)));
  }
};

// src/extensions/grid/bank-scroller.ts
var REST_MS = 150;
var BankScroller = class {
  #element;
  #head;
  #show;
  /** the ME whose banks it was last put at, and how far apart they were ("": to be put at the shown bank) */
  #placed = "";
  /** the last scroll event (ms) */
  #scrolled = -Infinity;
  #rest;
  /** a finger is on it */
  #touched = false;
  /** the operator swiped it, and it has not come to rest */
  #swiped = false;
  /** `element` has a child per bank, `head` a button per bank. */
  constructor(element, head2, show2) {
    this.#element = element;
    this.#head = head2;
    this.#show = show2;
    for (const type of ["touchstart", "touchmove", "touchend", "touchcancel"]) element.addEventListener(type, (event) => this.#onTouch(event), { passive: true });
    element.addEventListener("wheel", (event) => this.#onWheel(event), { passive: true });
    element.addEventListener("scroll", () => this.#onScroll());
    element.addEventListener("scrollend", () => {
      this.#scrolled = -Infinity;
      this.#settled();
    });
    element.addEventListener("click", (event) => this.#onPress(event.target), { capture: true });
    addEventListener("resize", () => this.follow());
  }
  /** Goes to the shown bank; not while the operator swipes, or it still moves. With another ME's banks, or another width, it
   *  is there at once. */
  follow() {
    const element = this.#element;
    if (element.clientWidth === 0) {
      this.#placed = "";
      return;
    }
    const { name, bank } = this.#show.activeMe;
    const place4 = `${name} ${this.#stride()}`;
    if (place4 !== this.#placed) {
      this.#placed = place4;
      this.#swiped = false;
      element.scrollLeft = bank * this.#stride();
    }
    this.#light(this.#swiped ? this.#bankInView() : bank);
    const slides = performance.now() - this.#scrolled < REST_MS;
    if (!this.#touched && !this.#swiped && !slides && this.#bankInView() !== bank) element.scrollTo({ left: bank * this.#stride(), behavior: "smooth" });
  }
  /** From one bank to the next (px). */
  #stride() {
    const [first, second] = this.#element.children;
    return first && second ? Math.max(1, second.offsetLeft - first.offsetLeft) : 1;
  }
  /** The bank in the middle of the scroller. (One can be wider than the scroller: 16 columns on a small screen.) */
  #bankInView() {
    const at = Math.floor((this.#element.scrollLeft + this.#element.clientWidth / 2) / this.#stride());
    return Math.min(this.#element.children.length - 1, Math.max(0, at));
  }
  #light(bank) {
    this.#head.querySelectorAll(".bank-button").forEach((button3, k) => button3.classList.toggle("bank-button--shown", k === bank));
  }
  #onTouch(event) {
    this.#touched = event.touches.length > 0;
    if (event.type === "touchmove") this.#swiped = true;
    this.#restSoon();
  }
  #onWheel(event) {
    if (event.deltaX === 0 && !event.shiftKey) return;
    this.#swiped = true;
    this.#restSoon();
  }
  #onScroll() {
    this.#scrolled = performance.now();
    if (this.#swiped) this.#light(this.#bankInView());
    this.#restSoon();
  }
  #onPress(target) {
    const page = target.closest(".grid__page");
    if (!page || !target.closest("button")) return;
    this.#swiped = false;
    const bank = [...this.#element.children].indexOf(page);
    if (bank !== this.#show.activeMe.bank) showBank(this.#show, bank);
  }
  #restSoon() {
    clearTimeout(this.#rest);
    this.#rest = setTimeout(() => this.#settled(), REST_MS);
  }
  /** It has come to rest: after a swipe the bank there is shown; moved by anything else, it goes to the shown one. */
  #settled() {
    clearTimeout(this.#rest);
    if (this.#touched) return;
    const swiped = this.#swiped && this.#element.clientWidth > 0;
    this.#swiped = false;
    const bank = this.#bankInView();
    if (swiped && bank !== this.#show.activeMe.bank) showBank(this.#show, bank);
    else this.follow();
  }
};

// src/extensions/grid/model/bank-tally.ts
function bankTally(me, ids) {
  const has = (id) => id != null && ids.includes(id);
  const mixingIn = me.transitionPosition != null && has(me.preview?.scene);
  return {
    program: mixingIn || has(me.program?.scene) || me.dsks.some((dsk) => dsk.level > 0 && has(dsk.source)),
    preview: has(me.preview?.scene) || me.dsks.some((dsk) => dsk.tie && has(dsk.source))
  };
}

// src/extensions/grid/scene-button.ts
function sceneButton(show2, { scene, row: row6 }) {
  const name = nameOf(show2.state, scene.id);
  const picture2 = row6 === "pvw" ? scene.thumbnail : null;
  const press = () => {
    if (isDskRow(row6)) show2.send(armed(show2, dskIndex(row6), scene.id));
    else show2.sendToMe({ do: row6 === "pgm" ? "program" : "cue", scene: scene.id });
    selectPressed(show2, scene.id);
  };
  const look2 = isDskRow(row6) ? "key" : row6;
  return html2`<button class=${classes("scene-button", `scene-button--${look2}`, picture2 && "scene-button--picture")} style=${picture2 ? `background-image: url("${picture2}");` : null}
      title=${name} data-id=${scene.id} data-row=${row6} onclick=${press}>
    ${topLine(scene)}
    ${scene.kind === "timeline" ? timelineSign() : null}
    ${row6 !== "pgm" ? html2`<span class="scene-button__name">${name}</span>` : null}
    ${isDskRow(row6) ? halves(show2, scene, dskIndex(row6)) : null}
  </button>`;
}
function selButton(show2, scene) {
  const select = () => selectScene(show2, show2.state.show.selected === scene.id ? null : scene.id);
  return html2`<button class="sel-button" title=${nameOf(show2.state, scene.id)} data-id=${scene.id} onclick=${select}>
    SEL<span class="sel-button__cost"></span><i class="sel-button__share"></i>
  </button>`;
}
function timelineSign() {
  return html2`<span class="timeline-sign">
    <svg class="timeline-sign__tracks" viewBox="0 0 32 16" aria-hidden="true"><path d="M0 0h12v4H0zM14 0h18v4H14zM5 6h16v4H5zM0 12h9v4H0zM11 12h15v4H11z"/><path class="timeline-sign__playhead" d="M17-2h2v20h-2z"/></svg>
    TIMELINE
  </span>`;
}
function topLine(scene) {
  const { frameRateCap: cap, renderScale: scale2 } = scene.look;
  return html2`<span class="scene-button__top">
    ${scene.note ? html2`<i class="scene-button__note" title=${scene.note}></i>` : null}
    ${cap ? html2`<span class="scene-button__badge">${cap.fps}/s${cap.blend ? " ⇢" : ""}</span>` : null}
    ${scale2 ? html2`<span class="scene-button__badge">${scale2.div === 2 ? "½" : "¼"}</span>` : null}
  </span>`;
}
function halves(show2, scene, dsk) {
  const half = (cls, act) => {
    const press = (event) => {
      event.stopPropagation();
      act();
      selectPressed(show2, scene.id);
    };
    return html2`<span class=${classes("scene-button__half", cls)} onclick=${press}></span>`;
  };
  return html2`<div class="scene-button__halves">
    ${half("scene-button__half--arm", () => show2.send(armed(show2, dsk, scene.id)))}
    ${half("scene-button__half--go", () => show2.sendToDsk(dsk, { do: "auto", onAir: !show2.activeMe.dsks[dsk]?.onAir }))}
  </div>`;
}
function armed(show2, dsk, scene) {
  const now = show2.activeMe.dsks[dsk];
  return { me: show2.state.show.activeMe, dsk, do: "arm", scene, armed: !(now?.tie && now.source === scene) };
}
function selectPressed(show2, id) {
  if (show2.state.show.selected !== id) selectScene(show2, id);
}

// src/extensions/grid/grid-view.ts
var DSK_ROW = "calc(48px * var(--rows, 1))";
var SCENE_ROW = "calc(76px * var(--rows, 1))";
var GAP_ROW = "4px";
var GridView = class {
  #show;
  #labels = html2`<div class="grid__labels"></div>`;
  #head = html2`<div class="grid__columns grid__head"></div>`;
  #pages = html2`<div class="grid__pages"></div>`;
  element = html2`<div class="grid">${this.#labels}<div class="grid__banks">${this.#head}${this.#pages}</div></div>`;
  banks;
  constructor(show2) {
    this.#show = show2;
    this.banks = new BankScroller(this.#pages, this.#head, show2);
  }
  build() {
    const { state, activeMe } = this.#show;
    const banks = banksOf(state, activeMe);
    const count2 = columnCount(state, activeMe);
    document.documentElement.style.setProperty("--columns", String(count2));
    const columns = { gridTemplateColumns: `repeat(${count2}, minmax(0, 1fr))` };
    const heights = ["42px", ...lines(activeMe).map((line) => line === null ? GAP_ROW : isDskRow(line) ? DSK_ROW : SCENE_ROW)].join(" ");
    this.#labels.style.gridTemplateRows = `34px 5px ${heights}`;
    morphChildren(this.#labels, labels(activeMe));
    Object.assign(this.#head.style, columns);
    morphChildren(this.#head, [...this.#bankButtons(activeMe, banks, count2), html2`<div class="grid__rule grid__rule--all"></div>`]);
    morphChildren(this.#pages, banks.map((bank) => html2`<div class="grid__columns grid__page" style=${{ ...columns, gridTemplateRows: heights }}>${this.#cells(activeMe, bank)}</div>`));
  }
  /** As many bank buttons as there are columns. */
  #bankButtons(me, banks, count2) {
    return Array.from({ length: count2 }, (_, k) => {
      if (k >= BANKS) return html2`<div></div>`;
      const name = bankName(this.#show.state, me, k, banks[k]);
      const dots = html2`<span class="bank-button__tally"><span class="bank-button__dot bank-button__dot--program" hidden></span><span class="bank-button__dot bank-button__dot--preview" hidden></span></span>`;
      return html2`<button class=${classes("bank-button", !name && "bank-button--empty")} title=${name} onclick=${() => showBank(this.#show, k)}>
        ${k + 1}${name ? html2`<small class="bank-button__name">${name}</small>` : null}${dots}
      </button>`;
    });
  }
  /** The banks' dots as the ME is now: after every change, without building the buttons again. */
  showBankTally() {
    const me = this.#show.activeMe;
    const { scenes } = this.#show.state.show;
    const banks = banksOf(this.#show.state, me);
    this.#head.querySelectorAll(".bank-button").forEach((button3, k) => {
      const tally = bankTally(me, (banks[k] ?? []).map((i) => i === null ? null : scenes[i]?.id ?? null));
      const [program, preview] = button3.querySelectorAll(".bank-button__dot");
      if (program) program.hidden = !tally.program;
      if (preview) preview.hidden = !tally.preview;
    });
  }
  /** A bank's cells: SEL, DSK 1..n, a gap, PGM, PVW. */
  #cells(me, bank) {
    const { arrangement, scenes } = this.#show.state.show;
    const cells = bank.map((i) => i === null ? html2`<div></div>` : selButton(this.#show, scenes[i]));
    for (const row6 of lines(me)) {
      for (const i of bank) {
        if (row6 === null) cells.push(html2`<div></div>`);
        else if (i === null || !isVisible(arrangement, me, row6, scenes[i])) cells.push(html2`<div class="grid__cell"><div class="grid__empty"></div></div>`);
        else cells.push(html2`<div class="grid__cell">${sceneButton(this.#show, { scene: scenes[i], row: row6 })}</div>`);
      }
    }
    return cells;
  }
};
function lines(me) {
  return rowsOf(me).flatMap((row6) => row6 === "pgm" && me.dsks.length ? [null, row6] : [row6]);
}
function labels(me) {
  const rows = lines(me).map((row6) => row6 === null ? html2`<div></div>` : html2`<div class="grid__label" data-stretches>${rowLabel(row6)}</div>`);
  return [html2`<div class="grid__label">BANK</div>`, html2`<div class="grid__rule"></div>`, html2`<div class="grid__label grid__label--sel">SEL</div>`, ...rows];
}

// src/core/costs/costs.ts
function costOn(me, cost, cap) {
  if (!cost?.live) return null;
  const periodMs = me.timing?.periodMs ?? 1e3 / 50;
  const slower = cap || cost.fps < 0.9 * (1e3 / periodMs);
  return {
    share: frameMs(cost) / periodMs,
    short: `${frameMs(cost).toFixed(1)}${slower ? ` · ${cost.fps.toFixed(0)}/s` : ""}`,
    inWords: `${costInWords(cost)}, waited for the GPU turn ${cost.turnMs.toFixed(1)} ms`
  };
}
function costInWords(cost) {
  if (!cost?.live) return "";
  const gpu = cost.gpuMs == null ? "not measured" : `${cost.gpuMs.toFixed(2)} ms`;
  const cpu = `max ${cost.maxMs.toFixed(1)}; ${cost.cpuMs.toFixed(2)} computing, the rest waiting`;
  return `${cost.ms.toFixed(2)} ms per frame (${cpu}), GPU ${gpu}, ${cost.fps.toFixed(1)} frames a second`;
}
function frameMs(cost) {
  return Math.max(cost.ms, cost.gpuMs ?? 0);
}

// src/extensions/grid/tally.ts
function showTally(grid2, show2) {
  const me = show2.activeMe;
  for (const button3 of grid2.querySelectorAll(".sel-button")) showSel(button3, show2, me);
  for (const button3 of grid2.querySelectorAll(".scene-button")) {
    const { id, row: row6 } = button3.dataset;
    if (row6 === "pgm") button3.classList.toggle("scene-button--on", id === me.program?.scene);
    else if (row6 === "pvw") {
      button3.classList.toggle("scene-button--on", id === me.preview?.scene);
      button3.classList.toggle("scene-button--mixing", me.transitionPosition != null);
    } else showDsk(button3, me, dskIndex(row6));
  }
}
function showSel(button3, { state }, me) {
  const id = button3.dataset.id;
  button3.classList.toggle("sel-button--on", id === state.show.selected);
  const cost = costOn(me, state.live.scenes[id]?.cost, sceneById(state, id)?.look.frameRateCap);
  showCost(button3, cost ?? { share: 0, short: "", inWords: "" });
}
function showCost(button3, { share, short, inWords: inWords2 }) {
  const text = button3.querySelector(".sel-button__cost");
  const bar = button3.querySelector(".sel-button__share");
  text.textContent = short;
  text.title = inWords2;
  bar.style.setProperty("--share", String(Math.min(1, share)));
  bar.classList.toggle("sel-button__share--warm", share > 0.4 && share <= 0.75);
  bar.classList.toggle("sel-button__share--hot", share > 0.75);
}
function showDsk(button3, me, index) {
  const dsk = me.dsks[index];
  const current = dsk?.source === button3.dataset.id && (dsk.tie || dsk.onAir || dsk.level > 0);
  const onAir = current && dsk.level > 0;
  button3.classList.toggle("scene-button--on", current);
  button3.classList.toggle("scene-button--air", onAir);
  button3.classList.toggle("scene-button--armed", current && dsk.tie);
  if (current) writeHalves(button3, { armed: dsk.tie, onAir });
}
function writeHalves(button3, { armed: armed2, onAir }) {
  const [secondary, primary] = button3.querySelectorAll(".scene-button__half");
  write(secondary, armed2 ? "✕ disarm" : "off with take", armed2 ? "✕" : "take");
  write(primary, onAir ? "OFF" : "TO PGM", onAir ? "OFF" : "PGM");
}
function write(half, text, short) {
  half.textContent = text;
  half.dataset.short = short;
}

// src/extensions/grid/grid.ts
var grid = {
  id: "grid",
  activate({ show: show2, window: window3, actions, subscriptions }) {
    const view = new GridView(show2);
    let builtFrom = "";
    const draw = () => {
      const from2 = whatItIsBuiltFrom(show2);
      if (from2 !== builtFrom) {
        builtFrom = from2;
        view.build();
        window3.fitRows();
      }
      showTally(view.element, show2);
      view.showBankTally();
      view.banks.follow();
    };
    subscriptions.push(
      window3.addTo("grid", view.element, 0),
      show2.onDidChange(["show", "live"], draw),
      window3.onDidChangeScreen(draw),
      actions.register("grid.nextBank", (by) => showBank(show2, show2.activeMe.bank + by)),
      ...keys({ window: window3, actions })
    );
    draw();
  }
};
function keys({ window: window3, actions }) {
  const when = () => window3.screen === LIVE || window3.screen === "scenes";
  return [
    actions.registerKey({ key: "pagedown", action: "grid.nextBank", args: [1], when }),
    actions.registerKey({ key: "pageup", action: "grid.nextBank", args: [-1], when })
  ];
}
function whatItIsBuiltFrom({ state, activeMe }) {
  const scenes = state.show.scenes.map((scene) => [scene.id, scene.name, scene.thumbnail, scene.note, scene.look, scene.group]);
  return sortedJson([state.show.activeMe, activeMe.dsks.length, state.show.arrangement, state.show.groups, scenes]);
}

// src/extensions/health/sparkline.ts
function sparkline({ title, hint, marks, value, note }) {
  return html2`<div class="sparkline" title=${hint}>
    <span class="sparkline__title">${title}</span>
    <svg class="sparkline__marks" viewBox="0 0 240 30">${marks}</svg>
    <span class="sparkline__value">${value}<small class="sparkline__note">${note}</small></span>
  </div>`;
}
function withTip(mark4, tip) {
  mark4.append(svg2`<title>${tip}</title>`);
  return mark4;
}
function secondsAgo(seconds2) {
  return seconds2 ? `${seconds2} s ago` : "now";
}

// src/extensions/health/dropped-frames.ts
var FEW = "#e8c547";
var MANY = "#ff6a60";
var HINT = "a dropped frame: the display had no new picture, the one before it stayed for one more. Smooth: none in the last 10 seconds";
function droppedFrames(me) {
  const { recent, dropped, paceMs } = me.health;
  const full = Math.max(1, 200 / (paceMs || 20));
  const bars2 = recent.flatMap((drops, i) => {
    if (!drops) return [];
    const height = Math.max(6, Math.min(1, drops / full) * 28);
    const bar = svg2`<rect x=${i * 4} width="3" y=${30 - height} height=${height} rx="1" fill=${drops < full / 2 ? FEW : MANY} />`;
    return [withTip(bar, `${secondsAgo(59 - i)}: ${drops} dropped`)];
  });
  return sparkline({
    title: "Dropped frames · last minute",
    hint: HINT,
    marks: [svg2`<line x1="0" x2="240" y1="29" y2="29" stroke="#3a3a3a" />`, ...bars2],
    value: verdict(me),
    note: dropped ? `${dropped} dropped` : "none dropped"
  });
}
function verdict({ error, health: health2, displayFit }) {
  if (error) return "✕ stopped";
  if (health2.smooth) return "✓ smooth";
  const droppedLately = health2.recent.slice(-10).some((drops) => drops > 0);
  return displayFit?.fit === "uneven" && !droppedLately ? "✕ uneven" : "✕ stutters";
}

// src/extensions/health/model/load-history.ts
var SECONDS = 60;
var GAP2 = 4;
var LoadHistory = class {
  #byMe = /* @__PURE__ */ new Map();
  /** Records the load of `me` in `second`, once. */
  record(me, second) {
    const past = this.lastMinute(me.name, second);
    const { headroom, load } = me.health;
    if (headroom != null && past.at(-1)?.second !== second) {
      const { air, preview } = me.gpuParts;
      past.push({ second, used: 1 - headroom, gpu: [air, preview, Math.max(0, (load?.gpu ?? 0) - air - preview)] });
    }
    this.#byMe.set(me.name, past);
  }
  /** The seconds of the last minute that were recorded, the oldest first. */
  lastMinute(me, now) {
    return (this.#byMe.get(me) ?? []).filter(({ second }) => now - second < SECONDS);
  }
};
function recentMean(past) {
  const last = past.slice(-5);
  if (!last.length) return null;
  const mean = (of2) => last.reduce((sum, second) => sum + of2(second), 0) / last.length;
  return { used: mean((second) => second.used), gpu: [mean(({ gpu }) => gpu[0]), mean(({ gpu }) => gpu[1]), mean(({ gpu }) => gpu[2])] };
}
function beyondGpu(past) {
  const stretches = [];
  for (const each of past) {
    const gpu = each.gpu.reduce((sum, part) => sum + part, 0);
    if (each.used <= gpu + 0.02) continue;
    const before = stretches.at(-1)?.at(-1);
    if (before && each.second - before.second < GAP2) stretches.at(-1).push(each);
    else stretches.push([each]);
  }
  return stretches;
}

// src/extensions/health/load-chart.ts
var GPU_PARTS = [
  { color: "#d63a2e", name: "on air", short: "PGM" },
  { color: "#3fa34d", name: "preview", short: "PVW" },
  { color: "#8a8a8a", name: "mixer and the rest", short: "rest" }
];
var TOP = 2;
var BOTTOM = 28;
var HINT2 = "how much of a frame's time is used; at the dashed line (100 %) frames drop. Red: the patches on air, green: preview, grey: the mixer and the rest (all GPU); a white line: the CPU, where it is the limit. With little to do the Mac slows its GPU down, so a light patch can show 30 % too";
function loadChart(me, past, now) {
  const line = cpuLine(past, now);
  const { value, note } = inWords(me, past);
  return sparkline({
    title: "Load · last minute",
    hint: HINT2 + partsInWords(me.health.load),
    marks: [svg2`<line x1="0" x2="240" y1=${TOP} y2=${TOP} stroke="#5a5a5a" stroke-dasharray="2 3" />`, ...past.flatMap((second) => gpuBars(second, now)), ...line ? [line] : []],
    value,
    note
  });
}
function xOf(second, now) {
  return 238 - (now - second) * 4;
}
function gpuBars({ second, gpu }, now) {
  let top = BOTTOM;
  return gpu.flatMap((part, k) => {
    const height = Math.min(part * (BOTTOM - TOP), top - TOP);
    if (height <= 0) return [];
    top -= height;
    const bar = svg2`<rect x=${xOf(second, now) - 2} width="4" y=${top.toFixed(1)} height=${height.toFixed(1)} fill=${GPU_PARTS[k].color} />`;
    return [withTip(bar, `${secondsAgo(now - second)}: ${GPU_PARTS[k].name} ${percent(part)}`)];
  });
}
function cpuLine(past, now) {
  const point = ({ second, used }) => `${xOf(second, now)} ${(BOTTOM - Math.min(1, used) * (BOTTOM - TOP)).toFixed(1)}`;
  const path = beyondGpu(past).map((stretch) => `M${stretch.map(point).join("L")}`).join("");
  return path ? svg2`<path d=${path} fill="none" stroke="#e6e6e6" stroke-width="1.5" stroke-linejoin="round" stroke-linecap="round" />` : null;
}
function inWords({ health: { headroom, limit }, program }, past) {
  const mean = recentMean(past);
  if (headroom == null || !mean) return { value: "–", note: program ? "measuring" : "nothing on air" };
  const value = `${mean.used >= 0.9 ? "⚠ " : ""}${percent(mean.used)}`;
  if (limit !== "GPU") return { value, note: limit ? `limit: ${limit}` : "" };
  return { value, note: GPU_PARTS.map(({ color, short }, k) => html2`<span><span style=${{ color }}>■</span>${short} ${Math.round(mean.gpu[k] * 100)} </span>`) };
}
function partsInWords(load) {
  if (!load) return "";
  const gpu = load.gpu == null ? "not measured" : `${percent(load.gpu)} (all patches and MEs)`;
  const waiting = percent(Math.max(0, load.patch - load.patchWork));
  return `

GPU ${gpu}
patch ${percent(load.patch)} (computing ${percent(load.patchWork)}, waiting ${waiting})
mixer CPU ${percent(load.mixer)}`;
}

// src/extensions/health/health.ts
var health = {
  id: "health",
  activate({ show: show2, window: window3, subscriptions }) {
    const element = html2`<div class="health"></div>`;
    const loads = new LoadHistory();
    const thisSecond = () => Math.floor(Date.now() / 1e3);
    const draw = () => {
      const now = thisSecond();
      element.replaceChildren(...show2.state.live.mes.map((me) => meHealth(show2.state, me, { loads, now })));
    };
    const record = () => {
      for (const me of show2.state.live.mes) loads.record(me, thisSecond());
      if (element.isConnected) draw();
    };
    subscriptions.push(window3.addTo("menu", element, 60), show2.onDidChange(["live"], record), window3.onDidOpenMenu(draw));
    record();
  }
};
function meHealth(state, me, { loads, now }) {
  const why = reasons(state, me);
  return fragment`
    <h4>${me.name} · ${me.size[0]}×${me.size[1]} · ${me.measuredFps.toFixed(0)} fps</h4>
    <div class="health__me">
      ${droppedFrames(me)}
      ${loadChart(me, loads.lastMinute(me.name, now), now)}
      <span class="health__why" title=${why.join("\n")}>${why.join(" · ") || " "}</span>
    </div>
  `;
}
function reasons(state, { displayFit, health: { paceMs, cause }, program }) {
  const cap = sceneById(state, program?.scene)?.look.frameRateCap;
  return [
    ...displayFit?.fit === "uneven" ? [`uneven motion: the display refreshes at ${Math.round(displayFit.hz)} Hz, this ME sends ${Math.round(1e3 / paceMs)} frames a second`] : [],
    ...program && cap ? [`${nameOf(state, program.scene)} is set to ${cap.fps} renders a second`] : [],
    ...cause ? [`last drop: ${cause}`] : []
  ];
}

// src/core/speed-editor/speed-editor.ts
var QUARTER_TURN_UNITS = 4096;
function wheelDegrees({ jog, shuttle }) {
  return jog + shuttle / QUARTER_TURN_UNITS * 90;
}

// src/extensions/help/model/apc-map.ts
var APC_MAP = [
  { id: "bank", title: "Banks", text: "Row 1. Picks the bank the columns play. Red: a scene of it is on air. Green: one comes next. White: else. The bank shown bright, the others dim; an empty one dark." },
  { id: "sel", title: "SEL", text: "Row 2. The scene the faders and presets work on: blue. Again: none. A press in rows 3 to 6 selects too." },
  { id: "dsk1", title: "DSK 1", text: "Row 3. Arms the scene as key 1. Green: comes with the next take. Red: on air. Blinking red: goes with the next take. CUT or AUTO takes it." },
  { id: "dsk2", title: "DSK 2", text: "Row 4. The same for key 2." },
  { id: "pgm", title: "PGM", text: "Row 5. Straight on air. Red: on program." },
  { id: "pvw", title: "PVW", text: "Row 6. Cues on preview. Green: on preview." },
  { id: "presets", title: "Presets", text: "Rows 7 and 8: the SEL scene's presets 1 to 14. Press: recall. Hold 0.6 s, or Shift + press: store (white while held). Blue: holds one." },
  { id: "random", title: "Randomize", text: "Row 7, last pad. New random values for the SEL scene." },
  { id: "reset", title: "Reset", text: "Row 8, last pad. The SEL scene's defaults." },
  { id: "me", title: "ME 1, ME 2", text: "Which ME the APC plays. Lit: this one." },
  { id: "dsk-auto", title: "DSK AUTO", text: "Beside the DSK rows. Mixes the key on or off. Lit: on air. Blinking: goes with the next take." },
  { id: "tap", title: "TAP", text: "Tap tempo. Lit on the beat." },
  { id: "cut", title: "CUT", text: "PVW to program at once. Lit: something on PVW." },
  { id: "auto", title: "AUTO", text: "Mixes PVW to program. Blinks while it mixes." },
  { id: "shift", title: "Shift", text: "Held: columns 9 to 16 of the bank and sliders 9 to 16 of the SEL scene; fader 9 is brightness; a preset pad stores." },
  { id: "modes", title: "Fader modes", text: "Over each fader. Press: its value is fixed, follows the beat, follows the sound, in turn. Dark: fixed. Lit: beat. Blinking: sound." },
  { id: "faders", title: "Faders 1–8", text: "The SEL scene's first eight sliders (Shift: 9 to 16), numbers and colours. A fader takes over once it reaches the value (pickup); the page shows where it stands." },
  { id: "t-bar", title: "Fader 9", text: "T-bar: mixes PVW to program. Shift: the ME's brightness." },
  { id: "free", title: "Unused", text: "Does nothing. No FTB on the APC: a stray press must not black out the show." }
];
var ROWS = ["bank", "sel", "dsk1", "dsk2", "pgm", "pvw", "presets", "presets"];
var ROW_LABELS = ["BANK", "SEL", "DSK 1", "DSK 2", "PGM", "PVW", "PRESET", "PRESET"];
function padPart(row6, col) {
  if (row6 === 6 && col === 7) return "random";
  if (row6 === 7 && col === 7) return "reset";
  return ROWS[row6];
}
var SIDE_BUTTONS = [
  { part: "me", label: "ME 1", printed: "CLIP STOP", lit: true },
  { part: "me", label: "ME 2", printed: "SOLO", lit: false },
  { part: "dsk-auto", label: "DSK 1 AUTO", printed: "MUTE", lit: true },
  { part: "dsk-auto", label: "DSK 2 AUTO", printed: "REC ARM", lit: false },
  { part: "free", label: "", printed: "SELECT", lit: false },
  { part: "tap", label: "TAP", printed: "DRUM", lit: true },
  { part: "cut", label: "CUT", printed: "NOTE", lit: true },
  { part: "auto", label: "AUTO", printed: "STOP ALL", lit: true }
];
var MODE_BUTTONS = ["VOLUME", "PAN", "SEND", "DEVICE", "▲", "▼", "◀", "▶"].map((printed, k) => ({ part: "modes", label: "", printed, lit: k === 0 }));
var EXAMPLE = [
  "Rwwww...",
  "--B-----",
  "-----R--",
  "------G-",
  "-R------",
  "---G----",
  "BBB....P",
  "B......O"
];
var COLOURS = { r: "red", g: "green", b: "blue", w: "white", "-": "grey", p: "purple", o: "orange" };
function exampleLight(row6, col) {
  const code = EXAMPLE[row6][col];
  const colour = COLOURS[code.toLowerCase()];
  if (!colour) return null;
  return { colour, dim: code !== "-" && code === code.toLowerCase() };
}

// src/extensions/help/apc-drawing.ts
var LEFT = 62;
var TOP2 = 14;
var PAD = { w: 40, h: 28, step: 48, rowStep: 36 };
var GRID_W = 8 * PAD.step - 8;
var GRID_H = 8 * PAD.rowStep - 8;
var SIDE_X = LEFT + GRID_W + 22;
var MODES_Y = TOP2 + GRID_H + 24;
var FADER = { top: MODES_Y + 22, h: 120 };
var FADER_AT = [0.7, 0.35, 0.9, 0.5, 0.15, 0.6, 0.8, 0.25, 0];
var WIDTH = SIDE_X + 92;
var HEIGHT = FADER.top + FADER.h + 30;
var padX = (col) => LEFT + col * PAD.step;
var padY = (row6) => TOP2 + row6 * PAD.rowStep;
var columnX = (col) => padX(col) + PAD.w / 2;
function apcDrawing() {
  return svg2`<svg class="device" viewBox=${`0 0 ${WIDTH} ${HEIGHT}`} role="img" aria-label="APC mini mk2">
    <rect class="device__body" x="2" y="2" width=${WIDTH - 4} height=${HEIGHT - 4} rx="10"/>
    ${pads()}
    ${SIDE_BUTTONS.map((button3, k) => sideButton(button3, k))}
    ${MODE_BUTTONS.map((button3, k) => round(button3, columnX(k), MODES_Y, "red"))}
    ${round({ part: "shift", label: "", printed: "", lit: false }, SIDE_X, MODES_Y, "green")}
    ${label2("shift", [SIDE_X + 16, MODES_Y + 4], "SHIFT")}
    ${FADER_AT.map((at, k) => fader(k, at))}
  </svg>`;
}
function pads() {
  const out = [];
  for (let row6 = 0; row6 < 8; row6++) {
    out.push(label2(padPart(row6, 0), [LEFT - 8, padY(row6) + PAD.h / 2 + 4], ROW_LABELS[row6], "end"));
    for (let col = 0; col < 8; col++) out.push(pad(row6, col));
  }
  return out;
}
function pad(row6, col) {
  const light = exampleLight(row6, col);
  const look2 = light ? `device__pad--${light.colour}${light.dim ? " device__pad--dim" : ""}` : "device__pad--off";
  return svg2`<rect class=${`device__part device__pad ${look2}`} data-part=${padPart(row6, col)} x=${padX(col)} y=${padY(row6)} width=${PAD.w} height=${PAD.h} rx="3"/>`;
}
function sideButton(button3, k) {
  const y = padY(k) + PAD.h / 2;
  return svg2`<g>
    ${round(button3, SIDE_X, y, "green")}
    ${label2(button3.part, [SIDE_X + 16, y + (button3.label ? 0 : 3)], button3.label || "—")}
    <text class="device__printed" x=${SIDE_X + 16} y=${y + 10}>${button3.printed}</text>
  </g>`;
}
function round({ part, lit, printed }, x, y, colour) {
  return svg2`<circle class=${`device__part device__round${lit ? ` device__round--${colour}` : ""}`} data-part=${part} cx=${x} cy=${y} r="9"><title>${printed}</title></circle>`;
}
function fader(k, at) {
  const x = k < 8 ? columnX(k) : SIDE_X;
  const part = k < 8 ? "faders" : "t-bar";
  const capY = FADER.top + (1 - at) * (FADER.h - 14);
  return svg2`<g class="device__part device__fader" data-part=${part}>
    <rect class="device__slot" x=${x - 3} y=${FADER.top} width="6" height=${FADER.h} rx="3"/>
    <rect class="device__cap" x=${x - 14} y=${capY} width="28" height="14" rx="2"/>
    <text class="device__label device__label--middle" x=${x} y=${FADER.top + FADER.h + 18}>${k < 8 ? k + 1 : "T-BAR"}</text>
  </g>`;
}
function label2(part, [x, y], text, anchor = "start") {
  return svg2`<text class=${`device__part device__label device__label--${anchor}`} data-part=${part} x=${x} y=${y}>${text}</text>`;
}

// src/extensions/help/device-page.ts
function devicePage({ drawing, entries, head: head2 }) {
  const list3 = html2`<dl class="help-list">${entries.map(({ id, title, text }) => html2`<div class="help-list__entry" data-part=${id}>
      <dt class="help-list__title">${title}</dt>
      <dd class="help-list__text">${text}</dd>
    </div>`)}</dl>`;
  const page = html2`<div class="help-page">
    <div class="help-page__drawing">${drawing}</div>
    <div class="help-page__text">${head2 ?? null}${list3}</div>
  </div>`;
  page.addEventListener("pointerover", (event) => {
    if (event.pointerType === "mouse") mark2(page, partAt(event.target));
  });
  page.addEventListener("pointerleave", () => mark2(page, null));
  page.addEventListener("click", (event) => {
    const part = partAt(event.target);
    mark2(page, part);
    if (part && drawing.contains(event.target)) list3.querySelector(`[data-part="${part}"]`)?.scrollIntoView({ block: "nearest", behavior: "smooth" });
  });
  return page;
}
function partAt(target) {
  const part = target instanceof Element ? target.closest("[data-part]")?.getAttribute("data-part") : null;
  return part && part !== "none" ? part : null;
}
function mark2(page, part) {
  for (const element of page.querySelectorAll("[data-part]")) {
    const block = element.classList.contains("help-list__entry") ? "help-list__entry" : "device__part";
    element.classList.toggle(`${block}--marked`, element.getAttribute("data-part") === part);
  }
}

// src/extensions/help/model/speed-editor-map.ts
var BOTH = (text) => ({ source: text, timeline: text });
var CAMS = ["CAM1", "CAM2", "CAM3", "CAM4", "CAM5", "CAM6", "CAM7", "CAM8", "CAM9"];
var SPEED_EDITOR_MAP = [
  { id: "mode", title: "SOURCE / TIMELINE", keys: ["SOURCE", "TIMELINE"], ...BOTH("SOURCE: the source tape over the tracks, its scene on PVW. TIMELINE: the clip's values again, the timeline on PVW.") },
  { id: "jog-mode", title: "SHTL / JOG / SCRL", keys: ["SHTL", "JOG", "SCRL"], ...BOTH("What the wheel does. SHTL: runs, faster the further it is turned (¼× to 64×). JOG: frame by frame, faster when turned fast. SCRL: half seconds. Lit: the one on.") },
  { id: "wheel", title: "Wheel", keys: ["WHEEL"], source: "Moves the source playhead along the tape: every scene 8 s. With SNAP it holds at each scene's start.", timeline: "Moves the playhead. With SNAP under a song: beat by beat (SCRL: bars), the edits on the way; without a song it holds at each edit when turned slowly." },
  { id: "cams", title: "CAM 1–9", keys: CAMS, source: "The tape at the bank's scene 1 to 9. Again: its next preset. Lit: the source.", timeline: "Picks the source, as in SOURCE." },
  { id: "play", title: "STOP/PLAY", keys: ["STOP/PLAY"], source: "Runs the source playhead, or stops it. While shuttling: stops the shuttle.", timeline: "Plays the timeline from the playhead, or stops. While shuttling: stops the shuttle; it goes again from the middle." },
  { id: "marks", title: "IN / OUT · CLR", keys: ["IN", "OUT"], source: "In or Out on the tape at the source playhead: the clip. Twice: that mark cleared.", timeline: "In and Out at the playhead: the next source fills them. Twice: that mark cleared." },
  { id: "esc", title: "ESC · UNDO", keys: ["ESC"], ...BOTH("Clears the marks. Twice: undo; every further double press one step more.") },
  { id: "insert", title: "SMART INSRT", keys: ["SMART INSRT"], source: "Puts the clip in at the Smart Indicator; later clips move on.", timeline: null },
  { id: "append", title: "APPND", keys: ["APPND"], source: "Puts the clip after the last clip of the track.", timeline: null },
  { id: "ripple-overwrite", title: "RIPL O/WR", keys: ["RIPL O/WR"], source: "Replaces the clip at the playhead; later clips move.", timeline: null },
  { id: "source-overwrite", title: "SRC O/WR", keys: ["SRC O/WR"], source: "Puts the clip over what is at the playhead (or at In).", timeline: null },
  { id: "place-on-top", title: "PLACE ON TOP", keys: ["PLACE ON TOP"], source: "Puts the clip on the ME's first key track, at the playhead.", timeline: null },
  { id: "trim", title: "TRIM IN / TRIM OUT", keys: ["TRIM IN", "TRIM OUT"], source: "Held, the wheel moves the source's In or Out.", timeline: "Held, the wheel moves the start of the clip after the Smart Indicator, or the end of the one before; later clips follow. In green." },
  { id: "roll", title: "ROLL · SLIDE", keys: ["ROLL"], source: null, timeline: "Held, the wheel moves the edit at the Smart Indicator: one clip ends, the next starts there. Twice and held: the clip slides between its neighbours." },
  { id: "slip", title: "SLIP SRC / SLIP DEST", keys: ["SLIP SRC", "SLIP DEST"], source: null, timeline: "Held, the wheel moves the keyframes inside the clip before the Smart Indicator (SRC) or after it (DEST). In orange." },
  { id: "split", title: "SPLIT · MOVE", keys: ["SPLIT"], source: null, timeline: "Cuts all clips at the playhead; on a cut of one clip joins it again. Twice and held: the wheel moves the selected clip from edit to edit." },
  { id: "ripple-delete", title: "RIPL DEL", keys: ["RIPL DEL"], source: null, timeline: "Deletes the selected clip, else the one at the playhead; the gap closes." },
  { id: "snap", title: "SNAP", keys: ["SNAP"], source: null, timeline: "Snaps to the song's beats: the wheel, trims and moves go by beats, dissolves by quarter beats. Lit: on." },
  { id: "full-view", title: "FULL VIEW · RVW", keys: ["FULL VIEW"], source: "The multiview: the source whole, or its tiles.", timeline: "The multiview: the timeline's preview whole, or its tiles. Twice: plays the last edit from 2 s before to 2 s after, then back." },
  { id: "close-up", title: "CLOSE UP", keys: ["CLOSE UP"], source: null, timeline: "Fits the selected clip. Twice: the whole timeline." },
  { id: "transitions", title: "CUT / DIS / SMTH CUT / TRANS", keys: ["CUT", "DIS", "SMTH CUT", "TRANS"], source: null, timeline: "The selected dissolve, else the edit at the Smart Indicator: a cut, a dissolve (DIS, TRANS) or a 2-frame one. Lit: CUT or DIS, what it is." },
  { id: "key-camera", title: "LIVE O/WR", keys: ["LIVE O/WR"], source: null, timeline: "Key camera: a key of the selected clip's 3D camera at the playhead (on the beat with SNAP); the camera follows a smooth path through its keys." },
  { id: "transition-length", title: "TRANS DUR · SET", keys: ["TRANS DUR"], source: null, timeline: "Held, the wheel makes that dissolve longer or shorter: quarter beats with SNAP, else frames. Twice: its length is the usual one." }
];
function keyFunction(key, mode) {
  const entry = SPEED_EDITOR_MAP.find(({ keys: keys4 }) => keys4.includes(key));
  const text = entry?.[mode];
  return entry && text ? { id: entry.id, text } : null;
}
function entriesFor(mode) {
  return SPEED_EDITOR_MAP.flatMap(({ id, title, [mode]: text }) => text ? [{ id, title, text }] : []);
}
function row(block, y, keys4, more = {}) {
  const w = more.w ?? 1;
  return keys4.map((key, k) => ({ key, block, x: k * w, y, ...more }));
}
var SECONDS2 = { ESC: "UNDO", "FULL VIEW": "RVW", IN: "CLR", OUT: "CLR", ROLL: "SLIDE", SPLIT: "MOVE", "TRANS DUR": "SET" };
var LEDS = /* @__PURE__ */ new Set(["CLOSE UP", "CUT", "DIS", "SMTH CUT", "TRANS", "SNAP", ...CAMS, "LIVE O/WR", "VIDEO ONLY", "AUDIO ONLY", "SHTL", "JOG", "SCRL"]);
var SPEED_EDITOR_KEYS = [
  ...row("edit", 0, ["SMART INSRT", "APPND", "RIPL O/WR"]),
  ...row("edit", 1, ["CLOSE UP", "PLACE ON TOP", "SRC O/WR"]),
  ...row("edit", 2, ["IN", "OUT"], { w: 1.5 }),
  ...row("edit", 3, ["TRIM IN", "TRIM OUT", "ROLL"]),
  ...row("edit", 4, ["SLIP SRC", "SLIP DEST", "TRANS DUR"]),
  ...row("edit", 5, ["CUT", "DIS", "SMTH CUT"], { h: 1.25 }),
  ...row("middle", 0, ["ESC", "SYNC BIN", "AUDIO LEVEL", "FULL VIEW"]),
  ...row("middle", 1, ["TRANS", "SPLIT", "SNAP", "RIPL DEL"]),
  ...row("middle", 2, ["CAM7", "CAM8", "CAM9", "LIVE O/WR"]),
  ...row("middle", 3, ["CAM4", "CAM5", "CAM6", "VIDEO ONLY"]),
  ...row("middle", 4, ["CAM1", "CAM2", "CAM3", "AUDIO ONLY"]),
  ...row("middle", 5, ["STOP/PLAY"], { w: 4, h: 1.25 }),
  ...row("right", 0, ["SOURCE", "TIMELINE"], { w: 1.5 }),
  ...row("right", 1, ["SHTL", "JOG", "SCRL"]),
  { key: "WHEEL", block: "right", x: 0, y: 2, w: 3, h: 3.25 }
].map((key) => ({ ...key, ...LEDS.has(key.key) && { led: true }, ...SECONDS2[key.key] && { second: SECONDS2[key.key] } }));
var EXAMPLE_LIT = {
  source: ["JOG", "CAM3"],
  timeline: ["JOG", "DIS", "SNAP"]
};
function labelLines(label3) {
  const words = label3.split(" ");
  if (words.length < 2) return [label3];
  const cut = words.length === 2 ? 1 : words.length - 1;
  return [words.slice(0, cut).join(" "), words.slice(cut).join(" ")];
}

// src/extensions/help/speed-editor-drawing.ts
var UNIT = 64;
var GAP3 = 6;
var MARGIN2 = 20;
var BLOCK_GAP = 30;
var BLOCK_X = { edit: MARGIN2, middle: MARGIN2 + 3 * UNIT + BLOCK_GAP, right: MARGIN2 + 7 * UNIT + 2 * BLOCK_GAP };
var WIDTH2 = BLOCK_X.right + 3 * UNIT + MARGIN2 - GAP3;
var HEIGHT2 = MARGIN2 + 6.25 * UNIT + MARGIN2 - GAP3;
function speedEditorDrawing(mode) {
  return svg2`<svg class="device" viewBox=${`0 0 ${WIDTH2} ${HEIGHT2}`} role="img" aria-label="Speed Editor">
    <rect class="device__body" x="2" y="2" width=${WIDTH2 - 4} height=${HEIGHT2 - 4} rx="14"/>
    ${SPEED_EDITOR_KEYS.map((key) => key.key === "WHEEL" ? wheel(key, mode) : keyCap(key, mode))}
  </svg>`;
}
function place2({ block, x, y, w = 1, h = 1 }) {
  return { x: BLOCK_X[block] + x * UNIT, y: MARGIN2 + y * UNIT, w: w * UNIT - GAP3, h: h * UNIT - GAP3 };
}
function partOf(key, mode) {
  const does = keyFunction(key, mode);
  return { part: does?.id ?? "none", look: does ? "" : " device__part--unused" };
}
function keyCap(key, mode) {
  const { x, y, w, h } = place2(key);
  const { part, look: look2 } = partOf(key.key, mode);
  const lines2 = labelLines(key.key);
  const lit = EXAMPLE_LIT[mode].includes(key.key);
  return svg2`<g class=${`device__part device__key${look2}`} data-part=${part} data-key=${key.key}>
    <rect class="device__cap device__cap--key" x=${x} y=${y} width=${w} height=${h} rx="5"/>
    ${key.led ? svg2`<rect class=${`device__led${lit ? " device__led--lit" : ""}`} x=${x + w / 2 - 9} y=${y + 6} width="18" height="3" rx="1.5"/>` : null}
    ${lines2.map((line, k) => svg2`<text class="device__key-label" x=${x + w / 2} y=${y + h / 2 + 4 + (k - (lines2.length - 1) / 2) * 11 - (key.second ? 5 : 0)}>${line}</text>`)}
    ${key.second ? svg2`<text class="device__key-label device__key-label--second" x=${x + w / 2} y=${y + h - 8}>${key.second}</text>` : null}
  </g>`;
}
function wheel(key, mode) {
  const { x, y, w, h } = place2(key);
  const r = Math.min(w, h) / 2 - 4;
  const cx = x + w / 2;
  const cy = y + h / 2 + 4;
  const { part, look: look2 } = partOf(key.key, mode);
  return svg2`<g class=${`device__part device__key${look2}`} data-part=${part} data-key="WHEEL">
    <circle class="device__wheel" cx=${cx} cy=${cy} r=${r} />
    <g class="device__turning" data-cx=${cx} data-cy=${cy}>
      <circle class="device__wheel-rim" cx=${cx} cy=${cy} r=${r - 10} />
      <circle class="device__dimple" cx=${cx + r * 0.45} cy=${cy - r * 0.45} r="12"/>
    </g>
  </g>`;
}
function turnWheel(root, degrees) {
  const turning = root.querySelector(".device__turning");
  if (turning) turning.setAttribute("transform", `rotate(${degrees % 360} ${turning.getAttribute("data-cx")} ${turning.getAttribute("data-cy")})`);
}

// src/extensions/help/help-view.ts
var TITLES = { apc: "APC mini mk2", "speed-editor": "Speed Editor" };
function helpView(wheelTest) {
  const body = html2`<div class="help__body"></div>`;
  const tabs = Object.keys(TITLES).map((id) => html2`<button class="help__tab" data-device=${id} onclick=${() => show2(id)}>${TITLES[id]}</button>`);
  const element = html2`<div class="help"><header class="help__head">${tabs}</header>${body}</div>`;
  const show2 = (shown3) => {
    for (const tab of tabs) tab.classList.toggle("help__tab--here", tab.dataset.device === shown3);
    body.replaceChildren(shown3 === "apc" ? apcPage() : speedEditorPage(body, "timeline", wheelTest));
  };
  show2("apc");
  return { element, show: show2 };
}
function apcPage() {
  const head2 = html2`<p class="help-page__note">Columns: the scenes of the bank, 1 to 8 (Shift: 9 to 16). It plays the ME lit at the right.</p>`;
  return devicePage({ drawing: apcDrawing(), entries: APC_MAP, head: head2 });
}
function speedEditorPage(body, mode, wheelTest) {
  const to = (next) => body.replaceChildren(speedEditorPage(body, next, wheelTest));
  const modes = ["source", "timeline"].map((m) => html2`<button class=${classes("help-page__mode", m === mode && "help-page__mode--here")} onclick=${() => to(m)}>${m.toUpperCase()}</button>`);
  const head2 = html2`<div>
    <p class="help-page__note">Timelines screen only. Elsewhere it does nothing. Dim keys: nothing in this mode.</p>
    <div class="help-page__modes">${modes}</div>
    ${wheelTest}
  </div>`;
  const drawing = speedEditorDrawing(mode);
  drawing.addEventListener("click", (event) => {
    const key = event.target.closest("[data-key]")?.getAttribute("data-key");
    if (key === "SOURCE" || key === "TIMELINE") to(key === "SOURCE" ? "source" : "timeline");
  });
  return devicePage({ drawing, entries: entriesFor(mode), head: head2 });
}

// src/extensions/help/model/wheel-test.ts
function tested(test, input, now) {
  const holding = input.held.length > 0;
  if (holding && !test?.running) return { from: input, to: input, began: now, last: now, running: true };
  if (!test?.running) return test;
  const reported = input.reports.count !== test.to.reports.count;
  return { ...test, to: input, last: reported ? now : test.last, running: holding };
}
function testText(test) {
  if (!test) return "Hold a key, turn the wheel once.";
  const count2 = test.to.reports.count - test.from.reports.count;
  const sum = test.to.reports.sum - test.from.reports.sum;
  const degrees = test.to.jog - test.from.jog;
  const seconds2 = ((test.last - test.began) / 1e3).toFixed(1);
  return `${degrees}° counted · reports: ${count2}, sum ${sum} · ${seconds2} s${test.running ? " …" : ""}`;
}

// src/extensions/help/help.ts
var SCREEN2 = "controllers";
var help = {
  id: "help",
  activate({ show: show2, window: window3, actions, subscriptions }) {
    const wheel2 = html2`<p class="help-page__wheel-test" title="Wheel test"></p>`;
    const view = helpView(wheel2);
    let test = null;
    const turn2 = () => turnWheel(view.element, wheelDegrees(show2.state.live.speedEditor.input));
    const measure = () => {
      test = tested(test, show2.state.live.speedEditor.input, performance.now());
      wheel2.textContent = `Wheel: ${testText(test)}`;
      turn2();
    };
    measure();
    view.element.addEventListener("click", turn2);
    const open2 = (device) => {
      view.show(device);
      window3.showScreen(SCREEN2);
      turn2();
    };
    subscriptions.push(
      window3.registerScreen({ id: SCREEN2, title: "Controllers", group: SETUP, hint: "APC and Speed Editor help", order: 40, element: view.element }),
      actions.register("help.apc", () => open2("apc")),
      actions.register("help.speedEditor", () => open2("speed-editor")),
      show2.onDidChange(["live"], measure)
    );
  }
};

// src/extensions/images/image-control.ts
function imageControl(param, target, { extras, onError }) {
  const text = html2`<span class="control__value"></span>`;
  const { scene } = target;
  const choose = (choice2) => {
    if (target.isMoved(param)) return;
    show2(choice2);
    target.set(param, choice2);
  };
  const thumbnails = (scene.images ?? []).map((choice2) => ({ choice: choice2, button: thumbnail(scene.id, choice2, () => choose(choice2)) }));
  const show2 = (chosen) => {
    text.textContent = shortName(String(chosen ?? ""));
    for (const { choice: choice2, button: button3 } of thumbnails) button3.classList.toggle("image-choice--chosen", choice2 === chosen);
  };
  const element = html2`<div class="control control--wide image-control" data-param=${param.name}>
    <div class="control__head"><b class="control__name">${param.label}</b>${text}${extras}</div>
    <div class="image-control__choices">${thumbnails.map(({ button: button3 }) => button3)}${uploadButton(choose, onError)}</div>
  </div>`;
  return { element, param, fader: null, sync: () => show2(target.valueOf(param)) };
}
function thumbnail(scene, choice2, choose) {
  const address = `/api/image?id=${encodeURIComponent(scene)}&f=${encodeURIComponent(choice2)}`;
  return html2`<button class="image-choice" title=${choice2} onclick=${choose}>
    <img class="image-choice__picture" loading="lazy" src=${address}><span class="image-choice__name">${shortName(choice2)}</span>
  </button>`;
}
function uploadButton(choose, onError) {
  const label3 = html2`<span>＋ upload</span>`;
  const picked = async (event) => {
    const input = event.target;
    const file = input.files?.[0];
    if (!file) return;
    label3.textContent = "uploading…";
    try {
      choose(await upload(file));
    } catch (error) {
      onError(`upload: ${error instanceof Error ? error.message : error}`);
    }
    label3.textContent = "＋ upload";
    input.value = "";
  };
  return html2`<label class="image-choice image-choice--upload">${label3}<input type="file" accept="image/png,image/jpeg,image/webp" onchange=${picked} hidden></label>`;
}
async function upload(file) {
  const response = await fetch(`/api/upload?name=${encodeURIComponent(file.name)}`, { method: "POST", body: file });
  const reply = await response.json();
  if (!reply.ok || reply.value == null) throw new Error(reply.error ?? "the show did not take it");
  return reply.value;
}
function shortName(choice2) {
  return choice2.replace(/^show:images\//, "");
}

// src/extensions/images/images.ts
var images = {
  id: "images",
  activate({ window: window3, controls, subscriptions }) {
    const onError = (message) => window3.showMessage(message);
    subscriptions.push(controls.registerKind("image", (param, target, extras) => imageControl(param, target, { extras, onError })));
  }
};

// src/extensions/mes/me-card.ts
function meCard(state, me, options) {
  const mixing = me.transitionPosition;
  return html2`<div class=${classes("me-card", options.isActive && "me-card--active")}>
    <button class="me-card__choose" onclick=${options.choose}>
      <span class="me-card__name">${me.name}</span>
      ${onBus(state, "program", mixing == null ? "PGM" : percent(mixing).replace(" ", ""), me.program)}
      ${onBus(state, mixing == null ? "preview" : "program", "PVW", me.preview)}
      ${me.dsks.map((dsk, n) => dsk.level > 0 ? tag("program", `DSK ${n + 1}`) : null)}
      ${me.automix ? tag("runs", "AUTOMIX") : null}
      ${me.loading.length ? tag("loads", "loading") : null}
    </button>
    ${healthButton(me, options.showHealth)}
  </div>`;
}
function tag(look2, text) {
  return html2`<span class=${`me-card__tag me-card__tag--${look2}`}>${text}</span>`;
}
function onBus(state, look2, label3, bus) {
  return html2`<span class="me-card__bus">${tag(look2, label3)}${` ${bus ? nameOf(state, bus.scene) : "black"}`}</span>`;
}
function healthButton({ health: health2 }, open2) {
  const load = health2.headroom == null ? "–" : percent(1 - health2.headroom);
  const look2 = !health2.smooth ? "me-card__health--bad" : health2.dropped > 0 && "me-card__health--dropped";
  return html2`<button class=${classes("me-card__health", look2)} title="dropped frames in the last minute (red: it stutters now) · load. Tap: the last minute" onclick=${open2}>
    <b class="me-card__drops">${health2.dropped} dropped</b>${` · ${load}`}
  </button>`;
}

// src/extensions/mes/mes.ts
var mes = {
  id: "mes",
  activate({ show: show2, window: window3, actions, subscriptions }) {
    const name = html2`<span></span>`;
    const cards = html2`<div class="me-cards"></div>`;
    const buttons2 = html2`<div class="me-buttons__list"></div>`;
    const activate = (me) => show2.send({ do: "activeMe", me });
    const drawCards = () => {
      const { live, show: { activeMe } } = show2.state;
      morphChildren(cards, live.mes.map((me, i) => meCard(show2.state, me, {
        isActive: i === activeMe,
        choose: () => {
          activate(i);
          window3.closeFlyout();
        },
        showHealth: () => window3.openMenu()
      })));
    };
    const open2 = () => {
      drawCards();
      window3.openFlyout(opener, cards);
    };
    const hint = "the MEs: what is on air and next, how they play; a tap makes one the active one";
    const opener = html2`<button class="me-opener opens" title=${hint} onclick=${open2}><small class="me-opener__label">ME</small>${name}</button>`;
    let drawnFrom = "";
    const drawButtons = () => {
      const { live, show: { activeMe } } = show2.state;
      const from2 = JSON.stringify([activeMe, live.mes.map((me) => me.name)]);
      if (from2 === drawnFrom) return;
      drawnFrom = from2;
      name.textContent = show2.activeMe.name;
      morphChildren(buttons2, live.mes.map((me, i) => html2`<button class=${classes("me-buttons__button", i === activeMe && "me-buttons__button--active")} title=${me.name} onclick=${() => activate(i)}>${me.name}</button>`));
    };
    const draw = () => {
      drawButtons();
      if (cards.isConnected) drawCards();
    };
    subscriptions.push(
      window3.addTo("topbar", opener, 10),
      window3.addTo("side", html2`<div class="me-buttons"><span class="me-buttons__label">ME</span>${buttons2}</div>`, 10),
      show2.onDidChange(["show", "live"], draw),
      actions.register("mes.next", () => activate((show2.state.show.activeMe + 1) % show2.state.live.mes.length)),
      actions.registerKey({ key: "tab", action: "mes.next", when: () => window3.takesShowKeys })
    );
    draw();
  }
};

// src/core/peaks/peaks.ts
var RETRY_MS = 2e3;
var Peaks = class {
  #fetch;
  #changed = new EventEmitter();
  #known = /* @__PURE__ */ new Map();
  constructor(fetch2) {
    this.#fetch = fetch2;
  }
  /** After a waveform came in. */
  onDidChange = this.#changed.event;
  /** The waveform of a `file` of the timeline `scene`, or of the music player (null: not here yet; it is asked for). */
  of(scene, { file, seconds: seconds2 }) {
    if (seconds2 === null) return null;
    const key = JSON.stringify([scene, file, seconds2]);
    if (!this.#known.has(key)) void this.#load(key, scene, file);
    return this.#known.get(key) ?? null;
  }
  async #load(key, scene, file) {
    this.#known.set(key, null);
    try {
      this.#known.set(key, await this.#fetch(scene, file));
      this.#changed.fire();
    } catch {
      setTimeout(() => this.#known.delete(key), RETRY_MS);
    }
  }
};

// src/core/sound-files/sound-files.ts
var SOUND = /\.(wav|aiff?|mp3|flac|m4a|aac|ogg)$/i;
function isSoundFile(name) {
  return SOUND.test(name);
}
function fileName(file) {
  return file.replace(/^.*\//, "").replace(/\.[^.]+$/, "");
}

// src/hosts/linked-folders/search.ts
var MOST = 200;
function found(folders, typed) {
  const words = plain(typed).split(/\s+/).filter(Boolean);
  const all = folders.map((folder) => ({ folder, files: (folder.files ?? []).filter((file) => words.every((word) => plain(file).includes(word))) }));
  let room = MOST;
  const shown3 = all.map(({ folder, files: files2 }) => {
    const some = files2.slice(0, room);
    room -= some.length;
    return { folder, files: some };
  });
  const count2 = all.reduce((sum, { files: files2 }) => sum + files2.length, 0);
  return { shown: shown3, more: Math.max(0, count2 - MOST) };
}
function plain(text) {
  return text.normalize("NFD").replace(new RegExp("\\p{M}", "gu"), "").toLowerCase();
}

// src/hosts/linked-folders/linked-folders.ts
var folderServer = {
  folders: () => getJson("/api/song-folders"),
  link: (folder) => postJson("/api/song-folders", folder)
};
var LinkedFolders = class {
  #ports;
  #list = html2`<div class="linked-folders__list"></div>`;
  #search;
  element;
  #folders = [];
  /** The folders there were when one was linked here: the new one becomes the playlist. */
  #before = null;
  /** The folders' names as they were asked about last. */
  #asked = "";
  constructor(ports) {
    this.#ports = ports;
    this.#search = html2`<input class="field linked-folders__field" type="search" placeholder="search" aria-label="search the linked folders" autocapitalize="off" autocorrect="off" spellcheck="false" oninput=${() => this.#draw()}>`;
    const typed = html2`<input class="field linked-folders__field" placeholder="~/Music/set" aria-label="folder to link" autocapitalize="off" autocorrect="off" spellcheck="false">`;
    const link = () => void this.#link(typed);
    typed.addEventListener("keydown", (event) => event.key === "Enter" && link());
    this.element = html2`<div class="linked-folders">
      ${this.#search}${this.#list}
      <div class="linked-folders__link">${typed}<button class="linked-folders__button" onclick=${link}>link folder</button></div>
    </div>`;
  }
  /** Whether any folder is linked. */
  get isAny() {
    return this.#names.length > 0;
  }
  /** It is seen from now on: reads the folders again, without a search. */
  async open() {
    this.#search.value = "";
    this.#draw();
    await this.#load();
  }
  focusSearch() {
    if (this.isAny && this.element.isConnected) this.#search.focus({ preventScroll: true });
  }
  /** After the show's state changed: a folder may have been linked or unlinked. */
  follow() {
    if (!this.element.isConnected) return;
    if (this.#asked === JSON.stringify(this.#names)) this.#draw();
    else void this.#load();
  }
  get #names() {
    return this.#ports.show.state.sound.folders;
  }
  async #load() {
    const asked2 = JSON.stringify(this.#names);
    this.#asked = asked2;
    try {
      const folders = await this.#ports.server.folders();
      if (this.#asked !== asked2) return;
      this.#folders = folders;
      this.#playLinked();
      this.#draw();
    } catch (error) {
      this.#say(error);
    }
  }
  #playLinked() {
    const before = this.#before;
    const linked = before && this.#folders.find(({ name }) => !before.includes(name));
    if (!linked) return;
    this.#before = null;
    if (linked.files?.length) this.#ports.playlist?.choose(linked);
  }
  async #link(field) {
    if (!field.value.trim()) return;
    this.#before = [...this.#names];
    try {
      const { ok, error } = await this.#ports.server.link(field.value);
      if (ok) field.value = "";
      else {
        this.#before = null;
        this.#say(error);
      }
    } catch (error) {
      this.#before = null;
      this.#say(error);
    }
  }
  #say(error) {
    this.#ports.say(`linked folders: ${error instanceof Error ? error.message : error}`);
  }
  #draw() {
    const { shown: shown3, more } = found(this.#folders, this.#search.value);
    this.#search.hidden = !this.#folders.some(({ files: files2 }) => files2?.length);
    morphChildren(this.#list, [
      ...shown3.flatMap(({ folder, files: files2 }) => [this.#head(folder), ...files2.map((file) => this.#row(folder, file))]),
      ...more ? [html2`<div class="linked-folders__more">+ ${more}</div>`] : []
    ]);
  }
  #head(folder) {
    const look2 = classes("linked-folders__head", !folder.files && "linked-folders__head--missing");
    return html2`<div class=${look2}>
      <div class="linked-folders__folder"><b>${folder.name}</b> <span class="linked-folders__path">${folder.files ? folder.path : `not found: ${folder.path}`}</span></div>
      ${this.#playlistButton(folder)}
      <button class="linked-folders__button" aria-label=${`unlink ${folder.name}`} onclick=${() => void this.#unlink(folder)}>unlink</button>
    </div>`;
  }
  #playlistButton(folder) {
    const { playlist } = this.#ports;
    if (!playlist || !folder.files?.length) return null;
    const isIt = playlist.current() === folder.name;
    return html2`<button class=${classes("linked-folders__button", isIt && "linked-folders__button--on")} aria-pressed=${String(isIt)} onclick=${() => playlist.choose(folder)}>Playlist</button>`;
  }
  #row(folder, file) {
    const below = file.includes("/") ? file.slice(0, file.lastIndexOf("/")) : "";
    return html2`<button class="linked-folders__row" onclick=${() => this.#ports.choose(`${folder.name}/${file}`)}>
      <span class="linked-folders__name">${fileName(file)}</span><span class="linked-folders__path">${below}</span>
    </button>`;
  }
  async #unlink(folder) {
    if (folder.used.length && !await confirmInterruption(this.element, this.#unlinking(folder))) return;
    this.#ports.show.send({ do: "unlinkSongFolder", name: folder.name });
  }
  #unlinking({ name, used }) {
    const { show: show2, timelines } = this.#ports.show.state;
    const onAir = timelines.filter((timeline2) => timeline2.onAir).map(({ scene }) => show2.scenes.find(({ id }) => id === scene)?.name ?? scene);
    return { question: `Unlink ${name}?`, effects: [`Its songs are no longer heard in ${used.join(", ")}.`], onAir: used.filter((timeline2) => onAir.includes(timeline2)), confirm: "unlink" };
  }
};

// src/hosts/sound-files/sound-files.ts
function soundFilePicker(picked) {
  const changed = () => {
    const files2 = [...picker.files ?? []];
    picker.value = "";
    picked(files2);
  };
  const picker = html2`<input type="file" accept="audio/*,.wav,.aif,.aiff,.mp3,.flac,.m4a,.aac,.ogg" multiple hidden onchange=${changed}>`;
  return picker;
}
async function sendSoundFile(scene, file) {
  const response = await fetch(`/api/song?${of(scene)}name=${encodeURIComponent(file.name)}`, { method: "POST", body: file });
  const reply = await response.json();
  if (!reply.ok || !reply.value) throw new Error(reply.error ?? "the show did not take it");
  return reply.value;
}
async function fetchPeaks(scene, file) {
  const response = await fetch(`/api/song/peaks?${of(scene)}file=${encodeURIComponent(file)}`);
  if (!response.ok) throw new Error(`${file}: no waveform`);
  return new Uint8Array(await response.arrayBuffer());
}
function of(scene) {
  return scene === null ? "" : `scene=${encodeURIComponent(scene)}&`;
}
function onSoundFilesDropped(element, { light, take, say }) {
  const hasFiles = ({ dataTransfer }) => !!dataTransfer?.types.includes("Files");
  element.addEventListener("dragover", (event) => {
    if (!hasFiles(event)) return;
    event.preventDefault();
    light(true);
  });
  element.addEventListener("dragleave", ({ relatedTarget }) => {
    if (!element.contains(relatedTarget)) light(false);
  });
  element.addEventListener("drop", (event) => {
    if (!hasFiles(event)) return;
    event.preventDefault();
    light(false);
    const files2 = [...event.dataTransfer.files];
    const others2 = files2.filter(({ name }) => !isSoundFile(name));
    if (others2.length) say(`not a sound file: ${others2.map(({ name }) => name).join(", ")}`);
    take(files2.filter(({ name }) => isSoundFile(name)), event);
  });
}

// src/extensions/music-player/add-songs.ts
var AddSongs = class {
  #ports;
  #folders;
  #button;
  element;
  constructor(ports) {
    this.#ports = ports;
    this.#folders = new LinkedFolders({ ...ports, choose: (file) => this.#add([file]), playlist: { current: () => ports.show.state.music.folder, choose: (folder) => this.#play(folder) } });
    const picker = soundFilePicker((files2) => void this.upload(files2));
    this.#button = html2`<button class="add-songs__upload" onclick=${() => picker.click()}>upload</button>`;
    this.element = html2`<div class="add-songs" hidden>${this.#button}${picker}${this.#folders.element}</div>`;
  }
  say(message) {
    this.#ports.say(message);
  }
  /** Opens it, or closes it. */
  toggle() {
    this.element.hidden = !this.element.hidden;
    if (!this.element.hidden) void this.#folders.open().then(() => this.#folders.focusSearch());
  }
  /** The folder that is the playlist read again: files that came join it, those that are gone leave. */
  async readFolder() {
    const { folder: name, songs } = this.#ports.show.state.music;
    if (name === null) return;
    try {
      const folder = (await this.#ports.server.folders()).find((each) => each.name === name);
      if (!folder?.files?.length || this.#ports.show.state.music.folder !== name) return;
      const sorted = (files2) => JSON.stringify([...files2].sort());
      if (sorted(filesOf(folder)) !== sorted(songs.map(({ file }) => file))) this.#play(folder);
    } catch (error) {
      this.#ports.say(`linked folders: ${error instanceof Error ? error.message : error}`);
    }
  }
  /** After the show's state changed. */
  follow() {
    if (!this.element.hidden) this.#folders.follow();
  }
  /** `files` into the show's folder of music and to the end of the playlist, each as soon as it is there. */
  async upload(files2) {
    this.#button.disabled = true;
    this.#button.textContent = "uploading…";
    try {
      for (const file of files2) this.#add([await (this.#ports.send ?? sendSoundFile)(null, file)]);
    } catch (error) {
      this.#ports.say(`upload: ${error instanceof Error ? error.message : error}`);
    }
    this.#button.disabled = false;
    this.#button.textContent = "upload";
  }
  #play(folder) {
    this.#ports.show.send({ do: "playFolder", folder: folder.name, files: filesOf(folder) });
  }
  #add(files2) {
    this.#ports.show.send({ do: "addSongs", files: files2 });
  }
};
function filesOf({ name, files: files2 }) {
  return (files2 ?? []).map((file) => `${name}/${file}`);
}

// src/extensions/music-player/model/music-clock.ts
function isRunning({ state }) {
  return state !== "stopped";
}
var MusicClock = class {
  #last = null;
  #at = 0;
  /** `music`: as the show sent it, at `now` (ms). */
  tell(music, now) {
    if (music === this.#last) return;
    this.#last = music;
    this.#at = now;
  }
  /** Seconds in the current song. */
  position(now) {
    if (!this.#last) return 0;
    const { state, position } = this.#last;
    const goesOn = state === "playing" || state === "fadingOut";
    const at = position + (goesOn ? (now - this.#at) / 1e3 : 0);
    return Math.min(Math.max(0, at), currentSong(this.#last)?.seconds ?? Infinity);
  }
};
function currentSong({ songs, current }) {
  return songs.find(({ id }) => id === current);
}

// src/extensions/music-player/model/playlist.ts
function clockText(seconds2) {
  const whole = Math.floor(seconds2);
  return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, "0")}`;
}
function gainText(gain2) {
  const whole = Math.round(gain2);
  return `${whole > 0 ? "+" : whole < 0 ? "−" : "±"}${Math.abs(whole)} dB`;
}
function movedTo(songs, song, to) {
  const others2 = songs.filter(({ id }) => id !== song);
  const moved4 = songs.filter(({ id }) => id === song);
  return [...others2.slice(0, to), ...moved4, ...others2.slice(to)];
}
function songAfter(songs, song) {
  return songs[songs.findIndex(({ id }) => id === song) + 1]?.id ?? null;
}

// src/extensions/music-player/music-button.ts
var MusicButton = class {
  #title = html2`<span class="music-button__title"></span>`;
  #left = html2`<span class="music-button__left"></span>`;
  #progress = html2`<i class="music-button__progress"></i>`;
  #play;
  opener;
  element;
  #isRunning = false;
  constructor(send, open2) {
    this.#play = html2`<button class="music-button__play" onclick=${() => send({ do: this.#isRunning ? "pauseMusic" : "playMusic" })}></button>`;
    this.opener = html2`<button class="music-button__song opens" aria-label="music" onclick=${open2}>${this.#title}${this.#left}${this.#progress}</button>`;
    this.element = html2`<div class="music-button">${this.#play}${this.opener}</div>`;
  }
  draw(music) {
    const song = currentSong(music);
    this.#isRunning = isRunning(music);
    showPlaying(this.#play, this.#isRunning);
    this.#play.disabled = !song;
    this.#title.textContent = song ? fileName(song.file) : "music";
    this.element.classList.toggle("music-button--playing", this.#isRunning);
  }
  showPosition(music, position) {
    const seconds2 = currentSong(music)?.seconds;
    this.#left.textContent = seconds2 ? `-${clockText(seconds2 - position)}` : "";
    this.#progress.style.transform = `scaleX(${seconds2 ? position / seconds2 : 0})`;
  }
};
function showPlaying(button3, running) {
  button3.textContent = running ? "❚❚" : "▶";
  button3.ariaLabel = running ? "Pause" : "Play";
}

// src/hosts/pointer-drag/pointer-drag.ts
var CLICK_PX = 4;
function followPointer(down, holder, drag) {
  let isDrag = false;
  const listening = new AbortController();
  const onMove = (event) => {
    if (event.pointerId !== down.pointerId) return;
    if (!isDrag) {
      if (Math.hypot(event.clientX - down.clientX, event.clientY - down.clientY) < CLICK_PX) return;
      isDrag = true;
      if (event.isTrusted) holder.setPointerCapture(event.pointerId);
    }
    drag.move(event);
  };
  const onEnd = (event) => {
    if (event.pointerId !== down.pointerId) return;
    listening.abort();
    drag.done({ isDrag, isKept: event.type === "pointerup" });
  };
  const onSecondFinger = (event) => {
    if (event.pointerType !== "touch" || event.pointerId === down.pointerId) return;
    listening.abort();
    drag.done({ isDrag: true, isKept: false });
  };
  const { signal } = listening;
  addEventListener("pointerdown", onSecondFinger, { signal, capture: true });
  addEventListener("pointermove", onMove, { signal });
  addEventListener("pointerup", onEnd, { signal });
  addEventListener("pointercancel", onEnd, { signal });
}

// src/extensions/music-player/playlist-view.ts
var EDGE = 30;
var SCROLL = 10;
var PlaylistView = class {
  element = html2`<div class="playlist"></div>`;
  #send;
  #music = null;
  /** The order while a song is dragged, and until the show has it. */
  #order = null;
  #dragged = null;
  constructor(send) {
    this.#send = send;
  }
  draw(music) {
    if (this.#dragged === null && music !== this.#music) this.#order = null;
    this.#music = music;
    morphChildren(this.element, (this.#order ?? music.songs).map((song) => this.#row(song, music)));
  }
  #row(song, music) {
    const { id, file, error } = song;
    const plays = id === music.current && isRunning(music);
    const look2 = classes(
      "playlist__song",
      id === music.current && (plays ? "playlist__song--playing" : "playlist__song--current"),
      id === music.next && !plays && "playlist__song--next",
      error && "playlist__song--failed",
      id === this.#dragged && "playlist__song--dragged"
    );
    const name = fileName(file);
    return html2`<div class=${look2}>
      <span class="playlist__grip" onpointerdown=${(event) => this.#drag(event, id)}>≡</span>
      <button class="playlist__name" title=${error} onclick=${() => this.#send({ do: "chooseSong", song: id })}>${name}</button>
      <span class="playlist__facts">${facts(song, music)}</span>
      <button class="playlist__remove" aria-label=${`remove ${name}`} disabled=${plays} onclick=${() => this.#send({ do: "dropSong", song: id })}>✕</button>
    </div>`;
  }
  #drag(down, song) {
    down.preventDefault();
    const songs = this.#music?.songs ?? [];
    this.#dragged = song;
    followPointer(down, this.element, {
      move: ({ clientY }) => {
        this.#scroll(clientY);
        const to = this.#placeAt(clientY);
        if (to < 0) return;
        this.#order = movedTo(songs, song, to);
        this.draw(this.#music);
      },
      done: ({ isDrag, isKept }) => {
        this.#dragged = null;
        const isMoved2 = isDrag && isKept && this.#order !== null;
        if (isMoved2) this.#send({ do: "moveSong", song, before: songAfter(this.#order, song) });
        else this.#order = null;
        this.draw(this.#music);
      }
    });
  }
  /** The place in the list at the height `y` of the page; -1: beside it. */
  #placeAt(y) {
    return [...this.element.children].findIndex((row6) => {
      const { top, bottom } = row6.getBoundingClientRect();
      return y >= top && y < bottom;
    });
  }
  #scroll(y) {
    const { top, bottom } = this.element.getBoundingClientRect();
    if (y < top + EDGE) this.element.scrollTop -= SCROLL;
    if (y > bottom - EDGE) this.element.scrollTop += SCROLL;
  }
};
function facts({ error, seconds: seconds2, gain: gain2 }, { matchLoudness }) {
  if (error) return "cannot be read";
  if (seconds2 === null) return "…";
  const matched = matchLoudness && gain2 !== null ? html2`<span class="playlist__gain">${gainText(gain2)}</span>` : null;
  return [matched, html2`<span class="playlist__length">${clockText(seconds2)}</span>`];
}

// src/extensions/music-player/model/overview.ts
function overview(peaks, count2) {
  const parts = Array.from({ length: count2 }, (_, k) => {
    const from2 = Math.floor(k * peaks.length / count2);
    const part = peaks.subarray(from2, Math.max(from2 + 1, Math.floor((k + 1) * peaks.length / count2)));
    return part.reduce((sum, peak) => sum + peak, 0) / (part.length || 1);
  });
  const loudest = Math.max(1, ...parts);
  return parts.map((part) => part / loudest);
}

// src/extensions/music-player/song-wave.ts
var BARS = 160;
var SongWave = class {
  #all = html2`<div class="song-wave__all"></div>`;
  #played = html2`<div class="song-wave__played"></div>`;
  element;
  #peaks;
  #shown = null;
  #seconds = null;
  constructor(send, peaks) {
    this.#peaks = peaks;
    const seek = ({ clientX }) => {
      const { left, width } = this.element.getBoundingClientRect();
      if (this.#seconds !== null) send({ do: "seekMusic", at: clamp01((clientX - left) / width) * this.#seconds });
    };
    this.element = html2`<div class="song-wave" onclick=${seek}>${this.#all}${this.#played}<i class="song-wave__here"></i></div>`;
  }
  draw(music) {
    const song = currentSong(music);
    this.#seconds = song?.seconds ?? null;
    const peaks = song ? this.#peaks.of(null, song) : null;
    if (peaks === this.#shown) return;
    this.#shown = peaks;
    for (const part of [this.#all, this.#played]) part.replaceChildren(...peaks ? [bars(peaks)] : []);
  }
  showPosition(position) {
    this.element.style.setProperty("--at", String(this.#seconds ? position / this.#seconds : 0));
  }
};
function bars(peaks) {
  const lines2 = overview(peaks, BARS).map((loud, k) => {
    const half = Math.max(0.01, loud * 0.48);
    return `M${k + 0.5} ${(0.5 - half).toFixed(3)}V${(0.5 + half).toFixed(3)}`;
  });
  return svg2`<svg class="song-wave__bars" preserveAspectRatio="none" viewBox=${`0 0 ${BARS} 1`}><path d=${lines2.join("")}></path></svg>`;
}

// src/extensions/music-player/music-panel.ts
var MusicPanel = class {
  #show;
  #send;
  #adding;
  #title = html2`<h3 class="music-panel__title"></h3>`;
  #time = html2`<span class="music-panel__time"></span>`;
  #wave;
  #transport = html2`<div class="music-panel__transport"></div>`;
  #held = html2`<div class="music-panel__held"></div>`;
  #volume;
  #settings = html2`<div class="music-panel__settings"></div>`;
  #name = html2`<h4 class="music-panel__name"></h4>`;
  #add;
  #playlist;
  element;
  constructor({ show: show2, send, adding, peaks }) {
    this.#show = show2;
    this.#send = send;
    this.#adding = adding;
    this.#wave = new SongWave(send, peaks);
    this.#volume = volumeRow((volume) => show2.sendSoon("music volume", { do: "setMusicVolume", volume }));
    this.#playlist = new PlaylistView(send);
    const toggle2 = () => {
      adding.toggle();
      const isOpen = !adding.element.hidden;
      this.#add.classList.toggle("opens--open", isOpen);
      this.element.classList.toggle("music-panel--adding", isOpen);
    };
    this.#add = html2`<button class="music-panel__add opens" onclick=${toggle2}>＋ song</button>`;
    this.element = html2`<div class="music-panel">
      ${adding.element}
      <section class="music-panel__player">
        <div class="music-panel__song">${this.#title}${this.#time}</div>
        ${this.#wave.element}${this.#transport}${this.#held}${this.#volume.element}${this.#settings}
      </section>
      <section class="music-panel__list">
        <div class="music-panel__head">${this.#name}${this.#add}</div>
        ${this.#playlist.element}
      </section>
    </div>`;
    onSoundFilesDropped(this.element, {
      light: (on) => this.element.classList.toggle("music-panel--takes-files", on),
      take: (files2) => void adding.upload(files2),
      say: (message) => adding.say(message)
    });
  }
  draw() {
    const { state } = this.#show;
    const { music } = state;
    const song = currentSong(music);
    this.#title.textContent = song ? fileName(song.file) : "no song";
    this.#held.textContent = music.heldBy ? `${nameOf(state, music.heldBy)} is on air with its songs` : "";
    this.#wave.draw(music);
    morphChildren(this.#transport, this.#buttons(music));
    this.#volume.show(music.volume);
    morphChildren(this.#settings, this.#rows(state));
    this.#name.textContent = music.folder ? `Playlist: ${music.folder}` : "Playlist";
    this.#adding.follow();
    this.#playlist.draw(music);
  }
  showPosition(music, position) {
    const seconds2 = currentSong(music)?.seconds;
    this.#time.textContent = seconds2 ? `${clockText(position)} / ${clockText(seconds2)}` : "";
    this.#wave.showPosition(position);
  }
  #buttons(music) {
    const running = isRunning(music);
    const isFading = music.state === "fadingOut";
    const play = html2`<button class=${classes("music-panel__button", running && "music-panel__button--playing")} disabled=${!currentSong(music)} onclick=${() => this.#send({ do: running ? "pauseMusic" : "playMusic" })}></button>`;
    showPlaying(play, running);
    return [
      play,
      html2`<button class="music-panel__button" disabled=${music.next === null} onclick=${() => this.#send({ do: "nextSong" })}>next ⏭</button>`,
      html2`<button class=${classes("music-panel__button", isFading && "music-panel__button--fading")} disabled=${!running || isFading} onclick=${() => this.#send({ do: "fadeOutMusic" })}>fade out</button>`
    ];
  }
  #rows({ music, sound }) {
    const send = this.#send;
    const heard = new Set(music.outputs);
    const outputs = sound.settings.outputs.filter(({ role }) => role === "pa").map(({ id, name }) => {
      const others2 = music.outputs.filter((other) => other !== id);
      return toggle(name, heard.has(id), (on) => send({ do: "setMusicOutputs", outputs: on ? [...others2, id] : others2 }));
    });
    return [
      row2("after song", segmented([["keepGoing", "keep going"], ["stop", "stop"]], music.afterSong, (after) => send({ do: "setAfterSong", after }))),
      row2("loudness", toggle("match songs", music.matchLoudness, (on) => send({ do: "matchLoudness", on }))),
      row2("outputs", outputs.length ? html2`<div class="music-panel__outputs">${outputs}</div>` : html2`<span>none</span>`)
    ];
  }
};
function row2(name, content) {
  return html2`<div class="music-panel__row"><span class="music-panel__label">${name}</span>${content}</div>`;
}
function toggle(name, isOn2, set) {
  return html2`<button class=${classes("segmented__button", isOn2 && "segmented__button--chosen")} aria-pressed=${String(isOn2)} onclick=${() => set(!isOn2)}>${name}</button>`;
}
function volumeRow(set) {
  const label3 = html2`<b class="music-panel__percent"></b>`;
  const draw = () => {
    label3.textContent = `${range.value} %`;
    fillTrack(range);
  };
  let isHeld = false;
  const slide2 = () => {
    draw();
    set(Number(range.value) / 100);
  };
  const range = html2`<input class="music-panel__volume" type="range" min="0" max="100" aria-label="volume" oninput=${slide2} onpointerdown=${() => isHeld = true}>`;
  for (const end of ["pointerup", "pointercancel"]) addEventListener(end, () => isHeld = false);
  const show2 = (volume) => {
    if (isHeld) return;
    range.value = String(Math.round(volume * 100));
    draw();
  };
  return { element: row2("volume", html2`<div class="music-panel__slider">${range}${label3}</div>`), show: show2 };
}

// src/extensions/music-player/music-player.ts
var TICK_MS = 200;
var musicPlayer = {
  id: "music-player",
  activate(context) {
    const { show: show2, window: window3, subscriptions } = context;
    const clock = new MusicClock();
    const peaks = new Peaks(fetchPeaks);
    const send = playing(context);
    const say = (message) => window3.showMessage(message);
    const adding = new AddSongs({ show: show2, server: folderServer, say });
    const panel = new MusicPanel({ show: show2, send, adding, peaks });
    const button3 = new MusicButton(send, () => {
      const flyout = window3.openFlyout(button3.opener, panel.element);
      if (!flyout) return;
      draw();
      flyout.place();
      void adding.readFolder();
    });
    const tick = () => {
      const { music } = show2.state;
      const position = clock.position(performance.now());
      button3.showPosition(music, position);
      if (panel.element.isConnected) panel.showPosition(music, position);
    };
    const draw = () => {
      const { music } = show2.state;
      clock.tell(music, performance.now());
      button3.draw(music);
      if (panel.element.isConnected) panel.draw();
      tick();
    };
    onSoundFilesDropped(button3.element, { light: (on) => button3.element.classList.toggle("music-button--takes-files", on), take: (files2) => void adding.upload(files2), say });
    const ticking = setInterval(() => isRunning(show2.state.music) && tick(), TICK_MS);
    subscriptions.push(
      window3.addTo("topbar", button3.element, 15),
      show2.onDidChange(["music", "sound", "show"], draw),
      peaks.onDidChange(draw),
      new Disposable(() => clearInterval(ticking))
    );
    draw();
  }
};
function playing({ show: show2, window: window3 }) {
  return (command) => {
    const { heldBy } = show2.state.music;
    if (command.do === "playMusic" && heldBy) window3.showMessage(`${nameOf(show2.state, heldBy)} is on air with its songs`);
    else show2.send(command);
  };
}

// src/extensions/pinning/pinning.ts
var pinning = {
  id: "pinning",
  activate({ show: show2, controls, subscriptions }) {
    subscriptions.push(
      controls.registerControlMenu((scene, param) => {
        if (!isRandomized(param)) return null;
        const isOn2 = isPinned(show2, scene, param);
        return { label: "Pin", isOn: isOn2, act: () => sendToScene(show2, scene.id, { do: "pin", name: param.name, pinned: !isOn2 }) };
      }),
      controls.registerControlExtra((scene, param) => isRandomized(param) ? pinMark(show2, scene, param) : null)
    );
  }
};
function isRandomized(param) {
  return isRanged(param) || param.kind === "color" || param.kind === "point" && param.min !== null && param.max !== null;
}
function isPinned(show2, scene, param) {
  return controlsOf(show2.state, scene.id).pinned?.includes(param.name) ?? false;
}
function pinMark(show2, scene, param) {
  const element = html2`<span class="pin-mark" title="Pinned" hidden>📌</span>`;
  return { element, sync: () => void (element.hidden = !isPinned(show2, scene, param)) };
}

// src/extensions/renders/model/renders-model.ts
var ROUGHLY_ONE = 0.03;
var NAMES = { thumbnails: "Thumbnails", audioGains: "Audio gains" };
function progressLine({ kind, done, of: of2, progress: progress2, failed: failed2 }) {
  const name = NAMES[kind];
  const without = failed2.length ? `, ${failed2.length} without result` : "";
  switch (progress2.state) {
    case "running":
      return `${name}: ${done} of ${of2}${progress2.scene ? ` · ${progress2.scene}` : ""}`;
    case "done":
      return `${name}: done${without}`;
    case "stopped":
      return `${name}: stopped at ${done} of ${of2}${without}`;
    case "failed":
      return `${name}: ${progress2.error}`;
  }
}
function isRunning2(job) {
  return job?.progress.state === "running";
}
function songChoices({ songs }) {
  const files2 = /* @__PURE__ */ new Map();
  for (const { file, seconds: seconds2, error } of songs) {
    if (seconds2 !== null && !error && !files2.has(file)) files2.set(file, `${file} · ${minutes(seconds2)}`);
  }
  return [...files2].map(([file, label3]) => ({ file, label: label3 }));
}
function minutes(seconds2) {
  const whole = Math.round(seconds2);
  return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, "0")}`;
}
function startInterruption(kind, mes2) {
  const thumbnails = kind === "thumbnails";
  return {
    question: thumbnails ? "Render new thumbnails?" : "Measure the audio gains?",
    effects: [
      "Every scene renders at full speed, one after the other: the live picture may drop frames until it ends.",
      thumbnails ? "The pictures on the PVW buttons are replaced." : "The gains change only with Apply."
    ],
    onAir: mes2.filter(isSeen2).map(({ name }) => name),
    confirm: thumbnails ? "render" : "measure"
  };
}
function isSeen2(me) {
  return (me.program !== null || me.dsks.some(({ onAir }) => onAir)) && !me.fadeToBlack?.on;
}
function gainRows(audio, scenes, by) {
  return audio.scenes.map(({ scene: id, reaction, unrest, byReaction, byUnrest }) => {
    const scene = scenes.find((each) => each.id === id);
    const measured3 = by === "reaction" ? byReaction : byUnrest;
    return { scene: id, name: scene?.look.name || scene?.name || id, reaction, unrest, old: scene?.look.audioGain ?? 1, new: measured3 === null ? null : asSet(measured3) };
  });
}
function asSet(gain2) {
  return Math.abs(gain2 - 1) < ROUGHLY_ONE ? 1 : gain2;
}
function changedLooks(rows, scenes) {
  return rows.flatMap(({ scene: id, old, new: gain2 }) => {
    const scene = scenes.find((each) => each.id === id);
    if (!scene || gain2 === null || gain2 === old) return [];
    const { audioGain: _, ...rest } = scene.look;
    return [{ scene, look: gain2 === 1 ? rest : { ...rest, audioGain: gain2 } }];
  });
}

// src/extensions/renders/renders-view.ts
var RendersView = class {
  #content = html2`<div></div>`;
  element = html2`<div class="renders">${this.#content}</div>`;
  /** In the setup bar while a render runs. */
  bar = html2`<div class="renders-bar" role="status"></div>`;
  #act;
  #state = null;
  #song = "";
  #by = "reaction";
  #message = "";
  constructor(act) {
    this.#act = act;
  }
  /** The setup bar says how far a render is while it runs. */
  drawBar(job) {
    this.bar.textContent = job && isRunning2(job) ? progressLine(job) : "";
  }
  draw(state) {
    this.#state = state;
    const job = state.live.renderJob ?? null;
    morphChildren(this.#content, [
      row3("Thumbnails", [this.#thumbnails(job)]),
      row3("Audio gains", [this.#audio(state, job), ...this.#results(state, job)]),
      ...job ? [this.#progress(job)] : [],
      html2`<div class="renders__message" role="status">${this.#message}</div>`
    ]);
  }
  #thumbnails(job) {
    return html2`<div class="renders__line">
      <span class="renders__hint">Every scene's PVW picture anew.</span>
      <button class="renders__button" disabled=${isRunning2(job)} onclick=${() => void this.#start("thumbnails", { job: "thumbnails" })}>render…</button>
    </div>`;
  }
  #audio(state, job) {
    const songs = songChoices(state.music);
    if (!songs.some(({ file }) => file === this.#song)) this.#song = songs[0]?.file ?? "";
    if (!songs.length) return html2`<p class="renders__hint">No song in the music player.</p>`;
    const chosen = (event) => this.#song = event.target.value;
    return html2`<div>
      <div class="renders__line">
        <select class="renders__song" aria-label="song to hear" onchange=${chosen}>
          ${songs.map(({ file, label: label3 }) => html2`<option value=${file} selected=${file === this.#song}>${label3}</option>`)}
        </select>
        <button class="renders__button" disabled=${isRunning2(job)} onclick=${() => void this.#start("audioGains", { job: "audioGains", song: this.#song })}>measure…</button>
      </div>
      <p class="renders__hint">Each scene that hears sound gets 4 s from 40 % into the song.</p>
    </div>`;
  }
  #progress(job) {
    const failed2 = job.failed.map(({ scene, why }) => `${scene}: ${why}`).join("\n");
    return html2`<div class="renders__progress">
      <span title=${failed2}>${progressLine(job)}</span>
      ${isRunning2(job) ? html2`<button class="renders__button" onclick=${() => this.#act.stop()}>stop</button>` : null}
    </div>`;
  }
  #results(state, job) {
    const audio = job?.kind === "audioGains" ? job.audio : null;
    if (!audio || !job || isRunning2(job)) return [];
    const rows = gainRows(audio, state.show.scenes, this.#by);
    const changes2 = changedLooks(rows, state.show.scenes);
    const by = (value, label3) => html2`<button class=${`renders__by${this.#by === value ? " renders__by--on" : ""}`} aria-pressed=${this.#by === value} onclick=${() => this.#choose(value)}>${label3}</button>`;
    return [
      html2`<div class="renders__line">
        <span class="renders__hint">${audio.song}, ${audio.seconds} s from ${minutes(audio.start)}</span>
        <span class="renders__switch">${by("reaction", "by reaction")}${by("unrest", "by flicker")}</span>
      </div>`,
      table(rows),
      html2`<div class="renders__line">
        <span class="renders__hint">${changes2.length ? `${changes2.length} ${changes2.length === 1 ? "gain changes" : "gains change"}` : "Nothing to change."}</span>
        <button class="renders__button" disabled=${!changes2.length} onclick=${() => this.#act.apply(changes2)}>apply</button>
      </div>`
    ];
  }
  #choose(by) {
    this.#by = by;
    this.#redraw();
  }
  async #start(kind, request) {
    const state = this.#state;
    if (!state || !await confirmInterruption(this.element, startInterruption(kind, state.live.mes))) return;
    this.#message = await this.#act.start(request) ?? "";
    this.#redraw();
  }
  #redraw() {
    if (this.#state) this.draw(this.#state);
  }
};
function row3(label3, content) {
  return html2`<section class="renders__row"><h3 class="renders__label">${label3}</h3><div>${content}</div></section>`;
}
function table(rows) {
  const percent2 = (value) => value.toFixed(2);
  const gain2 = (value) => value.toFixed(2);
  return html2`<table class="renders__table">
    <thead><tr><th>Scene</th><th class="renders__number">Reaction %</th><th class="renders__number">Flicker %</th><th class="renders__number">Gain</th></tr></thead>
    <tbody>${rows.map((row6) => html2`<tr class=${row6.new !== null && row6.new !== row6.old ? "renders__changed" : ""}>
      <td>${row6.name}</td>
      <td class="renders__number">${percent2(row6.reaction)}</td>
      <td class="renders__number">${percent2(row6.unrest)}</td>
      <td class="renders__number">${row6.new === null ? "none" : `${gain2(row6.old)} → ${gain2(row6.new)}`}</td>
    </tr>`)}</tbody>
  </table>`;
}

// src/extensions/renders/renders.ts
var renders = {
  id: "renders",
  activate({ show: show2, window: window3, subscriptions }) {
    const view = new RendersView({
      start: async (request) => {
        const reply = await postJson("/api/renders", request).catch(() => ({ ok: false, error: "the switcher is not reachable" }));
        return reply.error ?? null;
      },
      stop: () => void postJson("/api/renders/stop", null).catch(() => null),
      apply: (changes2) => changes2.forEach(({ scene, look: look2 }) => saveLook(show2, scene, look2))
    });
    const draw = () => {
      view.drawBar(show2.state.live.renderJob ?? null);
      if (window3.screen === SHOW) view.draw(show2.state);
    };
    let said = "";
    const follow2 = () => {
      const now = JSON.stringify(show2.state.live.renderJob ?? null);
      if (now !== said) draw();
      said = now;
    };
    subscriptions.push(
      window3.addTo("show", view.element, 25),
      window3.addTo("setupbar", view.bar, 30),
      show2.onDidChange(["live"], follow2),
      show2.onDidChange(["music", "show"], draw),
      window3.onDidChangeScreen(draw)
    );
    draw();
  }
};

// src/extensions/routing/model/outputs/decklink.ts
var SIGNALS = {
  fill: "Fill (picture)",
  key: "Key (alpha as grey)",
  fillkey: "Fill + Key (2 connectors)",
  internal: "Card keys it over its input"
};
function parseDeckLink(text) {
  const [device, ...rest] = text.split(":");
  const spec = { device, mode: "1080p50", signal: "fill", psf: false };
  for (const part of rest) {
    if (SIGNALS[part]) spec.signal = part;
    else if (part === "psf") spec.psf = true;
    else if (part) spec.mode = part;
  }
  return spec;
}
function deckLinkText({ device, mode, signal, psf }) {
  return [device, mode, signal].join(":") + (psf ? ":psf" : "");
}
function modeRate(mode) {
  const parts = mode.match(/^\d+([ip])([\d.]+)$/);
  if (!parts) return null;
  const fieldsPerFrame = parts[1] === "i" ? 2 : 1;
  return Number(parts[2]) / fieldsPerFrame;
}
function connectorsOf({ signal }) {
  switch (signal) {
    case "fillkey":
      return [{ text: "SDI A: FILL", carries: "fill" }, { text: "SDI B: KEY", carries: "key" }];
    case "key":
      return [{ text: "SDI: KEY (alpha)", carries: "key" }];
    case "internal":
      return [{ text: "SDI: KEYED OVER INPUT", carries: "fill" }];
    default:
      return [{ text: "SDI: FILL", carries: "fill" }];
  }
}
function deckLinkNotes(route, { mes: mes2, frameRate: frameRate2 }) {
  const { mode, signal } = parseDeckLink(route.decklink ?? "");
  const notes = signalNotes(signal, route.feed).map((text) => ({ text, wrong: false }));
  const rate = modeRate(mode);
  const expected = ownFrameRate({ mes: mes2 }, route.me) ?? frameRate2;
  const follows2 = route.multiview ? "" : `, and ${route.me} with it`;
  if (rate !== null && rate !== expected) notes.push({ text: `runs at ${rate} fps${follows2}; the show is at ${expected}`, wrong: false });
  const me = mes2.find(({ name }) => name === route.me);
  if (me && !fitsHeight(mode, me.height ?? 0)) notes.push({ text: `${me.name} is ${me.width}×${me.height}: scaled to the mode, with black bars where it does not fill it`, wrong: false });
  return notes;
}
function signalNotes(signal, feed) {
  const hasBackground = feed === "program" || feed === "clean";
  if (signal !== "fill" && hasBackground) return ["a key signal carries the feed's alpha: with program / clean that is solid where the background is"];
  if (signal === "fill" && !hasBackground) return ["a key feed as fill only: the keys show on black (use Fill + Key for a keyer)"];
  return [];
}
function fitsHeight(mode, height) {
  return new RegExp(`^${height}[pi]`).test(mode);
}
function ownFrameRate({ mes: mes2 }, me) {
  return mes2.find(({ name }) => name === me)?.frameRate ?? null;
}

// src/extensions/routing/model/outputs/feeds.ts
var MOST_DSKS = 8;
function feedsOf(dsks2) {
  const dskFeeds = Array.from({ length: dsks2 }, (_, k) => ({
    id: `dsk${k + 1}`,
    label: `DSK ${k + 1}`,
    description: `DSK ${k + 1} alone, on transparent`,
    layers: [k % 2 ? "key2" : "key1"]
  }));
  return [
    { id: "program", label: "PROGRAM", description: "everything on air", layers: ["background", "key1", "key2"] },
    { id: "clean", label: "CLEAN", description: "without the DSKs", layers: ["background"] },
    ...dskFeeds,
    { id: "dsks", label: "DSKS", description: dsks2 === 2 ? "both DSKs, on transparent" : "all DSKs, on transparent", layers: ["key1", "key2"] }
  ];
}
function feedLabel(feed) {
  return feedsOf(MOST_DSKS).find(({ id }) => id === feed)?.label ?? feed;
}

// src/extensions/routing/model/outputs/output.ts
var MULTIVIEW = { me: "", feed: "program", multiview: true };
function sourceKey({ me, feed, multiview }) {
  return multiview ? "multiview" : `${me}/${feed}`;
}
function outputKey(route) {
  if (route.window) return `window:${route.window.id}`;
  if (route.decklink !== void 0) return `decklink:${route.decklink.split(":")[0]}`;
  return `syphon:${route.syphon}`;
}
function displayOf(window3) {
  return window3.display ?? 0;
}
function filledDisplay({ window: window3 }) {
  return window3?.fullScreen ? displayOf(window3) : null;
}
function asShown(route) {
  const isDimmed = !route.multiview && (route.trim ?? 1) < 1;
  return {
    ...route,
    name: route.name || void 0,
    multiview: route.multiview || void 0,
    ...onSurface(route),
    ftb: route.multiview ? true : route.ftb ?? true,
    trim: isDimmed ? route.trim : void 0,
    open: route.open !== false
  };
}
function onSurface({ multiview, surface, section }) {
  return multiview || surface === void 0 ? { surface: void 0, section: void 0 } : { surface, section };
}

// src/extensions/routing/model/outputs/names.ts
function titleOf(route, info) {
  const own = ownTitle(route, info);
  return route.name ? { icon: own.icon, name: route.name, what: `${own.name} · ${own.what}` } : own;
}
function ownTitle(route, info) {
  if (route.window) return { icon: route.window.fullScreen ? "HDMI" : "WIN", name: `Window ${route.window.id}`, what: placeOf2(route.window, info) };
  if (route.decklink !== void 0) {
    const { device } = parseDeckLink(route.decklink);
    return { icon: "SDI", name: `DeckLink ${device}`, what: info.devices.find(({ id }) => id === device)?.name ?? `device ${device} (not found now)` };
  }
  return { icon: "SY", name: `Syphon “${route.syphon}”`, what: "for other apps on this Mac" };
}
function placeOf2(window3, info) {
  const display = displayName(displayOf(window3), info);
  if (window3.fullScreen) return `full screen on ${display}`;
  return `windowed on ${display}${window3.keepAfloat ? ", kept afloat" : ""}`;
}
function displayName(display, info) {
  return info.displays[display] ?? `display ${display + 1} (not connected now)`;
}
function sourceName({ me, feed, multiview }, between2 = " ") {
  return multiview ? "Multiview" : `${me}${between2}${feedLabel(feed)}`;
}

// src/extensions/routing/model/mes/me-edits.ts
var USUAL_DSKS = 2;
var MOST_MES = 8;
var MOST_DSKS2 = 8;
var LONGEST_NAME = 24;
var SIZES = { least: 16, most: 8192 };
var RATES = { least: 1, most: 240 };
function currentMes(info) {
  return info.mes.map(({ name, size }) => {
    const configured = info.show?.mes.find((me) => me.name === name);
    return { was: name, name, width: size[0], height: size[1], dsks: configured?.dsks ?? null, frameRate: configured?.frameRate ?? null };
  });
}
function newMe(mes2) {
  return { was: null, name: `ME ${mes2.length + 1}`, width: 1920, height: 1080, dsks: null, frameRate: null };
}
function meChanges(was, edited, showRate) {
  const rate = ({ frameRate: frameRate2 }) => frameRate2 === null ? `the show's ${showRate} fps` : `${frameRate2} fps`;
  const keys4 = ({ dsks: dsks2 }) => `${dsks2 ?? USUAL_DSKS} DSKs`;
  const sides = [(me) => me.name, sizeOf, keys4, rate].map((words) => [words(was), words(edited)]);
  return sides.filter(([before, after]) => before !== after).map(([before, after]) => `${before} → ${after}`);
}
function sizeOf({ width, height }) {
  return `${width ?? "?"}×${height ?? "?"}`;
}
function meError(me, others2) {
  if (others2.length >= MOST_MES) return `at most ${MOST_MES} MEs`;
  if (!isName(me.name)) return `"${me.name}": an ME's name has 1 to ${LONGEST_NAME} characters`;
  if (others2.some(({ name }) => name === me.name)) return `two MEs are called ${me.name}`;
  if (!isWhole2(me.width, SIZES)) return `width is ${SIZES.least} to ${SIZES.most}`;
  if (!isWhole2(me.height, SIZES)) return `height is ${SIZES.least} to ${SIZES.most}`;
  if (!isWhole2(me.dsks ?? USUAL_DSKS, { least: 0, most: MOST_DSKS2 })) return `at most ${MOST_DSKS2} DSKs`;
  if (!isWithin(me.frameRate ?? RATES.least, RATES)) return `the frame rate is ${RATES.least} to ${RATES.most}`;
  return null;
}
function isName(name) {
  return name !== "" && [...name].length <= LONGEST_NAME && !["*", "internal"].includes(name);
}
function isWhole2(value, limits) {
  return value !== null && Number.isInteger(value) && isWithin(value, limits);
}
function isWithin(value, { least, most }) {
  return value >= least && value <= most;
}

// src/extensions/routing/model/plan/mes.ts
function findMe({ mes: mes2 }, name) {
  return mes2.find((me) => me.name === name);
}
function addMe(plan, me) {
  return { ...plan, mes: [...plan.mes, me] };
}
function changeMe(plan, name, changed) {
  const follow2 = (each) => each.me === name ? { ...each, me: changed.name } : each;
  const routes = plan.routes.map((route) => route.multiview ? route : follow2(route));
  return { ...plan, mes: plan.mes.map((me) => me.name === name ? changed : me), surfaces: plan.surfaces.map(follow2), routes };
}
function removeMe(plan, name) {
  const routes = plan.routes.filter((route) => route.multiview || route.me !== name);
  return { ...plan, mes: plan.mes.filter((me) => me.name !== name), surfaces: plan.surfaces.filter((surface) => surface.me !== name), routes };
}
function isSameMe(a, b) {
  return a.was === null ? b.was === null && a.name === b.name : a.was === b.was;
}
function onNamesOf(plan, other) {
  const nameThere = (name) => {
    const me = findMe(plan, name);
    return (me && other.mes.find((there) => isSameMe(me, there))?.name) ?? name;
  };
  const surfaces = plan.surfaces.map((surface) => ({ ...surface, me: nameThere(surface.me) }));
  return { ...plan, surfaces, routes: plan.routes.map((route) => route.multiview ? route : { ...route, me: nameThere(route.me) }) };
}
function isSizeWaiting(applied2, wanted, name) {
  const me = findMe(wanted, name);
  if (!me) return false;
  const now = applied2.mes.find((each) => isSameMe(each, me));
  return !now || now.width !== me.width || now.height !== me.height;
}

// src/extensions/routing/model/plan/plan.ts
function findOutput(plan, key) {
  return plan.routes.find((route) => outputKey(route) === key);
}
function addOutput(plan, route) {
  return { ...plan, routes: [...plan.routes, asShown(route)] };
}
function changeOutput(plan, key, change) {
  return { ...plan, routes: plan.routes.map((route) => outputKey(route) === key ? asShown({ ...route, ...change }) : route) };
}
function removeOutput(plan, key) {
  return { ...plan, routes: plan.routes.filter((route) => outputKey(route) !== key) };
}
function reorderOutputs(plan, keys4) {
  return { ...plan, routes: keys4.flatMap((key) => findOutput(plan, key) ?? []) };
}
function sameOrder(a, b) {
  const common = (plan, other) => plan.routes.map(outputKey).filter((key) => findOutput(other, key));
  return sameJson(common(a, b), common(b, a));
}
function sameRoute(a, b) {
  return sameJson(a, b);
}
function withFrameRate(plan, rate, info) {
  return { ...plan, frameRate: rate, routes: plan.routes.map((route) => ownFrameRate(plan, route.me) ? route : atRate(route, rate, info)) };
}
function atRate(route, rate, info) {
  if (route.decklink === void 0) return route;
  const spec = parseDeckLink(route.decklink);
  const size = spec.mode.match(/^(\d+p)[\d.]+$/)?.[1];
  const modes = info.devices.find(({ id }) => id === spec.device)?.modes ?? [];
  const mode = size && modes.find((each) => each === size + rate);
  return mode ? { ...route, decklink: deckLinkText({ ...spec, mode }) } : route;
}
function from({ me, feed, multiview }) {
  return { me, feed, multiview: multiview || void 0 };
}
function sourceOfNewWindow({ routes, mes: mes2 }) {
  const programs = mes2.map(({ name }) => ({ me: name, feed: "program" }));
  const isShown = (source) => routes.some((route) => route.window && sourceKey(route) === sourceKey(source));
  return [...programs, MULTIVIEW].find((source) => !isShown(source)) ?? programs[0] ?? MULTIVIEW;
}
function freeWindowId(plans) {
  const routes = plans.flatMap((plan) => plan.routes);
  let id = 1;
  while (routes.some(({ window: window3 }) => window3?.id === id)) id++;
  return id;
}
function freeDisplays(plans, info, key) {
  const others2 = plans.flatMap(({ routes }) => routes).filter((route) => route.open && outputKey(route) !== key);
  const taken = others2.map(filledDisplay);
  return info.displays.map((_, display) => display).filter((display) => !taken.includes(display));
}
function freeSyphonName(plans) {
  const routes = plans.flatMap((plan) => plan.routes);
  let name = "Laterna";
  for (let k = 2; routes.some(({ syphon }) => syphon === name); k++) name = `Laterna ${k}`;
  return name;
}

// src/extensions/routing/model/plan/surfaces.ts
function surfaceKey(id) {
  return `surface:${id}`;
}
function surfaceOfKey(key) {
  const id = /^surface:(\d+)$/.exec(key ?? "")?.[1];
  return id === void 0 ? null : Number(id);
}
function findSurface({ surfaces }, id) {
  return surfaces.find((surface) => surface.id === id);
}
function outputsOn({ routes }, id) {
  return routes.filter((route) => route.surface === id);
}
function freeSurfaceId(plans) {
  const ids = plans.flatMap(({ surfaces }) => surfaces.map(({ id }) => id));
  return Math.max(0, ...ids) + 1;
}
function freeSurfaceName({ surfaces }) {
  let k = surfaces.length + 1;
  while (surfaces.some(({ name }) => name === `Surface ${k}`)) k++;
  return `Surface ${k}`;
}
function addSurface(plan, surface) {
  return { ...plan, surfaces: [...plan.surfaces, surface] };
}
function changeSurface(plan, id, change) {
  const surfaces = plan.surfaces.map((surface) => surface.id === id ? { ...surface, ...change } : surface);
  return { ...plan, surfaces, routes: normalized(plan.routes, surfaces) };
}
function removeSurface(plan, id) {
  const routes = plan.routes.map((route) => route.surface === id ? { ...route, surface: void 0, section: void 0 } : route);
  return { ...plan, surfaces: plan.surfaces.filter((surface) => surface.id !== id), routes };
}
function putOnSurface(plan, key, id) {
  const surface = findSurface(plan, id);
  if (!surface) return plan;
  const on = (route) => {
    const section = route.surface !== void 0 && route.me === surface.me ? route.section : void 0;
    return { ...route, me: surface.me, feed: surface.feed, multiview: void 0, surface: id, section };
  };
  return { ...plan, routes: plan.routes.map((route) => outputKey(route) === key ? on(route) : route) };
}
function putOnSource(plan, key, { me, feed, multiview }) {
  const on = (route) => ({ ...route, me, feed, multiview: multiview || void 0, surface: void 0, section: void 0 });
  return { ...plan, routes: plan.routes.map((route) => outputKey(route) === key ? on(route) : route) };
}
function normalized(routes, surfaces) {
  return routes.map((route) => {
    const surface = route.multiview ? void 0 : findSurface({ surfaces }, route.surface);
    if (!surface) return route.surface === void 0 && route.section === void 0 ? route : { ...route, surface: void 0, section: void 0 };
    return route.me === surface.me && route.feed === surface.feed ? route : { ...route, me: surface.me, feed: surface.feed };
  });
}

// src/extensions/routing/model/plan/changes.ts
function changesOf(applied2, draft, info) {
  const frameRate2 = draft.frameRate === applied2.frameRate ? [] : [`show: ${applied2.frameRate} → ${draft.frameRate} fps`];
  const added = draft.mes.filter((me) => !applied2.mes.some((was) => isSameMe(was, me))).map((me) => `${me.name}: new, ${sizeOf(me)}`);
  const mes2 = applied2.mes.flatMap((was) => changesOfMe(was, draft, applied2.frameRate));
  const before = onNamesOf(applied2, draft);
  const surfaces = surfaceChanges(before, draft);
  const changed = draft.routes.flatMap((route) => outputChanges(findOutput(before, outputKey(route)), route, { info, before, draft }));
  const removed = applied2.routes.filter((route) => !findOutput(draft, outputKey(route))).map((route) => `${titleOf(route, info).name}: removed (stops sending)`);
  const order = sameOrder(applied2, draft) ? [] : ["outputs: other order"];
  return [...frameRate2, ...mes2, ...added, ...surfaces, ...changed, ...removed, ...order];
}
function changesOfMe(was, draft, showRate) {
  const me = draft.mes.find((each) => isSameMe(was, each));
  if (!me) return [`${was.name}: removed`];
  const changes2 = meChanges(was, me, showRate);
  return changes2.length ? [`${was.name}: ${changes2.join(", ")}`] : [];
}
function surfaceChanges(before, draft) {
  const title = (surface) => `Surface “${surface.name}”`;
  const changed = draft.surfaces.flatMap((surface) => {
    const was = findSurface(before, surface.id);
    if (!was) return [`${title(surface)}: new, on ${sourceName(surface)}`];
    const renamed = was.name === surface.name ? [] : [`${title(was)}: called “${surface.name}”`];
    const input = sourceName(was) === sourceName(surface) ? [] : [`${title(surface)}: ${sourceName(was)} → ${sourceName(surface)}`];
    return [...renamed, ...input];
  });
  const removed = before.surfaces.filter(({ id }) => !findSurface(draft, id)).map((surface) => `${title(surface)}: removed`);
  return [...changed, ...removed];
}
function outputChanges(was, route, words) {
  const { info } = words;
  const { name } = titleOf(route, info);
  const fed = (of2) => fedWith(of2, words);
  if (!was) return [`${name}: new, shows ${shows(route, words)}`];
  if (was.open !== route.open) return [`${name}: ${route.open ? `on, shows ${shows(route, words)}` : "off"}`];
  const renamed = was.name === route.name ? [] : [`${ownTitle(route, info).name}: ${route.name ? `called “${route.name}”` : "without a name"}`];
  if (sameRoute(plain2(was), plain2(route))) return renamed;
  const sides = [fed, (of2) => of2.window ? placeOf2(of2.window, info) : "", signalOf, sectionOf].map((side) => [side(was), side(route)]);
  const changes2 = sides.filter(([before, after]) => before !== after).map(([before, after]) => `${before} → ${after}`);
  return [...renamed, `${name}: ${changes2.join(", ") || "other settings"}`];
}
function plain2(route) {
  return { ...route, name: void 0, ...route.surface === void 0 ? {} : { me: "", feed: "program" } };
}
function shows(route, words) {
  return `${fedWith(route, words)}${route.window ? `, ${placeOf2(route.window, words.info)}` : ""}`;
}
function fedWith(route, { before, draft }) {
  const surface = findSurface(draft, route.surface) ?? findSurface(before, route.surface);
  const source = surface ? `surface “${surface.name}”` : sourceName(route);
  return `${source}${route.ftb ? "" : " (no FTB)"}`;
}
function sectionOf({ section }) {
  if (!section) return "the whole picture";
  const { x, y, width, height, angle } = section;
  return `${Math.round(width)}×${Math.round(height)} at ${Math.round(x)}, ${Math.round(y)}${angle ? `, ${angle}°` : ""}`;
}
function signalOf({ decklink }) {
  if (decklink === void 0) return "";
  const { mode, signal } = parseDeckLink(decklink);
  return `${mode} ${signal}`;
}

// src/extensions/routing/model/plan/drastic.ts
function livePart(applied2, wanted) {
  const routes = wanted.routes.flatMap((route) => {
    const was = findOutput(applied2, outputKey(route));
    const onMesNow = withMesNow(applied2, wanted, was, route);
    return onMesNow ? livePartOf(was, onMesNow) : [];
  });
  const isGoing = (route) => connector(route) !== null || goesWithItsMe(wanted, route);
  const stillUsed = applied2.routes.filter((route) => !findOutput(wanted, outputKey(route)) && isGoing(route));
  const live = stillUsed.reduce((sofar, route) => inItsPlace(applied2, sofar, route), routes);
  const surfaces = liveSurfaces(applied2, wanted, live);
  return { mes: applied2.mes, surfaces, routes: normalized(live, surfaces), frameRate: applied2.frameRate };
}
function liveSurfaces(applied2, wanted, routes) {
  const now = wanted.surfaces.flatMap((surface) => {
    const me = findMe(wanted, surface.me);
    const was = findSurface(applied2, surface.id);
    if (me?.was === null) return was ?? [];
    const asked2 = { ...surface, me: me?.was ?? surface.me };
    const movesCards = was && was.me !== asked2.me && applied2.routes.some((route) => route.surface === was.id && connector(route) !== null);
    return [movesCards ? { ...asked2, me: was.me, feed: was.feed } : asked2];
  });
  const stillUsed = applied2.surfaces.filter(({ id }) => !findSurface({ surfaces: now }, id) && routes.some((route) => route.surface === id));
  return [...now, ...stillUsed];
}
function inItsPlace({ routes: before }, routes, route) {
  const earlier = before.slice(0, before.indexOf(route)).map(outputKey);
  const place4 = routes.findLastIndex((each) => earlier.includes(outputKey(each))) + 1;
  return [...routes.slice(0, place4), route, ...routes.slice(place4)];
}
function startsAlone(applied2, wanted) {
  const isSameOtherwise = wanted.frameRate === applied2.frameRate && sameJson(connectors(applied2), connectors(onNamesOf(wanted, applied2)));
  const moves = wanted.routes.some((route) => movesFullScreen(findOutput(applied2, outputKey(route)), route));
  return isSameOtherwise && !moves ? oneChanged(applied2.mes, wanted.mes) : null;
}
function oneChanged(now, wanted) {
  const names = (mes2) => mes2.map(({ was }) => was);
  const changed = now.filter((me, k) => !sameJson(me, wanted[k]));
  return sameJson(names(now), names(wanted)) && changed.length === 1 ? changed[0].name : null;
}
function withMesNow(applied2, wanted, was, route) {
  if (route.multiview) return route;
  const me = findMe(wanted, route.me);
  if (me && me.was === null) return was ? { ...route, me: was.me, feed: was.feed, multiview: was.multiview, surface: was.surface, section: was.section } : null;
  const section = isSizeWaiting(applied2, wanted, route.me) ? was?.section : route.section;
  return { ...route, me: me?.was ?? route.me, section };
}
function goesWithItsMe({ mes: mes2 }, { me, multiview }) {
  return !multiview && !mes2.some(({ was }) => was === me);
}
function livePartOf(was, route) {
  if (connector(route) !== (was ? connector(was) : null)) return was ? [{ ...route, ...isMoved(was, route) ? sending(was) : {}, decklink: was.decklink, open: was.open }] : [];
  return [was && movesFullScreen(was, route) ? { ...route, window: { ...route.window, display: was.window.display } } : route];
}
function connector(route) {
  return route.open && route.decklink !== void 0 ? `${route.decklink} ${sender(route)}` : null;
}
function sender({ me, multiview }) {
  return multiview ? "(multiview)" : me;
}
function isMoved(was, route) {
  return !!was.open && sender(was) !== sender(route);
}
function sending({ me, feed, multiview, surface, section }) {
  return { me, feed, multiview, surface, section };
}
function connectors({ routes }) {
  return routes.flatMap((route) => connector(route) ?? []).sort();
}
function movesFullScreen(was, route) {
  const [from2, to] = [was ? filledDisplay(was) : null, filledDisplay(route)];
  return !!was?.open && !!route.open && from2 !== null && to !== null && from2 !== to;
}

// src/extensions/routing/model/mes/interruption.ts
function applyInterruption(situation, wanted) {
  const { info, applied: applied2, onAir } = situation;
  const changes2 = changesOf(livePart(applied2, wanted), wanted, info).map((change) => `${change}.`);
  if (!info.saves) return { question: "Apply this while the show runs?", effects: [...changes2, "The outputs that change are black for a moment."], onAir, confirm: "apply" };
  const me = startsAlone(applied2, wanted);
  if (me !== null) return meInterruption(situation, me, changes2);
  return {
    question: "Apply this and start the show again?",
    effects: [
      ...changes2,
      "Everything is closed in order and opened anew: every output of every ME is black for some seconds, and this page waits for it.",
      "Program and preview come back, all DSKs start off.",
      "If the show does not start so, it goes back to how it is now. An output that does not open stays black (OUTPUT DOWN)."
    ],
    onAir,
    confirm: "apply and restart"
  };
}
function offAirInterruption({ info, applied: applied2, onAir }, wanted) {
  const next = livePart(applied2, wanted);
  const stops = (route) => {
    const then = findOutput(next, outputKey(route));
    return !then?.open || filledDisplay(route) !== null && filledDisplay(then) === null;
  };
  const lost = applied2.routes.filter((route) => route.open && onAir.includes(route.me) && stops(route));
  if (!lost.length) return null;
  const names = list(lost.map((route) => titleOf(route, info).name));
  return {
    question: `Take ${names} off air?`,
    effects: lost.map((route) => `${titleOf(route, info).name} (${titleOf(route, info).what}) no longer shows ${sourceName(route)}.`),
    onAir: onAir.filter((me) => lost.some((route) => route.me === me)),
    confirm: "take it off air"
  };
}
function meInterruption(situation, name, changes2) {
  const others2 = situation.applied.mes.map((me) => me.name).filter((other) => other !== name);
  return {
    question: `Restart ${name} with the new settings?`,
    effects: [
      ...changes2,
      `${name} stops and starts again: ${blackOutputs(situation, name)}. Program and preview come back, its DSKs start off.`,
      ...others2.length ? [`${list(others2)}: not touched.`] : []
    ],
    onAir: situation.onAir.filter((me) => me === name),
    confirm: `restart ${name}`
  };
}
function blackOutputs({ info, applied: applied2 }, me) {
  const outputs = applied2.routes.filter((route) => route.me === me && route.open).map((route) => titleOf(route, info).name);
  return outputs.length ? `black for a moment on ${outputs.join(", ")}` : "it has no output that is on";
}
function list(names) {
  return names.length < 2 ? names.join() : `${names.slice(0, -1).join(", ")} and ${names.at(-1)}`;
}

// src/extensions/routing/model/mes/on-air.ts
function onAirMes(mes2, { routes }) {
  const hasPicture = (me) => (me.program !== null || me.dsks.some(({ onAir }) => onAir)) && !me.fadeToBlack?.on;
  return mes2.filter((me) => hasPicture(me) && routes.some((route) => route.me === me.name && route.open)).map(({ name }) => name);
}

// src/extensions/routing/dialogs/me-settings.ts
var SIZES2 = [
  [1920, 1080],
  [3840, 2160],
  [1280, 720],
  [1080, 1920]
];
var MeSettings = class {
  #model;
  constructor(model) {
    this.#model = model;
  }
  /** For the ME called `name`; null: for a new one. */
  open(host, name) {
    const { mes: mes2 } = this.#model.draft;
    const now = mes2.find((me) => me.name === name) ?? newMe(mes2);
    const others2 = mes2.filter((me) => me !== now);
    const error = html2`<div class="dialog__error"></div>`;
    const save = (event) => {
      event.preventDefault();
      const edited = editedMe(form.elements, now);
      const wrong = meError(edited, others2);
      if (wrong !== null) return void (error.textContent = wrong);
      dialog.close();
      if (name === null) this.#model.addMe(edited);
      else this.#model.changeMe(name, edited);
    };
    const removeIt = () => {
      dialog.close();
      this.#model.removeMe(now.name);
    };
    const remove = html2`<button type="button" class="dialog__button me-settings__remove" onclick=${removeIt}>remove ME</button>`;
    const form = html2`<form onsubmit=${save}>
      <h3 class="dialog__title">${name === null ? "New ME" : `Settings of ${name}`}</h3>
      ${this.#fields(now)}
      ${error}
      <div class="dialog__buttons me-settings__buttons">
        ${name !== null && others2.length ? remove : null}
        <button type="button" class="dialog__button" onclick=${() => dialog.close()}>cancel</button>
        <button type="submit" class="dialog__button dialog__button--go">save</button>
      </div>
    </form>`;
    const dialog = openDialog(host, form, "me-settings");
  }
  #fields(now) {
    const number2 = (name, value, placeholder = null) => html2`<input class="me-settings__input" name=${name} type="number" step="any" inputmode="decimal" placeholder=${placeholder} value=${value ?? ""}>`;
    const field = (label3, input) => html2`<label class="me-settings__field">${label3}${input}</label>`;
    const setSize = (event, [width, height]) => {
      const { elements } = event.currentTarget.form;
      elements.width.value = String(width);
      elements.height.value = String(height);
    };
    return [
      field("Name", html2`<input class="me-settings__input" name="name" maxlength="24" value=${now.name}>`),
      field("Width", number2("width", now.width)),
      field("Height", number2("height", now.height)),
      html2`<div class="me-settings__sizes">${SIZES2.map((size) => html2`<button type="button" class="me-settings__size" onclick=${(event) => setSize(event, size)}>${size[0]}×${size[1]}</button>`)}</div>`,
      field("DSKs", number2("dsks", now.dsks ?? USUAL_DSKS)),
      field("Frames per second", number2("frameRate", now.frameRate, `show: ${this.#model.draft.frameRate}`))
    ];
  }
};
function editedMe(inputs, now) {
  const dsks2 = numberOf(inputs.dsks);
  return {
    was: now.was,
    name: inputs.name.value.trim(),
    width: numberOf(inputs.width),
    height: numberOf(inputs.height),
    // (what the field showed for an ME without it: still without it)
    dsks: now.dsks === null && dsks2 === USUAL_DSKS ? null : dsks2,
    frameRate: numberOf(inputs.frameRate)
  };
}
function numberOf(input) {
  return input.value === "" ? null : Number(input.value);
}

// src/extensions/routing/dialogs/crucial-changes.ts
var LOOK_MS = 700;
var LONGEST_START_MS = 6e4;
var CrucialChanges = class {
  #model;
  #show;
  #host;
  #screen;
  /** `host`: where the dialogs are put; `screen`: the one shown now; the page opens on it again when a restart loads it anew. */
  constructor(model, show2, { host, screen }) {
    this.#model = model;
    this.#show = show2;
    this.#host = host;
    this.#screen = screen;
  }
  /** What waits is applied, and the show or an ME starts again for it. */
  async apply() {
    const situation = this.#situation();
    const { draft } = this.#model;
    if (!situation || !await confirmInterruption(this.#host, applyInterruption(situation, draft))) return;
    const { restarts } = await this.#model.apply();
    if (!restarts) return;
    await this.#waitForStart(situation.info.run);
    const { startNote } = this.#show.state.show;
    if (startNote) this.#model.say(startNote);
  }
  async remove(key) {
    if (await this.#mayBecome(removeOutput(this.#model.draft, key))) this.#model.remove(key);
  }
  async switch(key, open2) {
    if (await this.#mayBecome(changeOutput(this.#model.draft, key, { open: open2 }))) this.#model.switch(key, open2);
  }
  /** The window with `key` is like this from now on. */
  async changeWindow(key, window3) {
    if (await this.#mayBecome(changeOutput(this.#model.draft, key, { window: window3 }))) this.#model.change(key, { window: window3 });
    else this.#model.redraw();
  }
  /** Back to before the last change. */
  async undo() {
    const { undoPlan } = this.#model;
    if (undoPlan && await this.#mayBecome(undoPlan)) this.#model.undo();
  }
  /** The settings of the ME called `name`, or of a new one (null). They wait for Apply. */
  openMeSettings(name) {
    new MeSettings(this.#model).open(this.#host, name);
  }
  /** Closes what is open; it counts as cancelled. */
  close() {
    for (const dialog of this.#host.querySelectorAll("dialog")) dialog.close();
  }
  /** Asks when that takes something off air. */
  async #mayBecome(next) {
    const situation = this.#situation();
    if (!situation) return false;
    const interruption = offAirInterruption(situation, next);
    return !interruption || confirmInterruption(this.#host, interruption);
  }
  #situation() {
    const { info, applied: applied2 } = this.#model;
    return info && { info, applied: applied2, onAir: onAirMes(this.#show.state.live.mes, applied2) };
  }
  /** Until the show is there with another run than `run`; then the page goes on with that one. */
  async #waitForStart(run) {
    const address = location.pathname + location.search;
    history.replaceState(null, "", `${address}#${this.#screen()}`);
    const since = Date.now();
    const isAnother = async () => {
      const now = await getJson("/api/outputs").catch(() => null);
      return now !== null && now.run !== run;
    };
    while (!await isAnother()) {
      this.#model.say(Date.now() - since < LONGEST_START_MS ? "the switcher starts again…" : "the switcher does not come back: look at the computer");
      await new Promise((done) => setTimeout(done, LOOK_MS));
    }
    history.replaceState(null, "", address);
    await this.#model.load();
    this.#model.say("started again");
  }
};

// src/extensions/routing/model/plan/applied.ts
function appliedPlan(info) {
  return { mes: currentMes(info), surfaces: info.surfaces, routes: info.routes.map(asShown), frameRate: info.frameRate };
}
function asApplied(plan) {
  return { ...plan, mes: plan.mes.map((me) => ({ ...me, was: me.name })) };
}
function followShow(plan, before, now) {
  const [old, shown3] = [onNamesOf(before, plan), onNamesOf(now, plan)];
  const kept3 = shown3.routes.flatMap((route) => {
    const was = findOutput(old, outputKey(route));
    const planned = findOutput(plan, outputKey(route));
    if (planned) return [followRoute(planned, was, route)];
    return was || !(route.multiview || findMe(plan, route.me)) ? [] : [route];
  });
  const isNew = (route) => !findOutput(before, outputKey(route)) && !findOutput(now, outputKey(route));
  const surfaces = followSurfaces(plan, old, shown3);
  return {
    mes: plan.mes,
    surfaces,
    routes: normalized([...kept3, ...plan.routes.filter(isNew)], surfaces),
    frameRate: plan.frameRate === before.frameRate ? now.frameRate : plan.frameRate
  };
}
function followSurfaces(plan, before, now) {
  const kept3 = now.surfaces.flatMap((surface) => {
    const [was, planned] = [findSurface(before, surface.id), findSurface(plan, surface.id)];
    if (planned) return [was ? followed(planned, was, surface) : planned];
    return was || !findMe(plan, surface.me) ? [] : [surface];
  });
  const isNew = ({ id }) => !findSurface(before, id) && !findSurface(now, id);
  return [...kept3, ...plan.surfaces.filter(isNew)];
}
function followRoute(planned, was, now) {
  return was ? followed(planned, was, now) : planned;
}
function followed(planned, was, now) {
  const settings3 = Object.keys({ ...was, ...planned });
  const changed = settings3.filter((setting) => !sameJson(planned[setting], was[setting]));
  return { ...now, ...Object.fromEntries(changed.map((setting) => [setting, planned[setting]])) };
}

// src/extensions/routing/model/adjustment-sender.ts
var EVERY_MS = 150;
var AdjustmentSender = class {
  #send;
  #sentAt = -Infinity;
  #timer;
  constructor(send) {
    this.#send = send;
  }
  soon() {
    clearTimeout(this.#timer);
    const wait = EVERY_MS - (Date.now() - this.#sentAt);
    if (wait <= 0) this.now();
    else this.#timer = setTimeout(() => this.now(), wait);
  }
  now() {
    clearTimeout(this.#timer);
    this.#sentAt = Date.now();
    this.#send();
  }
};

// src/extensions/routing/model/routing-model.ts
var NOTHING = { mes: [], surfaces: [], routes: [], frameRate: 0 };
var MOST_STEPS = 50;
var RETRY_MS2 = 1500;
var NOT_REACHABLE = "switcher not reachable";
var LOADED_AGAIN = "changed on another device: loaded again";
var RoutingModel = class {
  #server;
  #changed = new EventEmitter();
  #adjustments = new AdjustmentSender(() => void this.#sendAdjustments());
  #info = null;
  #applied = NOTHING;
  #draft = NOTHING;
  #undo = [];
  #selected = null;
  #said = "";
  /** the last change was an undo: what it says */
  #undone = null;
  #retrying = false;
  /** the edits up to which the show has said yes: a refusal goes back to them */
  #accepted = { draft: NOTHING, undo: [] };
  #sending = null;
  /** changes sent so far: an answer from before the last one is old */
  #sends = 0;
  /** the output whose brightness or section is dragged: the drag is one step to undo */
  #dragged = null;
  /** what is dragged waits for `apply`: a section on a surface whose new size waits */
  #dragWaits = false;
  /** which routing `applied` is, as the show counts them: a change edited from an older one is refused */
  #revision;
  constructor(server) {
    this.#server = server;
  }
  onDidChange = this.#changed.event;
  /** What the show said last; null until it answered. */
  get info() {
    return this.#info;
  }
  get applied() {
    return this.#applied;
  }
  get draft() {
    return this.#draft;
  }
  get isSending() {
    return this.#sending !== null;
  }
  get isRetrying() {
    return this.#retrying;
  }
  /** The output or surface (its key, `surfaceKey`) that the next source tapped goes to. */
  get selected() {
    return this.#selected;
  }
  get undoSteps() {
    return this.#undo.length;
  }
  /** The routing that undo goes back to. */
  get undoPlan() {
    return this.#undo.at(-1)?.plan ?? null;
  }
  /** What waits for `apply`, in words. */
  get waiting() {
    return this.#info ? changesOf(livePart(this.#applied, this.#draft), this.#draft, this.#info) : [];
  }
  /** What to do next, what was said, or what the last change was. */
  get message() {
    if (this.#said || !this.#info) return this.#said;
    const selected = findOutput(this.#draft, this.#selected);
    if (selected) return `now tap a feed or a surface for ${titleOf(selected, this.#info).name}`;
    const surface = findSurface(this.#draft, surfaceOfKey(this.#selected));
    if (surface) return `now tap the feed for “${surface.name}”`;
    const last = this.#undo.at(-1);
    if (last) return this.waiting.length ? "" : last.what;
    return this.#info.saves ? "" : "no show.json: changes last until the switcher quits";
  }
  /** Says `text` until the next edit. */
  say(text) {
    if (text === this.#said) return;
    this.#said = text;
    this.#changed.fire();
  }
  /** Draws again what someone typed or chose, but that is not to be. */
  redraw() {
    this.#changed.fire();
  }
  /** Takes the routing from the show (again), and forgets what could be undone. */
  async load() {
    await this.#nothingOnItsWay();
    const sends = this.#sends;
    const now = await this.#server.load().catch(() => null);
    if (!now) return this.say(NOT_REACHABLE);
    if (this.#isOld(sends)) return this.load();
    this.#info = now;
    this.#revision = now.revision;
    this.#applied = this.#draft = appliedPlan(now);
    this.#undo = [];
    this.#acceptAll();
    this.#selected = null;
    this.#said = "";
    this.#changed.fire();
  }
  /** Looks at what changes by itself: outputs that are down, windows opened at the computer, another device's changes, displays,
   *  devices. */
  async refresh() {
    if (!this.#info) return this.load();
    if (this.#sending || this.#dragged !== null) return;
    const sends = this.#sends;
    const now = await this.#server.load().catch(() => null);
    if (!now || this.#isOld(sends)) return;
    if (now.run !== this.#info.run) return this.load();
    const isSame2 = sameJson(now, this.#info);
    this.#info = now;
    this.#follow(appliedPlan(now));
    this.#revision = now.revision;
    if (!isSame2) this.#changed.fire();
  }
  /** Why an output is down; undefined: it is not. */
  errorOf(key) {
    return this.#info?.down.find(({ output }) => outputKey(output) === key)?.error;
  }
  async retry() {
    this.#retrying = true;
    this.say("trying…");
    const answer = await this.#server.retry().catch(() => ({ ok: false, error: NOT_REACHABLE }));
    if (answer.ok) await new Promise((done) => setTimeout(done, RETRY_MS2));
    this.#retrying = false;
    this.#said = answer.ok ? "" : `not tried: ${answer.error}`;
    this.#changed.fire();
    await this.refresh();
  }
  /** Chooses the output or surface (`surfaceKey`) that the next source goes to; the chosen one again: none. */
  toggleSelected(key) {
    this.#edit(this.#draft, this.#selected === key ? null : key);
  }
  /** The chosen output shows `source`, off any surface; or the chosen surface takes it in, with all its outputs. */
  routeTo(source) {
    const surface = findSurface(this.#draft, surfaceOfKey(this.#selected));
    if (surface && !source.multiview) return this.#edit(changeSurface(this.#draft, surface.id, { me: source.me, feed: source.feed }));
    if (surface) return this.say("a surface shows an ME's feed");
    const output = findOutput(this.#draft, this.#selected);
    if (!output) return this.say("first tap “route” at an output or a surface, then the feed");
    this.#edit(putOnSource(this.#draft, outputKey(output), from(source)));
  }
  /** The chosen output goes onto the surface. */
  routeToSurface(id) {
    const output = findOutput(this.#draft, this.#selected);
    if (output) this.#edit(putOnSurface(this.#draft, outputKey(output), id));
  }
  /** A new surface, on `input` at once. */
  addSurface(input) {
    const id = freeSurfaceId([this.#applied, this.#draft]);
    this.#edit(addSurface(this.#draft, { id, name: freeSurfaceName(this.#draft), ...input }));
  }
  renameSurface(id, name) {
    const surface = findSurface(this.#draft, id);
    if (surface && name && name !== surface.name) this.#edit(changeSurface(this.#draft, id, { name }));
    else this.redraw();
  }
  /** Its outputs stay on its feed, and show all of the picture. */
  removeSurface(id) {
    this.#edit(removeSurface(this.#draft, id));
  }
  /** A new output: on, fading with FTB, and chosen. */
  add(sink, source) {
    const route = { ...sink, ...from(source), ftb: true, open: true };
    this.#edit(addOutput(this.#draft, route), outputKey(route));
  }
  /** A new window, on this display. */
  addWindow(window3, source) {
    this.add({ window: { id: freeWindowId([this.#applied, this.#draft]), ...window3 } }, source);
  }
  remove(key) {
    this.#edit(removeOutput(this.#draft, key));
  }
  /** The outputs in the order of `keys`: all there are. */
  reorder(keys4) {
    this.#edit(reorderOutputs(this.#draft, keys4), this.#selected);
  }
  /** On or off; its settings stay. */
  switch(key, open2) {
    this.#edit(changeOutput(this.#draft, key, { open: open2 }));
  }
  change(key, settings3) {
    this.#edit(changeOutput(this.#draft, key, settings3), this.#selected);
  }
  /** These outputs show these sections of their ME's picture (null: all of it): one change. */
  setSections(sections) {
    this.#edit(withSections(this.#draft, sections));
  }
  addMe(me) {
    this.#edit(addMe(this.#draft, me));
  }
  /** The ME called `name` has these settings. */
  changeMe(name, me) {
    this.#edit(changeMe(this.#draft, name, me));
  }
  /** Its outputs go with it. */
  removeMe(name) {
    this.#edit(removeMe(this.#draft, name));
  }
  setFrameRate(rate) {
    if (this.#info) this.#edit(withFrameRate(this.#draft, rate, this.#info));
  }
  /** Back to the routing before the last change. */
  undo() {
    const step = this.#undo.at(-1);
    if (!step) return;
    this.#undo = this.#undo.slice(0, -1);
    this.#draft = step.plan;
    this.#selected = null;
    this.#said = this.#undone = `undone: ${step.what}`;
    this.#sendChanges();
    this.#changed.fire();
  }
  /** What waits is applied, as one: the show starts again for it (the answer says so), or one ME. */
  async apply() {
    await this.#nothingOnItsWay();
    const next = this.#draft;
    const hasOtherMes = !sameJson(next.mes, this.#applied.mes);
    const work = this.#deliver({ ...this.#request(next), restart: true });
    this.#sending = work.then(() => {
    });
    const answer = await work;
    this.#sending = null;
    this.#sends++;
    if (answer.stale) return this.#loadAgain(answer);
    if (answer.ok || answer.partly) {
      this.#revision = answer.revision ?? this.#revision;
      this.#applied = asApplied(next);
      if (this.#draft === next) this.#draft = this.#applied;
      this.#acceptAll();
      if (hasOtherMes && !answer.restarts) await this.load();
    }
    this.#said = answer.ok ? "applied" : `${answer.partly ? "applied in part" : "not applied"}: ${answer.error}`;
    this.#changed.fire();
    return answer;
  }
  /** What waits is not wanted any more. */
  discard() {
    this.#edit(livePart(this.#applied, this.#draft));
  }
  /** What this output showed before the last change (undo goes back to it), if that is something else. */
  before(route) {
    const was = this.undoPlan && findOutput(this.undoPlan, outputKey(route));
    if (!was?.open) return null;
    return !route.open || was.me !== route.me || was.feed !== route.feed || was.surface !== route.surface ? was : null;
  }
  /** An output's brightness or section while it is dragged, in effect at once; a section only when its
   *  surface does not wait for another size. */
  adjust(key, change) {
    const route = findOutput(this.#draft, key);
    const isFirst = this.#dragged !== key;
    if (isFirst && route && this.#info) this.#remember({ plan: this.#draft, what: `${titleOf(route, this.#info).name}: ${"section" in change ? "section" : "brightness"}` });
    this.#dragged = key;
    this.#draft = changeOutput(this.#draft, key, change);
    this.#dragWaits = "section" in change && !!route && isSizeWaiting(this.#applied, this.#draft, route.me);
    if (!this.#dragWaits) {
      this.#applied = changeOutput(this.#applied, key, change);
      this.#adjustments.soon();
    }
    if (isFirst || "section" in change) this.#changed.fire();
  }
  /** Let go: the next drag is another step to undo. */
  endAdjust() {
    this.#dragged = null;
    this.#acceptAll();
    if (!this.#dragWaits) this.#adjustments.now();
  }
  /** Until no change is on its way (one that ends may send the next). */
  async #nothingOnItsWay() {
    while (this.#sending) await this.#sending;
  }
  /** Whether something was sent since there were `sends`, or is on its way. */
  #isOld(sends) {
    return this.#sending !== null || sends !== this.#sends;
  }
  #edit(draft, selected = null) {
    const changes2 = this.#info ? changesOf(this.#draft, draft, this.#info) : [];
    if (changes2.length) this.#remember({ plan: this.#draft, what: changes2.join(" · ") });
    this.#draft = draft;
    this.#selected = selected;
    this.#said = "";
    this.#undone = null;
    this.#sendChanges();
    this.#changed.fire();
  }
  #sendChanges() {
    if (this.#sending || !this.#info) return;
    const next = livePart(this.#applied, this.#draft);
    const changes2 = changesOf(this.#applied, next, this.#info);
    if (changes2.length) this.#sending = this.#send(next, changes2.join(" · "));
    else this.#acceptAll();
  }
  async #send(next, what) {
    const edits2 = { draft: this.#draft, undo: this.#undo };
    const answer = await this.#deliver(this.#request(next));
    if (answer.stale) return void this.#loadAgain(answer);
    if (answer.ok || answer.partly) {
      this.#revision = answer.revision ?? this.#revision;
      this.#applied = next;
      this.#accepted = edits2;
      this.#sayDone(what, answer);
    } else {
      this.#draft = this.#accepted.draft;
      this.#undo = this.#accepted.undo;
      this.#selected = null;
      this.#said = `not changed: ${answer.error}`;
    }
    this.#sending = null;
    this.#sends++;
    this.#sendChanges();
    this.#changed.fire();
  }
  /** Another device changed the routing since: what is edited here is dropped, the show's is taken. */
  async #loadAgain(answer) {
    this.#sending = null;
    this.#sends++;
    await this.load();
    this.say(LOADED_AGAIN);
    return answer;
  }
  #sayDone(what, answer) {
    if (!answer.ok) this.#said = `${what} · in part: ${answer.error}`;
    else if (this.#selected === null) this.#said = this.#undone ?? what;
  }
  #acceptAll() {
    this.#accepted = { draft: this.#draft, undo: this.#undo };
  }
  /** The show went to `now` by itself: what is edited here, and what undo goes back to, goes along. */
  #follow(now) {
    const before = this.#applied;
    if (sameJson(before, now)) return;
    this.#draft = followShow(this.#draft, before, now);
    this.#undo = this.#undo.map((step) => ({ ...step, plan: followShow(step.plan, before, now) }));
    this.#applied = now;
    this.#acceptAll();
  }
  async #sendAdjustments() {
    this.#sends++;
    const answer = await this.#deliver({ routes: [...this.#applied.routes], adjust: true });
    if (!answer.ok) this.say(`not applied: ${answer.error}`);
  }
  #request({ routes, surfaces, frameRate: frameRate2, mes: mes2 }) {
    const isSameRate = frameRate2 === this.#applied.frameRate;
    const revision = this.#revision === void 0 ? {} : { revision: this.#revision };
    return { routes: [...routes], surfaces: [...surfaces], ...isSameRate ? {} : { frameRate: frameRate2 }, ...sameJson(mes2, this.#applied.mes) ? {} : { mes: [...mes2] }, ...revision };
  }
  #deliver(request) {
    return this.#server.send(request).catch(() => ({ ok: false, error: NOT_REACHABLE }));
  }
  #remember(step) {
    this.#undo = [...this.#undo, step].slice(-MOST_STEPS);
  }
};
function withSections(plan, sections) {
  return [...sections].reduce((sofar, [key, section]) => changeOutput(sofar, key, { section: section ?? void 0 }), plan);
}

// src/extensions/routing/sources/source-color.ts
function sourceColor({ mes: mes2 }, { me, multiview }) {
  if (multiview) return "var(--light)";
  const index = Math.max(0, mes2.findIndex(({ name }) => name === me));
  return `var(--me${index % 4})`;
}

// src/extensions/routing/surfaces/geometry/section.ts
var CORNERS = [
  { right: false, bottom: false },
  { right: true, bottom: false },
  { right: true, bottom: true },
  { right: false, bottom: true }
];
var SMALLEST = 16;
function turned({ x, y }, degrees) {
  const angle = degrees * Math.PI / 180;
  const [sin, cos] = [Math.sin(angle), Math.cos(angle)];
  return { x: x * cos - y * sin, y: x * sin + y * cos };
}
function cornerAt(section, { right, bottom }) {
  const way = turned({ x: (right ? 1 : -1) * section.width / 2, y: (bottom ? 1 : -1) * section.height / 2 }, section.angle);
  return { x: section.x + way.x, y: section.y + way.y };
}
function boxAround(section) {
  const corners = CORNERS.map((corner) => cornerAt(section, corner));
  const [xs, ys] = [corners.map(({ x }) => x), corners.map(({ y }) => y)];
  return { left: Math.min(...xs), right: Math.max(...xs), top: Math.min(...ys), bottom: Math.max(...ys) };
}
function wholeFor(surface, display) {
  const scale2 = Math.max(surface.width / display.width, surface.height / display.height);
  return { x: surface.width / 2, y: surface.height / 2, width: display.width * scale2, height: display.height * scale2, angle: 0 };
}
function movedTo2(section, { x, y }, surface) {
  return { ...section, x: Math.min(Math.max(x, 0), surface.width), y: Math.min(Math.max(y, 0), surface.height) };
}
function resizedTo(section, corner, point) {
  const opposite = cornerAt(section, { right: !corner.right, bottom: !corner.bottom });
  const way = turned({ x: point.x - opposite.x, y: point.y - opposite.y }, -section.angle);
  const [toRight, toBottom] = [corner.right ? way.x : -way.x, corner.bottom ? way.y : -way.y];
  const smallest = SMALLEST / Math.min(section.width, section.height);
  const scale2 = Math.max(toRight / section.width, toBottom / section.height, smallest);
  const [width, height] = [section.width * scale2, section.height * scale2];
  const toCentre = turned({ x: (corner.right ? 1 : -1) * width / 2, y: (corner.bottom ? 1 : -1) * height / 2 }, section.angle);
  return { ...section, x: opposite.x + toCentre.x, y: opposite.y + toCentre.y, width, height };
}
function turnedTo(section, degrees) {
  return { ...section, angle: (degrees % 360 + 360) % 360 };
}
function angleTowards(section, point) {
  return Math.atan2(point.x - section.x, section.y - point.y) * 180 / Math.PI;
}
function rounded({ x, y, width, height, angle }) {
  const degrees = Math.round(angle * 10) / 10;
  return { x: Math.round(x * 2) / 2, y: Math.round(y * 2) / 2, width: Math.round(width), height: Math.round(height), angle: degrees === 360 ? 0 : degrees };
}
function pixelsPerPixel(section, display) {
  return Math.max(section.width / display.width, section.height / display.height);
}

// src/extensions/routing/surfaces/sections-of.ts
var COLORS = ["#ffb020", "#c58bff", "#35d6e8", "#ff8fc7", "#c6e34d", "#ff8a3d"];
function sectionsOf(plan, info, surface) {
  const size = pictureOf(plan, surface);
  return outputsOn(plan, surface).map((route, k) => {
    const display = displaySize(route, info, size);
    const { name } = titleOf(route, info);
    return {
      key: outputKey(route),
      name: route.open === false ? `${name} (off)` : name,
      color: COLORS[k % COLORS.length],
      section: route.section ?? wholeFor(size, display),
      hasSection: !!route.section,
      display
    };
  });
}
function outputColor(plan, route) {
  if (route.surface === void 0) return null;
  const k = outputsOn(plan, route.surface).findIndex((each) => outputKey(each) === outputKey(route));
  return COLORS[Math.max(0, k) % COLORS.length];
}
function pictureOf(plan, surface) {
  const { width, height } = findMe(plan, findSurface(plan, surface)?.me ?? "") ?? {};
  return { width: width ?? 1920, height: height ?? 1080 };
}
function displaySize(route, info, picture2) {
  const open2 = info.sizes.find(({ output }) => outputKey(output) === outputKey(route));
  if (open2) return { width: open2.size[0], height: open2.size[1] };
  if (route.decklink !== void 0) return sizeOfMode(parseDeckLink(route.decklink).mode);
  if (route.syphon !== void 0) return route.section ? { width: route.section.width, height: route.section.height } : picture2;
  return { width: 1920, height: 1080 };
}
function sizeOfMode(mode) {
  const height = Number(/^\d+/.exec(mode)?.[0] ?? 1080);
  return { width: Math.round(height * 16 / 9), height };
}

// src/extensions/routing/output-card/decklink-menus.ts
function deckLinkMenus(model, info, { key, spec }) {
  const known = info.devices.find(({ id }) => id === spec.device)?.modes ?? [];
  const modes = known.length ? known : [spec.mode];
  const change = (changed) => model.change(key, { decklink: deckLinkText({ ...spec, ...changed }) });
  return [
    menu(modes.map((mode) => [mode, mode]), spec.mode, (mode) => change({ mode })),
    menu(Object.entries(SIGNALS), spec.signal, (signal) => change({ signal }))
  ];
}
function menu(choices, chosen, choose) {
  return html2`<select class="routing__select output-card__menu" onchange=${(event) => choose(event.target.value)}>
    ${choices.map(([value, label3]) => html2`<option value=${value} selected=${value === chosen}>${label3}</option>`)}
  </select>`;
}

// src/extensions/routing/gesture.ts
var Gesture = class {
  #end;
  #isOn = false;
  /** `end`: once per gesture, however it ends. */
  constructor(end) {
    this.#end = end;
  }
  get isOn() {
    return this.#isOn;
  }
  /** It adjusts something: from now on it ends with the page left as well. */
  began() {
    if (this.#isOn) return;
    this.#isOn = true;
    window.addEventListener("blur", this.ended);
    document.addEventListener("visibilitychange", this.ended);
  }
  /** Let go, or the page left; nothing when it did not begin. */
  ended = () => {
    if (!this.#isOn) return;
    this.#isOn = false;
    window.removeEventListener("blur", this.ended);
    document.removeEventListener("visibilitychange", this.ended);
    this.#end();
  };
};

// src/extensions/routing/output-card/trim-control.ts
var FULL = 0.995;
function trimControl(model, route) {
  const key = outputKey(route);
  const trim = route.trim ?? 1;
  const gesture = new Gesture(() => model.endAdjust());
  const drag = (event) => {
    const slider2 = event.currentTarget;
    const brightness2 = Number(slider2.value);
    fillTrack(slider2);
    slider2.nextElementSibling.textContent = shown(brightness2);
    slider2.parentElement.classList.toggle("trim--low", brightness2 < FULL);
    gesture.began();
    model.adjust(key, { trim: brightness2 });
  };
  const slider = html2`<input class="trim__slider" type="range" min="0" max="1" step="0.01" value=${trim} oninput=${drag} onchange=${gesture.ended} onpointercancel=${gesture.ended}>`;
  fillTrack(slider);
  return html2`<label class=${classes("trim", trim < FULL && "trim--low")}>brightness${slider}<b class="trim__value">${shown(trim)}</b></label>`;
}
function shown(brightness2) {
  return `${Math.round(brightness2 * 100)}%`;
}

// src/extensions/routing/output-card/window-menus.ts
var FULL_SCREEN = "full";
var WINDOWED = "windowed";
function windowMenus({ model, changes: changes2 }, info, route) {
  const window3 = route.window;
  const key = outputKey(route);
  const free = freeDisplays([model.applied, model.draft], info, key);
  const change = (changed) => void changes2.changeWindow(key, { ...window3, ...changed });
  const setFullScreen = (fullScreen) => {
    const now = displayOf(window3);
    change({ fullScreen, display: !fullScreen || free.includes(now) ? window3.display : free[0] });
  };
  const mode = html2`<select class="routing__select output-card__menu" onchange=${(event) => setFullScreen(valueOf(event) === FULL_SCREEN)}>
    <option value=${FULL_SCREEN} selected=${window3.fullScreen} disabled=${!window3.fullScreen && !free.length}>Full screen</option>
    <option value=${WINDOWED} selected=${!window3.fullScreen}>Windowed</option>
  </select>`;
  return [displayMenu(info, { window: window3, free, choose: (display) => change({ display }) }), mode, ...window3.fullScreen ? [] : [afloatBox(window3, change)]];
}
function displayMenu(info, { window: window3, free, choose }) {
  const now = displayOf(window3);
  const possible = window3.fullScreen ? free : info.displays.map((_, display) => display);
  const displays = possible.includes(now) ? possible : [...possible, now];
  return html2`<select class="routing__select output-card__menu" onchange=${(event) => choose(Number(valueOf(event)))}>
    ${displays.map((display) => html2`<option value=${display} selected=${display === now}>${displayName(display, info)}</option>`)}
  </select>`;
}
function afloatBox(window3, change) {
  const set = (event) => change({ keepAfloat: event.target.checked });
  return html2`<label class="output-card__option" title="above all other windows"><input class="output-card__checkbox" type="checkbox" checked=${window3.keepAfloat} onchange=${set}>Keep afloat</label>`;
}
function valueOf(event) {
  return event.target.value;
}

// src/extensions/routing/output-card/output-card.ts
var notOnTheCard = (event) => event.stopPropagation();
function outputCard(context, { info, route, order }) {
  const { model } = context;
  const key = outputKey(route);
  const was = findOutput(model.applied, key);
  const down = model.errorOf(key);
  const look2 = classes(
    "output-card",
    model.selected === key && "output-card--chosen",
    !route.open && "output-card--off",
    isChanged(was, route) && "output-card--changed",
    down && "output-card--down",
    order.dragged === key && "output-card--dragged"
  );
  const color = outputColor(model.draft, route) ?? sourceColor(model.draft, route);
  return html2`<div class=${look2} style=${{ "--source-color": color }} data-output=${key} onclick=${() => model.toggleSelected(key)}>
    <span class="output-card__grip" title="Drag: order" onpointerdown=${(event) => order.drag(event, key)} onclick=${notOnTheCard}>≡</span>
    ${head(context, info, route)}
    ${down ? downBox(model, down) : null}
    <div class="output-card__settings" onclick=${notOnTheCard}>${settings2(context, info, route)}</div>
    ${route.multiview ? null : fading(model, route)}
    ${route.decklink === void 0 ? null : deckLinkFacts(model, route)}
  </div>`;
}
function head({ model, changes: changes2, testImage }, info, route) {
  const key = outputKey(route);
  const { icon, what } = titleOf(route, info);
  const rename = (name2) => model.change(key, { name: name2 || void 0 });
  const name = nameField(route.name ?? "", ownTitle(route, info).name, rename);
  name.classList.add("output-card__name");
  name.title = "what you call it: here and in its test image";
  const act = (does) => (event) => {
    event.stopPropagation();
    does();
  };
  const identify = (event) => {
    event.preventDefault();
    testImage.hold(key);
  };
  const noMenu = (event) => event.preventDefault();
  const canSwitch = !route.window || info.windowMode === "windows";
  const canIdentify = findOutput(model.applied, key)?.open && !model.errorOf(key);
  const noFade = route.ftb ? "" : " · no FTB";
  return html2`<div class="output-card__row">
    <div class="output-card__icon">${icon}</div>
    <div class="output-card__title"><span onclick=${notOnTheCard}>${name}</span><small class="output-card__what">${what}</small></div>
    <span class="output-card__source"><span class="output-card__dot"></span>${shownBy(model, route)}${noFade}</span>
    <button class="output-card__button" onclick=${act(() => model.toggleSelected(key))}>${model.selected === key ? "tap a feed…" : "route"}</button>
    <button class="output-card__button output-card__button--identify" title=${IDENTIFY_HINT} disabled=${!canIdentify}
      onpointerdown=${identify} onclick=${notOnTheCard} oncontextmenu=${noMenu}>IDENTIFY</button>
    <button class="output-card__button output-card__button--remove" onclick=${act(() => void changes2.remove(key))}>✕ remove</button>
    ${canSwitch ? switchButton(!!route.open, act(() => void changes2.switch(key, !route.open))) : null}
  </div>`;
}
function isChanged(was, route) {
  return !was || !sameRoute(was, route);
}
function shownBy({ draft }, route) {
  const surface = findSurface(draft, route.surface);
  return surface ? `surface “${surface.name}”` : sourceName(route, " · ");
}
var IDENTIFY_HINT = "hold: this output shows a test image with its name, connection, size and frame rate; while all outputs show theirs, it flashes";
function switchButton(isOn2, toggle2) {
  return html2`<button class=${classes("output-card__switch", isOn2 && "output-card__switch--on")} title=${isOn2 ? "switch it off; its settings stay" : "switch it on"} onclick=${toggle2}>${isOn2 ? "ON" : "OFF"}</button>`;
}
function downBox(model, error) {
  const retry = (event) => {
    event.stopPropagation();
    void model.retry();
  };
  return html2`<div class="output-card__down">
    <span class="output-card__error">OUTPUT DOWN: ${error} · tried again every few seconds</span>
    <button class="output-card__retry" title="an ME's DeckLink outputs restart together: black for about a second" disabled=${model.isRetrying} onclick=${retry}>try now</button>
  </div>`;
}
function settings2(context, info, route) {
  if (route.decklink !== void 0) return deckLinkMenus(context.model, info, { key: outputKey(route), spec: parseDeckLink(route.decklink) });
  return route.window && info.windowMode === "windows" ? windowMenus(context, info, route) : [];
}
function fading(model, route) {
  const setFtb = (event) => model.change(outputKey(route), { ftb: event.target.checked });
  return html2`<div class="output-card__settings output-card__settings--fading" onclick=${notOnTheCard}>
    <label class="output-card__option"><input class="output-card__checkbox" type="checkbox" checked=${!!route.ftb} onchange=${setFtb}>fades with FTB</label>
    ${trimControl(model, route)}
  </div>`;
}
function deckLinkFacts(model, route) {
  const connectors2 = connectorsOf(parseDeckLink(route.decklink)).map(({ text, carries }) => html2`<span class=${`output-card__connector output-card__connector--${carries}`}>${text}</span>`);
  const notes = deckLinkNotes(route, model.draft).map(({ text, wrong }) => html2`<div class=${classes("output-card__note", wrong && "output-card__note--wrong")}>${text}</div>`);
  return [html2`<div class="output-card__connectors">${connectors2}</div>`, ...notes];
}

// src/extensions/routing/sources/sources.ts
function meCard2({ model, changes: changes2 }, me) {
  return html2`<div class="source-card" style=${{ "--source-color": sourceColor(model.draft, { me: me.name }) }}>
    <div class="source-card__head">
      <div><span class="source-card__name">${me.name}</span><span class="source-card__size">${sizeOf(me)}</span></div>
      ${model.info?.show ? html2`<button class="source-card__settings" onclick=${() => changes2.openMeSettings(me.name)}>settings</button>` : null}
    </div>
    <div class="source-card__feeds">${feedsOf(me.dsks ?? USUAL_DSKS).map((feed) => feedButton(model, { me: me.name, feed: feed.id }, feed))}</div>
  </div>`;
}
function multiviewCard(model, error) {
  const label3 = { label: "MULTIVIEW", description: "every ME's program and preview", layers: null };
  return html2`<div class="source-card source-card--multiview"><div class="source-card__feeds source-card__feeds--alone">${feedButton(model, MULTIVIEW, label3)}</div>
    ${error ? html2`<div class="source-card__error">cannot be drawn: ${error}</div>` : null}
  </div>`;
}
function feedButton(model, source, { label: label3, description, layers }) {
  const isUsed = model.draft.routes.some((route) => route.open && sourceKey(route) === sourceKey(source));
  const isTarget = findOutput(model.draft, model.selected) !== void 0 || surfaceOfKey(model.selected) !== null && !source.multiview;
  return html2`<button class=${classes("feed", isUsed && "feed--used", isTarget && "feed--target")} data-source=${sourceKey(source)} onclick=${() => model.routeTo(source)}>
    <div><b class="feed__label">${label3}</b><br><small class="feed__description">${description}</small></div>
    ${layers ? layersPicture(layers) : MULTIVIEW_PICTURE()}
  </button>`;
}
function layersPicture(layers) {
  const isTransparent = !layers.includes("background");
  return html2`<div class=${classes("feed__picture", isTransparent && "feed__picture--transparent")}>${layers.map((layer) => html2`<i class=${`feed__layer feed__layer--${layer}`}></i>`)}</div>`;
}
var MULTIVIEW_PICTURE = () => html2`<div class="feed__picture feed__picture--tiles">${[1, 2, 3, 4].map(() => html2`<i class="feed__tile"></i>`)}</div>`;

// src/extensions/routing/surfaces/surface-card/surface-card.ts
var notOnTheCard2 = (event) => event.stopPropagation();
function surfaceCard(context, surface) {
  const { model } = context;
  const isChosen = model.selected === surfaceKey(surface.id);
  const isTarget = !!findOutput(model.draft, model.selected);
  const isOpen = context.isOpen(surface.id) || isChosen;
  const look2 = classes(
    "surface-card",
    !isOpen && "surface-card--small",
    isChosen && "surface-card--chosen",
    isTarget && "surface-card--target",
    isChanged2(context, surface) && "surface-card--changed"
  );
  const count2 = outputsOn(model.draft, surface.id).length;
  const outputs = count2 === 1 ? "1 output" : `${count2} outputs`;
  const style = { "--source-color": sourceColor(model.draft, surface) };
  const tapped = () => isTarget ? model.routeToSurface(surface.id) : context.toggleOpen(surface.id);
  if (!isOpen) {
    return html2`<div class=${look2} style=${style} data-surface=${surface.id} title="Open" onclick=${tapped}>
      <b class="surface-card__label">${surface.name || "Surface"}</b>
      <span class="surface-card__small-facts"><span class="surface-card__dot"></span>${sourceName(surface, " · ")} · ${outputs}</span>
    </div>`;
  }
  return html2`<div class=${look2} style=${style} data-surface=${surface.id} onclick=${tapped}>${openCard(context, surface, { isChosen, outputs })}</div>`;
}
function isChanged2({ model }, surface) {
  const was = findSurface(model.applied, surface.id);
  return !was || was.name !== surface.name || was.me !== surface.me || was.feed !== surface.feed;
}
function openCard(context, surface, { isChosen, outputs }) {
  const { model } = context;
  const act = (does) => (event) => {
    event.stopPropagation();
    does();
  };
  const name = nameField(surface.name, "Surface", (text) => model.renameSurface(surface.id, text));
  name.classList.add("surface-card__name");
  const { width, height } = pictureOf(model.draft, surface.id);
  return [
    html2`<div class="surface-card__row">
      <span class="surface-card__title" onclick=${notOnTheCard2}>${name}</span>
      <span class="surface-card__source"><span class="surface-card__dot"></span>${sourceName(surface, " · ")}</span>
    </div>`,
    picture(context, surface),
    html2`<div class="surface-card__facts">ME ${width}×${height} · ${outputs}</div>`,
    html2`<div class="surface-card__row">
      <button class="surface-card__button" onclick=${act(() => context.arrange(surface.id))}>arrange</button>
      <button class=${classes("surface-card__button", isChosen && "surface-card__button--on")} onclick=${act(() => model.toggleSelected(surfaceKey(surface.id)))}>${isChosen ? "tap a feed…" : "route"}</button>
      <button class="surface-card__button surface-card__button--remove" onclick=${act(() => model.removeSurface(surface.id))}>✕ remove</button>
    </div>`
  ];
}
function picture({ model, programPicture: programPicture2 }, surface) {
  const { width, height } = pictureOf(model.draft, surface.id);
  const sections = model.info ? sectionsOf(model.draft, model.info, surface.id) : [];
  const thumbnail2 = programPicture2(surface.me);
  const outlines = sections.map(({ section, color }) => {
    const points = CORNERS.map((corner) => cornerAt(section, corner)).map(({ x, y }) => `${x.toFixed(1)},${y.toFixed(1)}`).join(" ");
    return svg2`<polygon class="surface-card__section" points=${points} stroke=${color} fill=${color} vector-effect="non-scaling-stroke" />`;
  });
  return svg2`<svg class="surface-card__picture" viewBox=${`0 0 ${width} ${height}`} preserveAspectRatio="xMidYMid meet">
    <rect class="surface-card__ground" width=${width} height=${height} />
    ${thumbnail2 ? svg2`<image class="surface-card__thumbnail" href=${thumbnail2} width=${width} height=${height} preserveAspectRatio="xMidYMid slice" />` : null}
    ${outlines}
  </svg>`;
}

// src/extensions/routing/board/add-buttons.ts
var USUAL_MODE = "1080p50";
function addButtons({ model, openWizard }, info) {
  const buttons2 = [...deckLinkButtons(model, info), ...windowButtons(model, info)];
  const program = firstProgram(model.draft);
  if (info.syphon) buttons2.push(addButton("+ Syphon", null, () => model.add({ syphon: freeSyphonName([model.applied, model.draft]) }, program)));
  if (info.setup) buttons2.push(addButton("DeckLink setup…", "step by step: which connector is which, format, fill + key", openWizard));
  if (!info.devices.length) buttons2.push(html2`<span class="board__note">no DeckLink devices found (driver installed? card connected?)</span>`);
  return buttons2;
}
function deckLinkButtons(model, info) {
  const used = model.draft.routes.flatMap(({ decklink }) => decklink === void 0 ? [] : [parseDeckLink(decklink).device]);
  const mode = ({ modes }) => modes.find((each) => each === USUAL_MODE) ?? modes[0] ?? USUAL_MODE;
  return info.devices.filter(({ id }) => !used.includes(id)).map((device) => addButton(`+ DeckLink ${device.id}: ${device.name}`, null, () => model.add({ decklink: `${device.id}:${mode(device)}:fill` }, firstProgram(model.draft))));
}
function windowButtons(model, info) {
  if (info.windowMode === "headless") return [];
  const source = sourceOfNewWindow(model.draft);
  const hint = `shows ${sourceName(source)} (another feed: route it)`;
  const windowed = { fullScreen: false, keepAfloat: !!source.multiview };
  const fill2 = (display) => addButton(`+ Full screen: ${displayName(display, info)}`, hint, () => model.addWindow({ display, fullScreen: true, keepAfloat: false }, source));
  return [addButton("+ Window", hint, () => model.addWindow(windowed, source)), ...freeDisplays([model.applied, model.draft], info).map(fill2)];
}
function firstProgram({ mes: mes2 }) {
  return { me: mes2[0]?.name ?? "", feed: "program" };
}
function addButton(label3, hint, add2) {
  return html2`<button class="board__add-button" title=${hint} onclick=${add2}>${label3}</button>`;
}

// src/extensions/routing/board/output-order.ts
var OutputOrder = class {
  #model;
  #cards;
  #redraw;
  /** The outputs' keys while one is dragged. */
  #keys = null;
  dragged = null;
  /** `cards`: what holds the cards (`data-output`: an output's key). */
  constructor(model, cards, redraw) {
    this.#model = model;
    this.#cards = cards;
    this.#redraw = redraw;
  }
  /** The outputs in the order they are seen in now. */
  of(routes) {
    const keys4 = this.#keys;
    if (!keys4) return routes;
    return [...routes].sort((a, b) => keys4.indexOf(outputKey(a)) - keys4.indexOf(outputKey(b)));
  }
  drag(down, key) {
    if (down.button !== 0) return;
    down.preventDefault();
    const others2 = this.#model.draft.routes.map(outputKey).filter((each) => each !== key);
    followPointer(down, this.#cards, {
      move: ({ clientY }) => {
        const place4 = this.#placeAt(clientY, key);
        this.dragged = key;
        this.#keys = [...others2.slice(0, place4), key, ...others2.slice(place4)];
        this.#redraw();
      },
      done: ({ isKept }) => {
        const keys4 = this.#keys;
        this.#keys = this.dragged = null;
        if (keys4 && isKept) this.#model.reorder(keys4);
        this.#redraw();
      }
    });
  }
  /** How many of the other cards are above `y` with their middle. (They are not equally high: with their edges the two would change
   *  places again and again.) */
  #placeAt(y, key) {
    const cards = [...this.#cards.querySelectorAll("[data-output]")];
    return cards.filter((card) => {
      const { top, height } = card.getBoundingClientRect();
      return card.dataset.output !== key && top + height / 2 < y;
    }).length;
  }
};

// src/extensions/routing/board/wires.ts
var AT_CARD = 24;
var Wires = class {
  #board;
  #model;
  #svg = svg2`<svg class="board__wires"></svg>`;
  #resized;
  constructor(board, model) {
    this.#board = board;
    this.#model = model;
    board.prepend(this.#svg);
    this.#resized = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(() => this.#draw());
    this.#resized?.observe(board);
  }
  drawSoon() {
    requestAnimationFrame(() => this.#draw());
  }
  dispose() {
    this.#resized?.disconnect();
  }
  #draw() {
    if (!this.#board.offsetWidth) return;
    const old = [];
    const now = [];
    for (const card of this.#board.querySelectorAll("[data-surface]")) now.push(...this.#surfaceWire(card));
    for (const card of this.#board.querySelectorAll("[data-output]")) {
      const route = findOutput(this.#model.draft, card.dataset.output);
      if (!route) continue;
      const before = this.#model.before(route);
      if (before) old.push(...this.#wire(this.#from(before), card, OLD));
      if (route.open) now.push(...this.#wire(this.#from(route), card, this.#look(card, route)));
    }
    this.#svg.replaceChildren(...old, ...now);
  }
  /** From the surface's feed. */
  #surfaceWire(card) {
    const { draft } = this.#model;
    const surface = findSurface(draft, Number(card.dataset.surface));
    if (!surface) return [];
    const color = sourceColor(draft, surface);
    return this.#wire(this.#board.querySelector(`[data-source="${CSS.escape(sourceKey(surface))}"]`), card, { color, width: 2.5, dashes: null, opacity: null });
  }
  /** Where the route's wire comes from: its surface's card, else its feed. */
  #from(route) {
    if (route.surface !== void 0) return this.#board.querySelector(`[data-surface="${route.surface}"]`);
    return this.#board.querySelector(`[data-source="${CSS.escape(sourceKey(route))}"]`);
  }
  #look(card, route) {
    const color = outputColor(this.#model.draft, route) ?? getComputedStyle(card).getPropertyValue("--source-color");
    return { color, width: this.#model.selected === card.dataset.output ? 4 : 2.5, dashes: route.ftb ? null : "6 5", opacity: null };
  }
  /** A curve, and a dot where it ends. */
  #wire(source, card, { color, width, dashes, opacity }) {
    if (!source) return [];
    const board = this.#board.getBoundingClientRect();
    const from2 = source.getBoundingClientRect();
    const to = card.getBoundingClientRect();
    const [x1, y1] = [from2.right - board.left, from2.top + from2.height / 2 - board.top];
    const [x2, y2] = [to.left - board.left, to.top + AT_CARD - board.top];
    const bend = Math.max(30, (x2 - x1) / 2);
    return [
      svg2`<path d=${`M${x1},${y1} C${x1 + bend},${y1} ${x2 - bend},${y2} ${x2},${y2}`} fill="none" stroke=${color} stroke-width=${width} opacity=${opacity} stroke-dasharray=${dashes} />`,
      svg2`<circle cx=${x2} cy=${y2} r="4" fill=${color} />`
    ];
  }
};
var OLD = { color: "#777", width: 2, dashes: "3 5", opacity: 0.6 };

// src/extensions/routing/board/board.ts
var Board = class {
  #context;
  /** the surface whose card is open */
  #open = null;
  #sources = html2`<div class="board__column"></div>`;
  #surfaces = html2`<div class="board__column"></div>`;
  #outputs = html2`<div class="board__outputs"></div>`;
  #add = html2`<div class="board__add"></div>`;
  #order;
  #wires;
  element;
  constructor(context) {
    this.#context = {
      ...context,
      isOpen: (surface) => this.#open === surface,
      toggleOpen: (surface) => {
        this.#open = this.#open === surface ? null : surface;
        this.draw();
      }
    };
    this.#order = new OutputOrder(context.model, this.#outputs, () => this.draw());
    const board = html2`<div class="board">
      ${this.#sources}
      ${this.#surfaces}
      <div class="board__column">${this.#outputs}${this.#add}</div>
    </div>`;
    this.#wires = new Wires(board, context.model);
    this.element = html2`<div class="routing__scroller">${board}</div>`;
  }
  draw() {
    const { info, draft } = this.#context.model;
    this.element.classList.toggle("routing__scroller--empty", !info);
    if (!info) return;
    morphChildren(this.#sources, this.#sourceCards(info));
    morphChildren(this.#surfaces, this.#surfaceCards());
    morphChildren(this.#outputs, this.#order.of(draft.routes).map((route) => outputCard(this.#context, { info, route, order: this.#order })));
    morphChildren(this.#add, addButtons(this.#context, info));
    this.#wires.drawSoon();
  }
  dispose() {
    this.#wires.dispose();
  }
  #sourceCards(info) {
    const cards = [multiviewCard(this.#context.model, info.multiviewError), ...this.#context.model.draft.mes.map((me) => meCard2(this.#context, me))];
    if (info.show) cards.push(html2`<button class="board__add-me" onclick=${() => this.#context.changes.openMeSettings(null)}>+ ME</button>`);
    return cards;
  }
  /** The surfaces, and one more: on the first ME's program at once (a surface always has a feed). */
  #surfaceCards() {
    const { model } = this.#context;
    const first = model.draft.mes[0]?.name;
    const add2 = () => first !== void 0 && model.addSurface({ me: first, feed: "program" });
    return [
      ...model.draft.surfaces.map((surface) => surfaceCard(this.#context, surface)),
      html2`<button class="board__add-surface" title="one feed, several displays" onclick=${add2}>+ Surface</button>`
    ];
  }
};

// src/extensions/routing/surfaces/geometry/arrange.ts
function sideBySide(outputs, size) {
  const width = outputs.reduce((sum, { display }) => sum + display.width, 0);
  const height = Math.max(...outputs.map(({ display }) => display.height));
  const scale2 = Math.min(1, size.width / width, size.height / height);
  const sections = /* @__PURE__ */ new Map();
  let left = (size.width - width * scale2) / 2;
  for (const { key, display } of outputs) {
    const [w, h] = [display.width * scale2, display.height * scale2];
    sections.set(key, { x: Math.round(left + w / 2), y: Math.round(size.height / 2), width: Math.round(w), height: Math.round(h), angle: 0 });
    left += w;
  }
  return sections;
}

// src/extensions/routing/surfaces/inspector.ts
var Inspector = class {
  #options;
  element = html2`<aside class="inspector"></aside>`;
  constructor(options) {
    this.#options = options;
  }
  draw(shown3) {
    morphChildren(this.element, shown3 ? this.#contents(shown3) : [html2`<p class="inspector__note">Tap an output on the surface.</p>`]);
  }
  #contents({ key, name, section, display, hasSection }) {
    const set = (next) => this.#options.onSet(key, rounded(next));
    const aspect = display.width / display.height;
    const scale2 = pixelsPerPixel(section, display);
    return [
      html2`<h2 class="inspector__name">${name}</h2>`,
      html2`<p class="inspector__note">${display.width} × ${display.height} pixels</p>`,
      html2`<div class="inspector__numbers">
        ${number("X", section.x, (x) => set({ ...section, x }))}
        ${number("Y", section.y, (y) => set({ ...section, y }))}
        ${number("W", section.width, (width) => set({ ...section, width, height: width / aspect }), 16)}
        ${number("H", section.height, (height) => set({ ...section, height, width: height * aspect }), 16)}
        ${number("°", section.angle, (angle) => set(turnedTo(section, angle)))}
      </div>`,
      html2`<div class="inspector__buttons">
        <button class="inspector__button" onclick=${() => set(turnedTo(section, section.angle - 90))}>↺ 90°</button>
        <button class="inspector__button" onclick=${() => set(turnedTo(section, section.angle + 90))}>↻ 90°</button>
        <button class="inspector__button" onclick=${() => set({ ...section, ...display })}>1:1 pixels</button>
        <button class="inspector__button" disabled=${!hasSection} onclick=${() => this.#options.onSet(key, null)}>Whole picture</button>
      </div>`,
      html2`<p class=${classes("inspector__note", scale2 < 0.99 && "inspector__note--warning")}>${sharpness(scale2)}</p>`
    ];
  }
};
function number(label3, value, set, min) {
  const change = (event) => {
    const input = event.currentTarget;
    const typed = input.valueAsNumber;
    if (Number.isFinite(typed) && (min === void 0 || typed >= min)) set(typed);
    else input.value = String(value);
  };
  return html2`<label class="inspector__number"><span class="inspector__label">${label3}</span><input class="field inspector__input" type="number" step="any" value=${value} onchange=${change}></label>`;
}
function sharpness(scale2) {
  if (scale2 < 0.99) return `Enlarged to ${Math.round(100 / scale2)} %: a little soft.`;
  if (scale2 > 1.01) return `Made smaller, to ${Math.round(100 / scale2)} %.`;
  return "Pixel for pixel.";
}

// src/extensions/routing/surfaces/output-list.ts
function outputList(outputs, chosen, onChoose) {
  return html2`<div class="output-list">${outputs.map(({ key, name, color }) => {
    const isChosen = key === chosen;
    return html2`<button class=${classes("output-list__output", isChosen && "output-list__output--chosen")} style=${{ "--color": color }} aria-pressed=${String(isChosen)} onclick=${() => onChoose(key)}>${name}</button>`;
  })}</div>`;
}

// src/extensions/routing/surfaces/program-picture.ts
function programPicture(show2, plan, me) {
  const { show: setup, live } = show2.state;
  const now = findMe(plan, me)?.was ?? me;
  const scene = live.mes.find(({ name }) => name === now)?.program?.scene;
  return setup.scenes.find(({ id }) => id === scene)?.thumbnail ?? null;
}

// src/extensions/routing/surfaces/geometry/snap.ts
var NEAR_DEGREES = 3;
function linesOf(surface, others2) {
  const boxes = others2.map(boxAround);
  return {
    x: [0, surface.width / 2, surface.width, ...boxes.flatMap(({ left, right }) => [left, right])],
    y: [0, surface.height / 2, surface.height, ...boxes.flatMap(({ top, bottom }) => [top, bottom])]
  };
}
function snapMoved(section, lines2, { surface, near }) {
  const { left, right, top, bottom } = boxAround(section);
  const x = nearest([left, section.x, right], lines2.x, near);
  const y = nearest([top, section.y, bottom], lines2.y, near);
  const to = movedTo2(section, { x: section.x + (x?.by ?? 0), y: section.y + (y?.by ?? 0) }, surface);
  return { to, on: { x: x ? [x.line] : [], y: y ? [y.line] : [] } };
}
function snapPoint(point, lines2, near) {
  const x = nearest([point.x], lines2.x, near);
  const y = nearest([point.y], lines2.y, near);
  if (x && (!y || Math.abs(x.by) <= Math.abs(y.by))) return { to: { ...point, x: x.line }, on: { x: [x.line], y: [] } };
  if (y) return { to: { ...point, y: y.line }, on: { x: [], y: [y.line] } };
  return { to: point, on: { x: [], y: [] } };
}
function snapAngle(degrees) {
  const eighth = Math.round(degrees / 45) * 45;
  return Math.abs(degrees - eighth) <= NEAR_DEGREES ? eighth : degrees;
}
function nearest(places, lines2, near) {
  let best = null;
  for (const line of lines2) {
    for (const place4 of places) {
      const by = line - place4;
      if (Math.abs(by) <= near && (!best || Math.abs(by) < Math.abs(best.by))) best = { line, by };
    }
  }
  return best;
}

// src/extensions/routing/surfaces/surface-view/section-box.ts
var SectionBox = class {
  #name = html2`<b class="section-box__name"></b>`;
  element;
  constructor({ key, onGrab, onKey, onKeyUp }) {
    const corners = CORNERS.map((corner) => {
      const place4 = `${corner.bottom ? "bottom" : "top"}-${corner.right ? "right" : "left"}`;
      return html2`<i class=${classes("section-box__corner", `section-box__corner--${place4}`)} onpointerdown=${(event) => onGrab(event, corner)}></i>`;
    });
    this.element = html2`<div class="section-box" data-output=${key} role="group" onpointerdown=${(event) => onGrab(event, "all")} onkeydown=${onKey} onkeyup=${onKeyUp}>
      ${this.#name}<i class="section-box__turn" title="turn it" onpointerdown=${(event) => onGrab(event, "turn")}></i>${corners}
    </div>`;
  }
  draw({ name, color, section }, surface, isChosen) {
    const { style } = this.element;
    const share = (pixels, of2) => `${pixels / of2 * 100}%`;
    style.left = share(section.x - section.width / 2, surface.width);
    style.top = share(section.y - section.height / 2, surface.height);
    style.width = share(section.width, surface.width);
    style.height = share(section.height, surface.height);
    style.transform = `rotate(${section.angle}deg)`;
    style.setProperty("--color", color);
    this.#name.textContent = name;
    this.element.setAttribute("aria-label", `section of ${name}`);
    this.element.tabIndex = isChosen ? 0 : -1;
    this.element.classList.toggle("section-box--chosen", isChosen);
  }
};

// src/extensions/routing/surfaces/surface-view/surface-view.ts
var NEAR = 9;
var SLOP = 3;
var NO_LINES = { x: [], y: [] };
var ARROWS = { ArrowLeft: { x: -1, y: 0 }, ArrowRight: { x: 1, y: 0 }, ArrowUp: { x: 0, y: -1 }, ArrowDown: { x: 0, y: 1 } };
var SurfaceView = class {
  #options;
  #picture = html2`<img class="surface-view__picture" alt="" hidden>`;
  #seen = svg2`<path fill="black"></path>`;
  #shade = svg2`<svg class="surface-view__shade" preserveAspectRatio="none">
    <mask id="unseen"><rect width="100%" height="100%" fill="white"></rect>${this.#seen}</mask>
    <rect class="surface-view__unseen" width="100%" height="100%" mask="url(#unseen)"></rect>
  </svg>`;
  #guides = html2`<div class="surface-view__guides"></div>`;
  element = html2`<div class="surface-view">${this.#picture}${this.#shade}${this.#guides}</div>`;
  #boxes = /* @__PURE__ */ new Map();
  #surface = { size: { width: 1920, height: 1080 }, picture: null, sections: [], chosen: null, snaps: true };
  #drag = null;
  /** a drag that moved, or arrow keys held: one step to undo when it ends */
  #gesture = new Gesture(() => {
    this.#drag = null;
    this.#showGuides(NO_LINES);
    this.#options.onDone();
  });
  constructor(options) {
    this.#options = options;
    this.element.addEventListener("pointermove", (event) => this.#pull(event));
    for (const name of ["pointerup", "pointercancel"]) this.element.addEventListener(name, (event) => this.#letGo(event));
  }
  draw(surface) {
    this.#surface = surface;
    const { size, picture: picture2, sections, chosen } = surface;
    this.element.style.setProperty("--aspect", String(size.width / size.height));
    this.#picture.hidden = !picture2;
    if (picture2 && this.#picture.getAttribute("src") !== picture2) this.#picture.src = picture2;
    this.#shade.setAttribute("viewBox", `0 0 ${size.width} ${size.height}`);
    this.#seen.setAttribute("d", sections.map(({ section }) => outline(section)).join(""));
    this.#removeOthers(sections);
    for (const shown3 of sections) this.#boxOf(shown3.key).draw(shown3, size, shown3.key === chosen);
  }
  #removeOthers(sections) {
    for (const [key, box] of this.#boxes) {
      if (sections.some((shown3) => shown3.key === key)) continue;
      box.element.remove();
      this.#boxes.delete(key);
    }
  }
  #boxOf(key) {
    const known = this.#boxes.get(key);
    if (known) return known;
    const box = new SectionBox({ key, onGrab: (event, grip) => this.#grab(event, key, grip), onKey: (event) => this.#nudge(event, key), onKeyUp: (event) => {
      if (event.key in ARROWS) this.#gesture.ended();
    } });
    this.#boxes.set(key, box);
    this.element.append(box.element);
    return box;
  }
  #grab(event, key, grip) {
    const shown3 = this.#sectionOf(key);
    if (!shown3 || this.#drag || key !== this.#surface.chosen) return;
    event.stopPropagation();
    this.element.setPointerCapture(event.pointerId);
    this.#drag = { pointer: event.pointerId, key, grip, from: this.#at(event), section: shown3.section, hasMoved: false };
  }
  #pull(event) {
    const drag = this.#drag;
    if (!drag || event.pointerId !== drag.pointer) return;
    const at = this.#at(event);
    const way = { x: at.x - drag.from.x, y: at.y - drag.from.y };
    if (!drag.hasMoved && Math.hypot(way.x, way.y) < SLOP * this.#pixelsPerPixel) return;
    drag.hasMoved = true;
    this.#gesture.began();
    const { to, on } = this.#pulled(drag, at, way);
    this.#showGuides(on);
    this.#options.onChange(drag.key, rounded(to));
  }
  #pulled({ key, grip, section }, at, way) {
    const { size, sections, snaps } = this.#surface;
    const near = NEAR * this.#pixelsPerPixel;
    const lines2 = snaps ? linesOf(size, sections.filter((other) => other.key !== key).map((other) => other.section)) : NO_LINES;
    if (grip === "turn") {
      const degrees = angleTowards(section, at);
      return { to: turnedTo(section, snaps ? snapAngle(degrees) : degrees), on: NO_LINES };
    }
    if (grip === "all") return snapMoved(movedTo2(section, { x: section.x + way.x, y: section.y + way.y }, size), lines2, { surface: size, near });
    const corner = cornerAt(section, grip);
    const { to, on } = snapPoint({ x: corner.x + way.x, y: corner.y + way.y }, lines2, near);
    return { to: resizedTo(section, grip, to), on };
  }
  #letGo(event) {
    const drag = this.#drag;
    if (drag && event.pointerId !== drag.pointer) return;
    this.#drag = null;
    this.#showGuides(NO_LINES);
    this.#gesture.ended();
  }
  /** The arrow keys move it by a pixel, with Shift by ten. */
  #nudge(event, key) {
    const way = ARROWS[event.key];
    const shown3 = this.#sectionOf(key);
    if (!way || !shown3) return;
    event.preventDefault();
    this.#gesture.began();
    const { section } = shown3;
    const step = event.shiftKey ? 10 : 1;
    this.#options.onChange(key, movedTo2(section, { x: section.x + way.x * step, y: section.y + way.y * step }, this.#surface.size));
  }
  #sectionOf(key) {
    return this.#surface.sections.find((shown3) => shown3.key === key);
  }
  /** The surface's pixels under one of the page's. */
  get #pixelsPerPixel() {
    return this.#surface.size.width / (this.element.clientWidth || 1);
  }
  #at(event) {
    const { left, top } = this.element.getBoundingClientRect();
    return { x: (event.clientX - left) * this.#pixelsPerPixel, y: (event.clientY - top) * this.#pixelsPerPixel };
  }
  /** The lines it snapped to. */
  #showGuides({ x, y }) {
    const { width, height } = this.#surface.size;
    this.#guides.replaceChildren(
      ...x.map((line) => html2`<i class="surface-view__guide surface-view__guide--upright" style=${{ left: `${line / width * 100}%` }}></i>`),
      ...y.map((line) => html2`<i class="surface-view__guide surface-view__guide--level" style=${{ top: `${line / height * 100}%` }}></i>`)
    );
  }
};
function outline(section) {
  return `M${CORNERS.map((corner) => cornerAt(section, corner)).map(({ x, y }) => `${x.toFixed(1)} ${y.toFixed(1)}`).join("L")}Z`;
}

// src/extensions/routing/surfaces/arrange-dialog.ts
var ArrangeDialog = class {
  #model;
  #show;
  #testImage;
  #host;
  #head = html2`<div class="arrange-dialog__head"></div>`;
  #view = new SurfaceView({
    onChange: (key, section) => this.#model.adjust(key, { section }),
    onDone: () => this.#model.endAdjust()
  });
  #outputs = html2`<div></div>`;
  #inspector = new Inspector({ onSet: (key, section) => this.#model.setSections(/* @__PURE__ */ new Map([[key, section]])) });
  #body = html2`<div class="arrange-dialog__body">${this.#view.element}<div class="arrange-dialog__side">${this.#outputs}${this.#inspector.element}</div></div>`;
  #none = html2`<p class="arrange-dialog__none">No output on this surface: route one to it.</p>`;
  #dialog = null;
  #subscriptions = null;
  #surface = 0;
  #chosen = null;
  #snaps = true;
  /** `host`: where the dialog is put. */
  constructor(model, show2, { testImage, host }) {
    this.#model = model;
    this.#show = show2;
    this.#testImage = testImage;
    this.#host = host;
  }
  open(surface) {
    this.close();
    [this.#surface, this.#chosen] = [surface, null];
    const dialog = openDialog(this.#host, html2`<div class="arrange-dialog__content">${this.#head}${this.#none}${this.#body}</div>`, "arrange-dialog");
    dialog.addEventListener("close", () => this.#closed(dialog));
    this.#dialog = dialog;
    this.#subscriptions = Disposable.from(
      this.#model.onDidChange(() => this.#draw()),
      this.#testImage.onDidChange(() => this.#draw()),
      this.#show.onDidChange(["show", "live"], () => this.#draw())
    );
    this.#draw();
  }
  close() {
    this.#dialog?.close();
  }
  dispose() {
    this.close();
  }
  #closed(dialog) {
    if (this.#dialog !== dialog) return;
    this.#dialog = null;
    this.#subscriptions?.dispose();
    this.#subscriptions = null;
    if (this.#testImage.gridOf === this.#surface) this.#testImage.stopGrid();
  }
  #draw() {
    const { info, draft } = this.#model;
    const surface = findSurface(draft, this.#surface);
    if (!surface) return this.close();
    if (!info) return;
    const sections = sectionsOf(draft, info, surface.id);
    const chosen = sections.find(({ key }) => key === this.#chosen) ?? sections[0] ?? null;
    this.#none.hidden = sections.length > 0;
    this.#body.hidden = !sections.length;
    this.#view.draw({ size: pictureOf(draft, surface.id), picture: programPicture(this.#show, draft, surface.me), sections, chosen: chosen?.key ?? null, snaps: this.#snaps });
    morphChildren(this.#outputs, outputList(sections, chosen?.key ?? null, (key) => this.#choose(key)));
    this.#inspector.draw(chosen);
    this.#drawHead(surface, sections);
  }
  #drawHead(surface, sections) {
    const { width, height } = pictureOf(this.#model.draft, surface.id);
    const tool = (label3, act, { isOn: isOn2 = false, title = "" } = {}) => html2`<button class=${classes("arrange-dialog__tool", isOn2 && "arrange-dialog__tool--on")} title=${title} aria-pressed=${String(isOn2)} onclick=${act}>${label3}</button>`;
    const placeSideBySide = () => this.#model.setSections(sideBySide(sections, { width, height }));
    morphChildren(this.#head, [
      html2`<h3 class="arrange-dialog__title">${surface.name}</h3>`,
      html2`<span class="arrange-dialog__facts">${sourceName(surface)} · ME ${width}×${height}</span>`,
      html2`<span class="arrange-dialog__space"></span>`,
      sections.length > 1 ? tool("side by side", placeSideBySide, { title: "next to each other" }) : null,
      tool("snap", () => this.#toggleSnaps(), { isOn: this.#snaps, title: "edges, middles, 45°" }),
      tool("test grid", () => this.#testImage.toggleGrid(surface.id), { isOn: this.#testImage.gridOf === surface.id, title: "on the real displays" }),
      html2`<button class="arrange-dialog__tool arrange-dialog__tool--done" onclick=${() => this.close()}>done</button>`
    ].filter((each) => each !== null));
  }
  #choose(key) {
    if (this.#chosen === key) return;
    this.#chosen = key;
    this.#draw();
  }
  #toggleSnaps() {
    this.#snaps = !this.#snaps;
    this.#draw();
  }
};

// src/extensions/routing/wizard/card-picture.ts
function cardPicture({ labels: labels2, below, current, clock }) {
  const plug = (label3, shows2, look2) => html2`<div class=${`card-picture__connector ${look2}`.trim()}><i class="card-picture__plug"></i><b class="card-picture__label">${label3}</b><span class="card-picture__shows">${shows2}</span></div>`;
  return html2`<div class="card-picture">
    ${labels2.map((label3, k) => plug(label3, below[k] || "", current === k ? "card-picture__connector--current" : ""))}
    ${clock ? plug("clock", "", "card-picture__connector--clock") : null}
  </div>`;
}

// src/extensions/routing/wizard/pages.ts
function cardsOffAir({ routes }, info) {
  return routes.filter(({ decklink }) => decklink !== void 0).map((route) => `${titleOf(route, info).name} (${sourceName(route)})`);
}
function firstPage({ isSimulated, offAir }, start, cancel) {
  return html2`<div>
    <h3 class="dialog__title">DeckLink setup</h3>
    <p class="wizard__text">Every connector of the card shows a test picture with its name. You say what each monitor shows, then choose the format and what should come out.</p>
    ${isSimulated ? warning("A simulated card: nothing of the show changes.") : null}
    ${offAir.length ? warning(`Off air until it ends: ${offAir.join(", ")}. If you cancel, they come back as they are now.`) : null}
    <div class="dialog__buttons">
      <button class="dialog__button" onclick=${cancel}>cancel</button>
      <button class="dialog__button dialog__button--go" onclick=${start}>${offAir.length ? "take them off air and start" : "start"}</button>
    </div>
  </div>`;
}
function waitingPage({ cancel }) {
  return html2`<div><h3 class="wizard__prompt">One moment…</h3><div class="dialog__buttons"><button class="dialog__button" onclick=${cancel}>cancel</button></div></div>`;
}
function endPage(ok, text, { close }) {
  return html2`<div>
    <h3 class="wizard__prompt">${ok ? "Done" : "DeckLink setup ended"}</h3>
    ${ok ? html2`<p class="wizard__text">${text}</p>` : warning(text)}
    <div class="dialog__buttons"><button class="dialog__button" onclick=${close}>close</button></div>
  </div>`;
}
function questionPage(question, answer, { cancel }) {
  const go = (to, label3) => html2`<button class="dialog__button" onclick=${() => answer({ go: to })}>${label3}</button>`;
  return html2`<div>
    <div class="wizard__step">${question.step}</div>
    ${question.text.filter(Boolean).map((text) => html2`<p class="wizard__text">${text}</p>`)}
    ${question.notes.map(warning)}
    ${question.pic ? cardPicture(question.pic) : null}
    <h3 class="wizard__prompt">${question.prompt}</h3>
    <div class="wizard__choices">${question.items.map((item, k) => choice(item, k === question.initial, () => answer({ pick: k })))}</div>
    <div class="dialog__buttons">
      ${question.arrows ? [go("left", "← connector"), go("right", "connector →")] : null}
      <button class="dialog__button" onclick=${cancel}>cancel</button>
    </div>
  </div>`;
}
function choice(item, isLikely, choose) {
  const why = item.disabled ?? item.hint;
  return html2`<button class=${classes("wizard__choice", isLikely && "wizard__choice--likely")} disabled=${!!item.disabled} onclick=${choose}>
    ${item.label}${why ? html2`<small class="wizard__why">${why}</small>` : null}
  </button>`;
}
function warning(text) {
  return html2`<p class="wizard__text wizard__text--warning">${text}</p>`;
}

// src/extensions/routing/wizard/result-page.ts
var ResultPage = class {
  #context;
  element = html2`<div></div>`;
  #me;
  #feed;
  constructor(context) {
    this.#context = context;
    this.#me = context.mes[0];
    this.#feed = context.result.goal === "fill" ? "program" : "dsks";
    this.#draw();
  }
  #draw() {
    const { result, answer, cancel } = this.#context;
    const { mode, goal, checked, simulated, replaces } = result;
    const me = this.#me;
    const finish = () => answer({ me: this.#me.name, feed: this.#feed });
    morphChildren(this.element, [
      html2`<div class="wizard__step">Your cables</div>`,
      html2`<h3 class="wizard__prompt">${mode}</h3>`,
      cardPicture(result.cables),
      ...result.lines.map((line) => html2`<p class="wizard__text">${line}</p>`),
      ...checked ? [] : [warning("The connectors are the expected ones, not checked with the test picture.")],
      ...goal === "fill" ? [] : [html2`<p class="wizard__text">Set the keyer or mixer to premultiplied (“shaped”) fill.</p>`],
      this.#menus(),
      ...fitsHeight(mode, me.size[1]) ? [] : [warning(`${me.name} is ${me.size[0]}×${me.size[1]}: ${mode} may not fit`)],
      ...replaces.length && !simulated ? [warning(`Goes from the show: ${replaces.join(", ")}`)] : [],
      html2`<div class="dialog__buttons">
        <button class="dialog__button" onclick=${cancel}>cancel</button>
        <button class="dialog__button dialog__button--go" onclick=${finish}>${simulated ? "finish" : "put on air"}</button>
      </div>`
    ]);
  }
  #menus() {
    const { mes: mes2 } = this.#context;
    const feeds = feedsOf(this.#me.dsks ?? USUAL_DSKS);
    if (!feeds.some(({ id }) => id === this.#feed)) this.#feed = feeds[0].id;
    const chooseMe = (event) => {
      this.#me = mes2.find(({ name }) => name === event.target.value);
      this.#draw();
    };
    const chooseFeed = (event) => this.#feed = event.target.value;
    return html2`<div class="wizard__where">The new outputs show
      <select class="routing__select" onchange=${chooseMe}>${mes2.map((me) => html2`<option value=${me.name} selected=${me === this.#me}>${me.name}</option>`)}</select>
      <select class="routing__select" onchange=${chooseFeed}>${feeds.map(({ id, label: label3, description }) => html2`<option value=${id} selected=${id === this.#feed}>${label3}: ${description}</option>`)}</select>
    </div>`;
  }
};

// src/extensions/routing/wizard/wizard.ts
var LOOK_MS2 = 500;
var IS_SIMULATED = new URLSearchParams(location.search).has("simulate");
var Wizard = class {
  #model;
  #host;
  #dialog = null;
  #lookAgain;
  /** the question that is shown: drawn again only for another one, so that a tap keeps its button and a list its place */
  #shown = "";
  /** buttons that wait for the next question */
  #waiting = [];
  #actions = {
    cancel: () => this.#request({ do: "cancel" }),
    close: () => this.#end()
  };
  constructor(model, host) {
    this.#model = model;
    this.#host = host;
  }
  /** The first page: what it does, and which outputs go off air meanwhile. */
  open() {
    const { applied: applied2, info } = this.#model;
    if (!info) return;
    const start = () => void this.#start();
    this.#show(firstPage({ isSimulated: IS_SIMULATED, offAir: IS_SIMULATED ? [] : cardsOffAir(applied2, info) }, start, () => this.leave()));
  }
  /** It runs, perhaps started on another device: shown here too. */
  join() {
    if (this.#lookAgain || this.#dialog) return;
    this.#follow();
  }
  /** Not shown here any more; the show goes on with it, or ends it when nobody looks. */
  leave() {
    clearInterval(this.#lookAgain);
    this.#lookAgain = void 0;
    this.#shown = "";
    this.#dialog?.close();
    this.#dialog = null;
  }
  async #start() {
    const state = await this.#ask({ do: "start", simulate: IS_SIMULATED });
    if (state && !state.error) this.#follow();
  }
  #follow() {
    this.#lookAgain ??= setInterval(() => void this.#ask(), LOOK_MS2);
    if (!this.#dialog) this.#show(waitingPage(this.#actions));
    void this.#ask();
  }
  /** It ended: the routing as it is now. */
  #end() {
    this.leave();
    void this.#model.load();
  }
  #show(page) {
    this.#waiting = [];
    if (this.#dialog) return this.#dialog.replaceChildren(page);
    const dialog = this.#dialog = openDialog(this.#host, page, "wizard");
    dialog.addEventListener("cancel", (event) => this.#lookAgain && event.preventDefault());
    dialog.addEventListener("close", () => {
      if (this.#dialog === dialog) this.#dialog = null;
    });
  }
  /** An answer or cancel: the buttons wait for what comes next. */
  #request(request) {
    this.#waiting = [...this.#dialog.querySelectorAll("button")].filter((button3) => !button3.disabled);
    for (const button3 of this.#waiting) button3.disabled = true;
    void this.#ask(request);
  }
  /** Asks the show (or tells it something) and shows what it says. */
  async #ask(request) {
    try {
      const state = request ? await postJson("/api/setup", request) : await getJson("/api/setup");
      if (state.error) this.#showError(state.error);
      else if (this.#dialog) this.#showState(state);
      return state;
    } catch {
      this.#showError(NOT_REACHABLE);
      return null;
    }
  }
  /** Under the question, which can be answered again. */
  #showError(text) {
    this.#dialog?.querySelector(".wizard__error")?.remove();
    this.#dialog?.append(html2`<p class="wizard__text wizard__text--warning wizard__error">${text}</p>`);
    for (const button3 of this.#waiting) button3.disabled = false;
    this.#waiting = [];
  }
  #showState(state) {
    const key = JSON.stringify([state.running, state.question ? state.n : null, state.ended]);
    if (key === this.#shown) return;
    this.#shown = key;
    this.#show(this.#pageOf(state));
    this.#showLikely();
  }
  #pageOf({ running, question, ended, n }) {
    if (!running) return endPage(!!ended?.ok, ended?.text ?? "", this.#actions);
    if (!question) return waitingPage(this.#actions);
    const answer = (given) => this.#request({ do: "answer", n, answer: given });
    if ("result" in question) return new ResultPage({ result: question.result, mes: this.#model.info.mes, answer, cancel: this.#actions.cancel }).element;
    return questionPage(question, answer, this.#actions);
  }
  /** The likely choice in sight. (Not `scrollIntoView`: it would move the page too.) */
  #showLikely() {
    const likely = this.#dialog?.querySelector(".wizard__choice--likely");
    const choices = likely?.parentElement;
    if (likely && choices) choices.scrollTop = likely.offsetTop - choices.offsetTop - 60;
  }
};

// src/extensions/routing/routing-screen.ts
var REFRESH_MS = 2e3;
var RoutingScreen = class {
  #model;
  #wizard;
  #board;
  #arrange;
  element = html2`<section class="routing"></section>`;
  #subscriptions;
  #timer;
  /** the pictures of what is on program at the surfaces' MEs, as last drawn */
  #pictures = "";
  /** `dialogs`: where the dialogs are put. */
  constructor(model, show2, { testImage, changes: changes2, dialogs }) {
    this.#model = model;
    this.#wizard = new Wizard(model, this.element);
    this.#arrange = new ArrangeDialog(model, show2, { testImage, host: dialogs });
    this.#board = new Board({
      model,
      testImage,
      changes: changes2,
      openWizard: () => this.#wizard.open(),
      arrange: (surface) => this.#arrange.open(surface),
      programPicture: (me) => programPicture(show2, model.draft, me)
    });
    this.element.append(this.#board.element);
    this.#subscriptions = Disposable.from(this.#board, this.#arrange, model.onDidChange(() => this.#draw()), show2.onDidChange(["live"], () => this.#drawPictures(show2)));
    this.#draw();
  }
  /** It is shown: takes the routing from the show, and looks again and again. */
  start() {
    if (this.#timer) return;
    this.#timer = setInterval(() => void this.#model.refresh(), REFRESH_MS);
    void this.#model.refresh();
  }
  /** Another screen is shown: no dialog over the page. */
  stop() {
    if (!this.#timer) return;
    clearInterval(this.#timer);
    this.#timer = void 0;
    this.#wizard.leave();
    this.#arrange.close();
  }
  dispose() {
    this.stop();
    this.#subscriptions.dispose();
  }
  /** Draws again when another scene went on program at a surface's ME (the live state changes much more often). */
  #drawPictures(show2) {
    const pictures = this.#model.draft.surfaces.map(({ me }) => programPicture(show2, this.#model.draft, me)).join("\n");
    if (pictures === this.#pictures) return;
    this.#pictures = pictures;
    this.#draw();
  }
  #draw() {
    this.#board.draw();
    if (this.#timer && this.#model.info?.setup?.running) this.#wizard.join();
  }
};

// src/extensions/routing/setup-bar/apply-bar.ts
function applyBar(model, changes2) {
  const { waiting } = model;
  if (!waiting.length) return [];
  return [
    html2`<div class="apply-bar">
    <span class="apply-bar__changes"><b>Not applied yet:</b> ${waiting.join(" · ")}</span>
    <button class="apply-bar__button" onclick=${() => model.discard()}>Discard</button>
    <button class="apply-bar__button apply-bar__button--apply" onclick=${() => void changes2.apply()}>Apply…</button>
  </div>`
  ];
}

// src/extensions/routing/setup-bar/setup-bar.ts
var SetupBar = class {
  #context;
  element = html2`<footer class="setup-bar"></footer>`;
  #subscriptions;
  constructor(context) {
    this.#context = context;
    const draw = () => this.#draw();
    this.#subscriptions = Disposable.from(context.model.onDidChange(draw), context.testImage.onDidChange(draw));
    this.#draw();
  }
  dispose() {
    this.#subscriptions.dispose();
  }
  #draw() {
    const { model, testImage, changes: changes2 } = this.#context;
    const { undoSteps, message } = model;
    const { isOnAll } = testImage;
    morphChildren(this.element, [
      html2`<button class=${classes("setup-bar__button", isOnAll && "setup-bar__button--on")} aria-pressed=${String(isOnAll)} onclick=${() => testImage.toggleAll()}>Test image on all outputs</button>`,
      html2`<div class="setup-bar__message" role="status">${message}</div>`,
      ...applyBar(model, changes2),
      html2`<button class="setup-bar__button setup-bar__undo" disabled=${undoSteps === 0} onclick=${() => void changes2.undo()}>${undoSteps > 1 ? `Undo (${undoSteps})` : "Undo"}</button>`
    ]);
  }
};

// src/extensions/routing/show-screen/show-screen.ts
var FRAME_RATES = [23.98, 24, 25, 29.97, 30, 50, 59.94, 60];
var REFRESH_MS2 = 2e3;
var ShowScreen = class {
  #model;
  #frameRate = html2`<select class="routing__select" onchange=${() => this.#model.setFrameRate(Number(this.#frameRate.value))}></select>`;
  element = html2`<section class="show-screen">
    <label class="show-screen__row"><span class="show-screen__label">Frame rate</span>${this.#frameRate}</label>
  </section>`;
  #subscription;
  #timer;
  constructor(model) {
    this.#model = model;
    this.#subscription = model.onDidChange(() => this.#draw());
  }
  /** It is shown: takes what the show has, and follows it. */
  start() {
    if (this.#timer) return;
    this.#timer = setInterval(() => void this.#model.refresh(), REFRESH_MS2);
    void this.#model.refresh();
  }
  stop() {
    clearInterval(this.#timer);
    this.#timer = void 0;
  }
  dispose() {
    this.stop();
    this.#subscription.dispose();
  }
  #draw() {
    const { info } = this.#model;
    this.#frameRate.disabled = !info;
    if (info) this.#drawFrameRate();
  }
  /** The usual rates and the show's own. */
  #drawFrameRate() {
    const now = this.#model.draft.frameRate;
    const rates = [.../* @__PURE__ */ new Set([...FRAME_RATES, now])].sort((a, b) => a - b);
    morphChildren(this.#frameRate, rates.map((rate) => html2`<option value=${rate}>${rate} fps</option>`));
    this.#frameRate.value = String(now);
  }
};

// src/extensions/routing/model/outputs/test-image.ts
function testImageRequests(routes, info, { all, held, grid: grid2 }) {
  return routes.filter((route) => route.open && (all || outputKey(route) === held || isOnGrid(route, grid2))).map((route) => ({ route, lines: [titleOf(route, info).name, connection(route, info)], flash: all && outputKey(route) === held, grid: isOnGrid(route, grid2) && outputKey(route) !== held }));
}
function isOnGrid(route, surface) {
  return surface !== null && route.surface === surface;
}
function connection(route, info) {
  const own = ownTitle(route, info);
  const signal = route.decklink === void 0 ? "" : ` ${route.decklink.split(":").slice(1).join(" ")}`;
  return `${route.name ? `${own.name} - ` : ""}${own.what}${signal}`;
}

// src/extensions/routing/test-image.ts
var ASK_AGAIN_MS = 600;
var NONE = { all: false, held: null, grid: null };
var TestImage = class {
  #model;
  #show;
  #changed = new EventEmitter();
  #letGo = () => {
    if (this.#images.held !== null) this.#set({ ...this.#images, held: null });
  };
  #images = NONE;
  #askAgain;
  constructor(model, show2) {
    this.#model = model;
    this.#show = show2;
    for (const name of LETS_GO) window.addEventListener(name, this.#letGo);
  }
  onDidChange = this.#changed.event;
  get isOnAll() {
    return this.#images.all;
  }
  toggleAll() {
    this.#set({ ...NONE, all: !this.#images.all });
  }
  /** The surface whose outputs show the grid over the ME's picture. */
  get gridOf() {
    return this.#images.grid;
  }
  toggleGrid(surface) {
    this.#set({ ...NONE, grid: this.#images.grid === surface ? null : surface });
  }
  /** The surface is not looked at any more. */
  stopGrid() {
    if (this.#images.grid !== null) this.#set({ ...this.#images, grid: null });
  }
  /** The output with `key` shows it until the pointer is let go. */
  hold(key) {
    this.#set({ ...this.#images, held: key });
  }
  stop() {
    if (isOn(this.#images)) this.#set(NONE);
  }
  dispose() {
    this.stop();
    for (const name of LETS_GO) window.removeEventListener(name, this.#letGo);
  }
  #set(images2) {
    this.#images = images2;
    clearInterval(this.#askAgain);
    if (isOn(images2)) this.#askAgain = setInterval(() => this.#ask(), ASK_AGAIN_MS);
    this.#ask();
    this.#changed.fire();
  }
  #ask() {
    const { info, applied: applied2 } = this.#model;
    if (info && this.#show.state.show.mode === "setup") this.#show.send({ do: "identify", outputs: testImageRequests(applied2.routes, info, this.#images) });
  }
};
function isOn({ all, held, grid: grid2 }) {
  return all || held !== null || grid2 !== null;
}
var LETS_GO = ["pointerup", "pointercancel", "blur"];

// src/extensions/routing/routing.ts
var ROUTING = "routing";
var routing = {
  id: "routing",
  activate({ show: show2, window: window3, subscriptions }) {
    const model = new RoutingModel({
      load: () => getJson("/api/outputs"),
      send: (request) => postJson("/api/outputs", request),
      retry: () => postJson("/api/retry", null)
    });
    const testImage = new TestImage(model, show2);
    const dialogs = html2`<div></div>`;
    const changes2 = new CrucialChanges(model, show2, { host: dialogs, screen: () => window3.screen });
    const bar = new SetupBar({ model, testImage, changes: changes2 });
    const board = new RoutingScreen(model, show2, { testImage, changes: changes2, dialogs });
    const whole = new ShowScreen(model);
    const follow2 = () => {
      changes2.close();
      if (!window3.needsSetup) testImage.stop();
      if (window3.screen !== ROUTING) board.stop();
      if (window3.screen !== SHOW) whole.stop();
      if (window3.screen === ROUTING) board.start();
      if (window3.screen === SHOW) whole.start();
    };
    subscriptions.push(
      board,
      whole,
      testImage,
      bar,
      window3.addTo("setupbar", bar.element, 10),
      window3.addTo("setupbar", dialogs, 20),
      window3.registerScreen({ id: ROUTING, title: "Routing", group: SETUP, needsSetup: true, hint: "which output shows what; MEs, surfaces", order: 20, element: board.element }),
      window3.addTo("show", whole.element, 10),
      window3.onDidChangeScreen(follow2)
    );
    follow2();
  }
};

// src/extensions/scene-strip/control-menu.ts
function controlMenu(items, close) {
  const entry = ({ label: label3, isOn: isOn2, act }) => {
    const tap = () => {
      act();
      close();
    };
    return html2`<button class=${classes("control-menu__item", isOn2 && "control-menu__item--on")} aria-pressed=${String(isOn2)} onclick=${tap}>${label3}</button>`;
  };
  return html2`<div class="control-menu">${items.map(entry)}</div>`;
}

// src/extensions/scene-strip/model/settings.ts
var CAPS = [0, 30, 15, 10, 5, 2, 1];
var RESOLUTIONS = [[1, "full"], [2, "half"], [4, "quarter"]];
function settingsOf(scene, group) {
  const { look: look2 } = scene;
  return [restart(scene, group), ...look2.role === "key" ? [] : [automix2(look2)], ...frameRate(look2), ...resolution(look2)];
}
function changedSettings(scene, group) {
  return settingsOf(scene, group).filter(({ chosen, usual }) => chosen !== usual);
}
function lookNamed(scene, name) {
  return withField(scene.look, "name", name && name !== scene.name ? name : void 0);
}
function restart(scene, group) {
  const restarts = restartOf(scene);
  const usually = scene.look.autoRestart === void 0 ? restarts : group?.autoRestart ?? scene.look.role === "key";
  const chosen = (value) => withField(scene.look, "autoRestart", value === usually ? void 0 : value);
  return {
    title: "on take",
    hint: restarts ? "runs on preview; at the take a fresh copy starts from its first frame" : "goes on air as it runs on preview",
    choices: [
      { label: "restart", look: chosen(true) },
      { label: "keep running", look: chosen(false) }
    ],
    chosen: restarts ? 0 : 1,
    usual: usually ? 0 : 1
  };
}
function automix2(look2) {
  return {
    title: "automix",
    hint: "whether automix may put it on air by itself",
    choices: [
      { label: "may pick it", look: withField(look2, "automix", void 0) },
      { label: "leaves it out", look: withField(look2, "automix", false) }
    ],
    chosen: look2.automix ?? true ? 0 : 1,
    usual: 0
  };
}
function frameRate(look2) {
  const cap = look2.frameRateCap;
  const now = cap?.fps ?? 0;
  const rates = CAPS.includes(now) ? CAPS : [...CAPS, now];
  const capped = (fps, blend) => withField(look2, "frameRateCap", fps ? { fps, blend } : void 0);
  const rate = {
    title: "frame rate",
    choices: rates.map((fps) => ({ label: fps ? `${fps}/s` : "every frame", look: capped(fps, cap?.blend ?? true) })),
    chosen: rates.indexOf(now),
    usual: 0
  };
  if (!cap) return [rate];
  const between2 = {
    title: "between renders",
    choices: [
      { label: "crossfade", look: capped(cap.fps, true) },
      { label: "hold", look: capped(cap.fps, false) }
    ],
    chosen: cap.blend ? 0 : 1,
    usual: 0
  };
  return [rate, between2];
}
function resolution(look2) {
  const scale2 = look2.renderScale;
  const scaled2 = (div, dither2) => withField(look2, "renderScale", div > 1 ? { div, dither: dither2 } : void 0);
  const size = {
    title: "resolution",
    hint: "a change reloads the patch",
    choices: RESOLUTIONS.map(([div, label3]) => ({ label: label3, look: scaled2(div, scale2?.dither ?? false) })),
    chosen: RESOLUTIONS.findIndex(([div]) => div === (scale2?.div ?? 1)),
    usual: 0
  };
  if (!scale2) return [size];
  const dither = {
    title: "dither",
    hint: "a fine noise, so soft gradients show no steps",
    choices: [
      { label: "off", look: scaled2(scale2.div, false) },
      { label: "noise", look: scaled2(scale2.div, true) }
    ],
    chosen: scale2.dither ? 1 : 0,
    usual: 0
  };
  return [size, dither];
}
function withField(look2, field, value) {
  const next = { ...look2 };
  if (value === void 0) delete next[field];
  else next[field] = value;
  return next;
}

// src/extensions/scene-strip/head/scene-settings.ts
function settingsLine({ scene, group }, isOpen, toggle2) {
  const texts = changedSettings(scene, group).map(({ title, hint, choices, chosen }) => html2`<span class="scene-settings__item scene-settings__item--changed" title=${hint ?? null}>${title}<b>${choices[chosen]?.label ?? ""}</b></span>`);
  return html2`<div class="scene-settings">
    <button class=${classes("scene-settings__gear", isOpen && "scene-settings__gear--on")} title="change its name, the rows it is on, restart on take, automix, frame rate, resolution" onclick=${toggle2}>⚙</button>
    ${texts}
  </div>`;
}
function settingsPanel(show2, scene) {
  const me = show2.activeMe;
  const name = nameField(scene.look.name ?? "", scene.name, (name2) => saveLook(show2, scene, lookNamed(scene, name2)));
  name.classList.add("scene-settings__name");
  return html2`<div class="scene-settings scene-settings--panel">
    <label class="scene-settings__item">name${name}</label>
    <span class="scene-settings__item">on ${me.name} as${rowButtons(show2, me, scene)}</span>
    ${settingsOf(scene, show2.state.show.groups[scene.group]).map((setting) => menu2(show2, scene, setting))}
  </div>`;
}
function menu2(show2, scene, { title, hint, choices, chosen }) {
  const choose = (event) => saveLook(show2, scene, choices[event.target.selectedIndex].look);
  const options = choices.map(({ label: label3 }, k) => html2`<option selected=${k === chosen}>${label3}</option>`);
  return html2`<label class="scene-settings__item" title=${hint ?? null}>${title}<select class="scene-settings__menu" onchange=${choose}>${options}</select></label>`;
}
function rowButtons(show2, me, scene) {
  return ["pvw", ...rowsOf(me).filter(isDskRow)].map((row6) => {
    const visible = isVisible(show2.state.show.arrangement, me, row6, scene);
    const flip = () => setVisible(show2, me, { row: row6, scene, visible: !visible });
    return html2`<button class=${classes("scene-settings__row", visible && "scene-settings__row--on")} onclick=${flip}>${row6 === "pvw" ? "PGM / PVW" : rowLabel(row6)}</button>`;
  });
}

// src/extensions/scene-strip/head/strip-head.ts
var PRESET_SLOTS = 14;
var StripHead = class {
  #show;
  #presets = html2`<div class="strip-head__presets"></div>`;
  #line = html2`<div class="strip-head__line"></div>`;
  #panel = html2`<div class="strip-head__panel"></div>`;
  // (data-desk-optional: the window does not leave room for them, they scroll)
  #others = html2`<div class="controls strip-head__others" data-desk-optional></div>`;
  // (data-desk-head: the window leaves room for it)
  element = html2`<div class="strip-head" data-desk-head>${this.#presets}${this.#line}${this.#panel}${this.#others}</div>`;
  #slots = [];
  #scene = "";
  #builtFrom = "";
  #settingsOpen = false;
  constructor(show2) {
    this.#show = show2;
  }
  draw(scene) {
    const { state } = this.#show;
    if (scene.id !== this.#scene) {
      this.#scene = scene.id;
      this.#buildPresets(scene.id);
    }
    const me = this.#show.activeMe;
    const from2 = sortedJson([scene.id, scene.name, scene.kind, scene.look, scene.edit, restartOf(scene), state.show.groups[scene.group], state.show.arrangement, me.name, me.dsks.length, this.#settingsOpen]);
    if (from2 !== this.#builtFrom) {
      this.#builtFrom = from2;
      this.#build(scene);
    }
    const { presets } = controlsOf(state, scene.id);
    this.#slots.forEach((slot, k) => slot.classList.toggle("hold-button--full", !!presets?.[k + 1]));
  }
  /** The scene's controls that are no faders. */
  showOthers(controls) {
    this.#others.replaceChildren(...controls);
  }
  #build(scene) {
    const toggle2 = () => {
      this.#settingsOpen = !this.#settingsOpen;
      this.draw(scene);
    };
    const edit = scene.edit ? [html2`<a class="strip-head__edit" href=${scene.edit} target="_blank">edit ↗</a>`] : [];
    morphChildren(this.#line, [settingsLine({ scene, group: this.#show.state.show.groups[scene.group] }, this.#settingsOpen, toggle2), ...edit]);
    morphChildren(this.#panel, this.#settingsOpen ? [settingsPanel(this.#show, scene)] : []);
  }
  /** As the APC's two lowest rows: 7 presets and 🎲, 7 presets and reset. */
  #buildPresets(id) {
    const send = (what) => sendToScene(this.#show, id, what);
    this.#slots = Array.from(
      { length: PRESET_SLOTS },
      (_, k) => holdButton(String(k + 1), { tap: () => send({ do: "recallPreset", slot: k + 1 }), hold: () => send({ do: "storePreset", slot: k + 1 }) })
    );
    const randomize = html2`<button class="strip-head__randomize" title="new floats, colours and points within their ranges" onclick=${() => send({ do: "randomize" })}>🎲</button>`;
    const reset = html2`<button class="strip-head__reset" title="the patch's own values, nothing follows the beat" onclick=${() => send({ do: "reset" })}>reset</button>`;
    this.#presets.replaceChildren(...this.#slots.slice(0, 7), randomize, ...this.#slots.slice(7), reset);
  }
};

// src/extensions/scene-strip/live-target.ts
function liveTarget(show2, first) {
  const { id } = first;
  return {
    get scene() {
      return sceneById(show2.state, id) ?? first;
    },
    size: show2.activeMe.size,
    valueOf: (param) => valueNow(show2.state, id, param),
    set: (param, value) => setValue(show2, id, param.name, value),
    isMoved: (param) => !!controlsOf(show2.state, id).animations?.[param.name],
    movedNote: "Follows the beat or the sound: its colours are set with the button over its fader.",
    isShown: () => show2.state.show.selected === id,
    // (half-typed names never go out)
    waitsForEnter: () => isOnAir(show2.state, id),
    hue: {
      of: (param) => show2.state.live.scenes[id]?.hues?.[param.name],
      turn: (param, position) => turnHue(show2, { id, param, position })
    },
    harmony: harmonyOf(show2, id)
  };
}
function turnHue(show2, { id, param, position }) {
  show2.sendSoon(`${id}
${param.name}`, { scene: id, do: "hue", name: param.name, pos: position });
}
function harmonyOf(show2, id) {
  return {
    now: () => controlsOf(show2.state, id).harmony ?? null,
    choose: (harmony) => sendToScene(show2, id, { do: "setHarmony", harmony }),
    note() {
      const me = show2.activeMe;
      const isKey = sceneById(show2.state, id)?.look.role === "key";
      return me.keepsColors === "on" && !isKey ? `kept on ${me.name}` : "";
    }
  };
}

// src/extensions/scene-strip/strip-view.ts
var APC_FADERS = 8;
var StripView = class {
  element = html2`<div class="scene-strip" hidden></div>`;
  #show;
  #controls;
  #head;
  #body = html2`<div class="scene-strip__body"></div>`;
  #shown = [];
  #additions = [];
  #builtFrom = "";
  #openMenu;
  constructor(show2, controls, openMenu) {
    this.#show = show2;
    this.#controls = controls;
    this.#openMenu = openMenu;
    this.#head = new StripHead(show2);
    this.element.append(this.#head.element, this.#body);
  }
  /** Shows the state; true: the controls were made again. */
  draw() {
    const scene = selectedScene(this.#show.state);
    this.element.hidden = !scene;
    if (!scene) {
      this.#builtFrom = "";
      return false;
    }
    this.#head.draw(scene);
    const from2 = sortedJson([scene.id, scene.kind, scene.params, scene.paramsKnown, scene.images, this.#show.activeMe.size]);
    const isNew = from2 !== this.#builtFrom;
    if (isNew) {
      this.#builtFrom = from2;
      this.#build(scene);
    }
    for (const shown3 of [...this.#shown, ...this.#additions]) shown3.sync();
    this.#markFaders(scene, this.#show.state.live.controller);
    return isNew;
  }
  /** Makes the controls again with the next `draw`: there are more kinds of them, or extras. */
  forget() {
    this.#builtFrom = "";
  }
  /** The faders in the scene's order, as on the APC, then the others. */
  #build(scene) {
    const target = liveTarget(this.#show, scene);
    this.#shown = [];
    this.#additions = this.#controls.extrasOfScene(scene);
    const make = (param) => {
      const extras = this.#controls.extrasOfControl(scene, param);
      const control = this.#controls.create(param, target, extras.map(({ element }) => element));
      if (!control) return [];
      this.#withMenu(control.element, scene, param);
      this.#shown.push(control);
      this.#additions.push(...extras);
      return [control.element];
    };
    const under = this.#additions.map(({ element }) => element);
    const camera = this.#controls.createCamera(scene, target);
    const params = scene.params.filter((param) => !camera?.names.has(param.name));
    const faders = params.filter(hasFader).flatMap(make);
    if (camera) {
      this.#shown.push(camera.control);
      faders.push(camera.control.element);
    }
    const others2 = params.filter((param) => !hasFader(param)).flatMap(make);
    const isEmpty = !under.length && scene.params.every((param) => param.name === INTENSITY);
    this.#body.replaceChildren(html2`<div class="controls scene-strip__controls">${faders}</div>`, ...under, ...isEmpty ? [html2`<p class="scene-strip__note">${whyEmpty(scene)}</p>`] : []);
    this.#head.showOthers(others2);
  }
  /** A tap on the control's name opens its menu, if extensions put something in it. */
  #withMenu(element, scene, param) {
    const name = element.querySelector(".control__name");
    if (!name || !this.#controls.menuOf(scene, param).length) return;
    name.classList.add("control__name--menu");
    name.addEventListener("click", (event) => {
      event.stopPropagation();
      this.#openMenu(name, this.#controls.menuOf(scene, param));
    });
  }
  /** Eight of the scene's faders are the APC's, while that plays this scene: the first, or the next while its Shift is
   *  held. */
  #markFaders(scene, controller) {
    const plays = !!controller.device && controller.selected === scene.id;
    const faders = this.#shown.flatMap(({ fader: fader2 }) => fader2 ?? []);
    faders.forEach((fader2, k) => {
      const onApc = k - controller.firstColumn;
      const isOnApc = plays && onApc >= 0 && onApc < APC_FADERS;
      fader2.mark(isOnApc && controller.faders[onApc] || null, onApc + 1);
    });
  }
};
function whyEmpty(scene) {
  if (scene.kind !== "cables") return "No controls.";
  if (!scene.paramsKnown) return "Its variables show here once it has loaded (cue it).";
  return "No controls: this patch has no variables. Add them in the editor (Ops.Vars.VarSetNumber / Bool / String) and read them where needed.";
}

// src/extensions/scene-strip/scene-strip.ts
var KEPT3 = "cn-sel";
var sceneStrip = {
  id: "scene-strip",
  activate({ show: show2, window: window3, actions, controls, subscriptions }) {
    selectLast(show2);
    const view = new StripView(show2, controls, (anchor, items) => {
      const flyout = window3.openFlyout(anchor, controlMenu(items, () => window3.closeFlyout()));
      flyout?.place();
    });
    const draw = () => {
      if (view.draw()) window3.fitRows();
    };
    const drawAgain = () => {
      view.forget();
      draw();
    };
    subscriptions.push(
      window3.addTo("desk", view.element, 10),
      show2.onDidChange(["show", "controls", "live", "timelines"], draw),
      show2.onDidChange(["show"], () => keepSelection(show2)),
      controls.onDidRegister(drawAgain),
      actions.register("scene-strip.deselect", () => selectScene(show2, null)),
      actions.registerKey({ key: "escape", action: "scene-strip.deselect", when: () => window3.takesShowKeys && !!selectedScene(show2.state) })
    );
    draw();
  }
};
function selectLast(show2) {
  const last = kept(KEPT3);
  if (last && !show2.state.show.selected) selectScene(show2, last);
  else keepSelection(show2);
}
function keepSelection(show2) {
  const { selected } = show2.state.show;
  if (kept(KEPT3) !== selected) keep(KEPT3, selected);
}

// src/extensions/setup-mode/setup-mode.ts
var setupMode = {
  id: "setup-mode",
  activate({ show: show2, window: window3, subscriptions }) {
    const set = (mode) => show2.change(MODE, mode, { do: "setMode", mode });
    const lock = lockSwitch((open2) => set(open2 ? "setup" : "show"));
    let drawn = null;
    const draw = () => {
      const { mode } = show2.state.show;
      lock.element.hidden = mode !== "setup" && !window3.needsSetup;
      if (mode === drawn) return;
      drawn = mode;
      lock.show(mode === "setup");
      window3.lockScreens(mode !== "setup");
    };
    subscriptions.push(window3.addTo("topbar", lock.element, 95), window3.onDidPressLocked(lock.lightUp), window3.onDidChangeScreen(draw), show2.onDidChange(["show"], draw));
    draw();
  }
};
function lockSwitch(change) {
  let isOpen = false;
  const element = html2`<button class="lock-switch" role="switch" aria-label="Unlock" onclick=${() => change(!isOpen)}>
    <span class="lock-switch__side">Lock</span>
    <span class="lock-switch__side lock-switch__side--unlock">Unlock</span>
  </button>`;
  const dark = () => element.classList.remove("lock-switch--wanted");
  element.addEventListener("animationend", dark);
  return {
    element,
    show(open2) {
      isOpen = open2;
      element.classList.toggle("lock-switch--open", open2);
      element.setAttribute("aria-checked", String(open2));
      dark();
    },
    /** Somebody pressed what is locked: here it opens. */
    lightUp() {
      dark();
      void element.offsetWidth;
      element.classList.add("lock-switch--wanted");
    }
  };
}
var MODE = {
  key: "mode",
  of: (state) => state.show.mode,
  with: (state, mode) => ({ ...state, show: { ...state.show, mode } })
};

// src/extensions/show-menu/dsk-panel.ts
function dskPanel(show2) {
  const element = html2`<div></div>`;
  const draw = () => morphChildren(element, show2.activeMe.dsks.map((dsk, index) => dskBox(show2, dsk, index)));
  return { element, draw };
}
function dskBox(show2, dsk, index) {
  const source = dsk.source ? nameOf(show2.state, dsk.source) : "no source";
  return html2`<div class="dsk">
    <div class="dsk__title">DSK ${index + 1} · <b class="dsk__source">${source}</b>${status(dsk)}</div>
    <div class="dsk__level"><div class="dsk__level-bar" style=${{ width: `${dsk.level * 100}%` }}></div></div>
    ${stepper(`${dsk.rate.toFixed(2)} s`, { less: () => show2.sendToDsk(index, { do: "rateDown" }), more: () => show2.sendToDsk(index, { do: "rateUp" }) })}
  </div>`;
}
function status({ level, tie }) {
  if (level > 0) return html2`<span class="dsk__status dsk__status--on-air">ON AIR</span>`;
  return tie ? html2`<span class="dsk__status dsk__status--armed">ARMED</span>` : null;
}

// src/extensions/show-menu/log-view.ts
var LogView = class {
  element = html2`<div class="menu-log"></div>`;
  show(lines2) {
    const text = lines2.join("\n");
    if (this.element.textContent === text) return;
    const { scrollTop, clientHeight, scrollHeight } = this.element;
    const wasAtEnd = scrollTop + clientHeight >= scrollHeight - 4;
    this.element.textContent = text;
    if (wasAtEnd) this.scrollToEnd();
  }
  scrollToEnd() {
    this.element.scrollTop = this.element.scrollHeight;
  }
};

// src/extensions/show-menu/model/window-change.ts
function toggleWindow(state) {
  const me = state.live.mes[state.show.activeMe];
  const command = { do: "showWindow", me: state.show.activeMe, open: !me.windowOpen };
  const interruption = me.windowOpen ? asked(me, `Close the output window of ${me.name}?`, "Its picture is gone from that display.", "close") : null;
  return { command, interruption };
}
function toggleFullScreen(state) {
  const me = state.live.mes[state.show.activeMe];
  const on = !(me.windowOpen && me.windowFullScreen);
  const command = { do: "fullscreen", me: state.show.activeMe, on };
  const what = on ? "full screen" : "a window";
  const interruption = me.windowOpen ? asked(me, `Output window of ${me.name} as ${what}?`, "Its picture moves on that display; it is black there for a moment.", on ? "full screen" : "window") : null;
  return { command, interruption };
}
function asked(me, question, effect, confirm) {
  if (!isSeen3(me)) return null;
  return { question, effects: [effect], onAir: [me.name], confirm };
}
function isSeen3(me) {
  return (me.program !== null || me.dsks.some(({ onAir }) => onAir)) && !me.fadeToBlack?.on;
}

// src/extensions/show-menu/show-menu.ts
var showMenu = {
  id: "show-menu",
  activate(context) {
    links(context);
    dsks(context);
    switches(context);
    windowButtons2(context);
    log(context);
  }
};
function links({ show: show2, window: window3, subscriptions }) {
  const element = html2`<div class="menu-pair"><a class="menu-pair__link" href="/edit" target="_blank">editor ↗</a></div>`;
  const draw = () => void (element.hidden = !show2.state.show.editor);
  subscriptions.push(window3.addTo("menu", element, 10), show2.onDidChange(["show"], draw));
  draw();
}
function dsks({ show: show2, window: window3, subscriptions }) {
  const panel = dskPanel(show2);
  const drawWhenSeen = () => {
    if (panel.element.isConnected) panel.draw();
  };
  subscriptions.push(window3.addTo("menu", panel.element, 30), show2.onDidChange(["show", "live"], drawWhenSeen), window3.onDidOpenMenu(panel.draw));
}
function switches({ show: show2, window: window3, subscriptions }) {
  const reload = html2`<button class="toggle" onclick=${() => show2.send({ do: "setEditorReload", reload: show2.state.show.editorReload === "program" ? "preview" : "program" })}>reload on air after save</button>`;
  const draw = () => {
    const { editor, scenes, editorReload } = show2.state.show;
    reload.hidden = !editor && scenes.every((scene) => scene.kind === "cables");
    reload.classList.toggle("toggle--on", editorReload === "program");
  };
  subscriptions.push(window3.addTo("menu", reload, 50), show2.onDidChange(["show"], draw));
  draw();
}
function windowButtons2({ show: show2, window: window3, actions, subscriptions }) {
  const change = async (of2) => {
    if (show2.state.show.mode !== "setup") return window3.showMessage("Output windows: unlock first.");
    const { command, interruption } = of2(show2.state);
    if (interruption && !await confirmInterruption(document.body, interruption)) return;
    show2.send(command);
  };
  const things = [
    { label: "output window", key: "o", action: "show-menu.outputWindow", setup: true, act: () => void change(toggleWindow) },
    { label: "full screen", key: "f", action: "show-menu.fullscreen", setup: true, act: () => void change(toggleFullScreen) },
    { label: "rescan", key: "s", action: "show-menu.rescan", setup: false, act: () => show2.send({ do: "rescan" }) }
  ];
  const buttons2 = things.map(({ label: label3, action }) => html2`<button class="menu-pair__button" onclick=${() => actions.run(action)}>${label3}</button>`);
  const draw = () => {
    const locked = show2.state.show.mode !== "setup";
    things.forEach(({ setup }, k) => buttons2[k].disabled = setup && locked);
  };
  subscriptions.push(
    window3.addTo("menu", html2`<div class="menu-pair">${buttons2}</div>`, 51),
    ...things.map(({ action, act }) => actions.register(action, act)),
    ...things.map(({ key, action }) => actions.registerKey({ key, action, when: () => window3.takesShowKeys })),
    show2.onDidChange(["show"], draw)
  );
  draw();
}
function log({ show: show2, window: window3, subscriptions }) {
  const view = new LogView();
  const draw = () => view.show(show2.state.log);
  subscriptions.push(window3.addTo("menu", view.element, 70), show2.onDidChange(["log"], draw), window3.onDidOpenMenu(() => view.scrollToEnd()));
  draw();
}

// src/extensions/show-setup/model/show-setup-model.ts
var NOT_REACHABLE2 = "the switcher is not reachable";
var ShowSetupModel = class {
  #server;
  #changed = new EventEmitter();
  #setup = null;
  #message = "";
  #isBusy = false;
  constructor(server) {
    this.#server = server;
  }
  /** Null: not known yet. */
  get setup() {
    return this.#setup;
  }
  /** What happened last. */
  get message() {
    return this.#message;
  }
  /** Something was sent and is not answered yet. */
  get isBusy() {
    return this.#isBusy;
  }
  onDidChange = this.#changed.event;
  async load() {
    try {
      this.#setup = await this.#server.load();
      this.#message = "";
    } catch {
      this.#message = NOT_REACHABLE2;
    }
    this.#changed.fire();
  }
  /** True: done, and the folders are loaded again. */
  async addGroup(group) {
    const { ok } = await this.#ask(() => this.#server.addGroup(group), failed);
    if (ok) await this.load();
    return ok;
  }
  /** The show in `folder` if it can be opened; else the message says why not. */
  async find(folder) {
    return (await this.#ask(() => this.#server.find(folder), (error) => ({ show: null, error }))).show;
  }
  /** The switcher ends and starts again with the show; the connection loads the page anew then. */
  async open({ name, folder }) {
    const { ok } = await this.#ask(() => this.#server.open(folder), failed);
    if (ok) this.#say(`${name} opens; this page comes back by itself. If it does not, look at the computer.`);
    return ok;
  }
  /** One question at a time; its error becomes the message. */
  async #ask(ask, unreachable) {
    this.#isBusy = true;
    this.#say("");
    const reply = await ask().catch(() => unreachable(NOT_REACHABLE2));
    this.#isBusy = false;
    this.#say(reply.error ?? "");
    return reply;
  }
  #say(message) {
    this.#message = message;
    this.#changed.fire();
  }
};
function failed(error) {
  return { ok: false, error };
}

// src/extensions/show-setup/model/interruptions.ts
function openInterruption(state, current, { name, mes: mes2, scenes }) {
  return {
    question: `Open ${name} instead of ${current}?`,
    effects: [
      "The switcher starts again: every output of every ME is black for some seconds, and this page waits for it.",
      `${name} has ${count(mes2.length, "ME")} (${mes2.join(", ")}) and ${count(scenes, "scene")}. It opens as it was left.`,
      `If it does not start, ${current} comes back by itself.`
    ],
    onAir: state.live.mes.filter((me) => shown2(me).length > 0).map(({ name: me }) => me),
    confirm: `open ${name}`
  };
}
function shown2({ program, dsks: dsks2, fadeToBlack }) {
  if (fadeToBlack?.on) return [];
  return [program?.scene, ...dsks2.filter(({ onAir }) => onAir).map(({ source }) => source)].filter((scene) => typeof scene === "string");
}
function count(number2, what) {
  return `${number2} ${what}${number2 === 1 ? "" : "s"}`;
}

// src/extensions/show-setup/tablet.ts
function tablet({ qrCode, addresses }) {
  if (!addresses.length) {
    return html2`<p class="show-setup__hint">no network</p>`;
  }
  return html2`<div class="show-setup__tablet">
    ${qrCode ? html2`<img class="show-setup__code" alt=${`QR code of ${addresses[0]}`} src=${`data:image/svg+xml,${encodeURIComponent(qrCode)}`}>` : null}
    <div>
      ${addresses.map((address) => html2`<p class="show-setup__path">${address}</p>`)}
    </div>
  </div>`;
}

// src/extensions/show-setup/show-setup-view.ts
var ShowSetupView = class {
  #model;
  #show;
  #rows = html2`<div></div>`;
  element = html2`<div class="show-setup">${this.#rows}</div>`;
  /** How a tablet gets here: also while the show is locked. */
  tablet = html2`<div class="show-setup" data-always-open></div>`;
  #subscription;
  /** Called before the switcher starts again with another show. */
  #leaving;
  constructor(model, show2, leaving) {
    this.#model = model;
    this.#show = show2;
    this.#leaving = leaving;
    this.#subscription = model.onDidChange(() => this.#draw());
  }
  /** No question stays over the page. */
  closeDialogs() {
    for (const dialog of this.element.querySelectorAll("dialog")) dialog.close();
  }
  dispose() {
    this.closeDialogs();
    this.#subscription.dispose();
  }
  #draw() {
    const { setup, message } = this.#model;
    const said = html2`<div class="show-setup__message" role="status">${message}</div>`;
    if (!setup) return morphChildren(this.#rows, said);
    morphChildren(this.#rows, [
      ...setup.note ? [html2`<p class="show-setup__note">${setup.note}</p>`] : [],
      ...setup.configFile && setup.unused.length ? [row4("New scenes", this.#unused(setup))] : [],
      row4("Files", files(setup)),
      row4("Another show", this.#shows(setup)),
      said
    ]);
    morphChildren(this.tablet, row4("Pair a tablet", [tablet(setup)]));
  }
  /** The folders with scenes that lie beside the show's own but are not in it. */
  #unused({ unused }) {
    const add2 = ({ name, folder }) => void this.#model.addGroup({ name, folder });
    return unused.map((folder) => html2`<div class="show-setup__line" id=${`folder-${folder.folder}`}>
      <div><b>${folder.name}</b><div class="show-setup__path">${folder.folder}/ · ${count(folder.scenes, "scene")}</div></div>
      <button class="show-setup__button" disabled=${this.#model.isBusy} onclick=${() => add2(folder)}>add</button>
    </div>`);
  }
  #shows({ shows: shows2 }) {
    const button3 = (label3, act) => html2`<button class="show-setup__button" disabled=${this.#model.isBusy} onclick=${act}>${label3}</button>`;
    const line = ({ name, folder }) => html2`<div class="show-setup__line" id=${`show-${folder}`}>
      <div><b>${name}</b><div class="show-setup__path">${folder}</div></div>${button3("open…", () => void this.#open(folder))}
    </div>`;
    const openTyped = () => {
      const { value } = this.element.querySelector(".show-setup__folder");
      if (value.trim()) void this.#open(value);
    };
    const onEnter = (event) => {
      if (event.key === "Enter") openTyped();
    };
    const field = html2`<div class="show-setup__line" id="typed-show">
      <input class="field show-setup__folder" placeholder="or its folder: ~/shows/party" aria-label="folder of another show" autocapitalize="off" autocorrect="off" spellcheck="false" onkeydown=${onEnter}>${button3("open…", openTyped)}
    </div>`;
    return [...shows2.map(line), field];
  }
  /** The show there is checked, then asked about, then opened. */
  async #open(folder) {
    const found2 = await this.#model.find(folder);
    if (!found2 || !await confirmInterruption(this.element, openInterruption(this.#show.state, this.#model.setup.name, found2))) return;
    if (await this.#model.open(found2)) this.#leaving();
  }
};
function row4(label3, content) {
  return html2`<section class="show-setup__row"><h3 class="show-setup__label">${label3}</h3><div>${content}</div></section>`;
}
function files({ folder, configFile, stateFile, logFile }) {
  const list3 = [
    ["Show", folder],
    ["MEs, outputs, folders", configFile],
    ["Looks, presets, order", stateFile],
    ["Log", logFile]
  ];
  return [html2`<dl class="show-setup__files">${list3.map(([what, path]) => path ? html2`<div class="show-setup__file"><dt>${what}</dt><dd class="show-setup__path">${path}</dd></div>` : null)}</dl>`];
}

// src/extensions/show-setup/show-setup.ts
var showSetup = {
  id: "show-setup",
  activate({ show: show2, window: window3, subscriptions }) {
    const model = new ShowSetupModel({
      load: () => getJson("/api/show"),
      addGroup: (group) => postJson("/api/show/groups", group),
      find: (folder) => postJson("/api/show/find", folder),
      open: (folder) => postJson("/api/show/open", folder)
    });
    const address = location.pathname + location.search;
    const view = new ShowSetupView(model, show2, () => history.replaceState(null, "", `${address}#${SHOW}`));
    if (location.hash === `#${SHOW}`) history.replaceState(null, "", address);
    const follow2 = () => {
      if (window3.screen === SHOW) void model.load();
      else view.closeDialogs();
    };
    subscriptions.push(view, window3.addTo("show", view.element, 20), window3.addTo("show", view.tablet, 30), window3.onDidChangeScreen(follow2));
    follow2();
  }
};

// src/extensions/speed-editor/model/input-changes.ts
var DEGREES_PER_STEP = 8;
function changes(before, now) {
  const keys4 = Object.keys(now.presses).sort();
  const pressed = keys4.flatMap((key) => Array(Math.max(0, (now.presses[key] ?? 0) - (before.presses[key] ?? 0))).fill(key));
  return { pressed, steps: (now.jog - before.jog) / DEGREES_PER_STEP };
}

// src/extensions/speed-editor/model/wheel-gear.ts
var GEAR = {
  /** turned slower than this (steps a second) a step is one step: a frame, a beat */
  accelerateFrom: 10,
  /** the most steps one step of the wheel makes when it is turned fast */
  most: 8,
  /** how steeply it gets faster (the gain grows as the speed to this power) */
  steepness: 1.5,
  /** turned slower than this (steps a second) it is slow: with SNAP the playhead holds at edits */
  slowBelow: 6,
  /** a turn after a pause this long (s) starts slow */
  pause: 0.3
};
var SHUTTLE = {
  /** closer to the middle than this (degrees) it stands still */
  deadDegrees: 3,
  /** at this angle (degrees) it plays at the speed of playing */
  normalAt: 35,
  /** every this many degrees more it goes twice as fast (less: half); the wheel says at most 90° */
  doublingDegrees: 9,
  slowest: 0.25,
  fastest: 64
};
function paced(pace, steps2, at) {
  const seconds2 = pace ? (at - pace.at) / 1e3 : Infinity;
  if (!pace || seconds2 >= GEAR.pause) return { stepsPerSecond: Math.abs(steps2) / GEAR.pause, at };
  const now = Math.abs(steps2) / Math.max(seconds2, 0.015);
  return { stepsPerSecond: (now + pace.stepsPerSecond) / 2, at };
}
function gain(pace) {
  const rate = pace?.stepsPerSecond ?? 0;
  return Math.max(1, Math.min(GEAR.most, (rate / GEAR.accelerateFrom) ** GEAR.steepness));
}
function isSlow(pace) {
  return (pace?.stepsPerSecond ?? 0) < GEAR.slowBelow;
}
function shuttleSpeed(position) {
  const degrees = Math.abs(position) / QUARTER_TURN_UNITS * 90;
  if (degrees < SHUTTLE.deadDegrees) return 0;
  const speed = 2 ** ((degrees - SHUTTLE.normalAt) / SHUTTLE.doublingDegrees);
  return Math.sign(position) * Math.max(SHUTTLE.slowest, Math.min(SHUTTLE.fastest, speed));
}

// src/extensions/speed-editor/model/key-map.ts
var DOUBLE_MS = 400;
var START = { navigation: "jog", editing: null, last: null, doubled: null, waiting: null, halted: false };
var call = (action, ...args) => ({ action: `timeline.${action}`, args });
var runs = (...calls) => () => ({ run: calls });
var navigate = (navigation) => (deck) => ({ deck: { ...deck, navigation, halted: false } });
var stopPlay = (deck, shuttle) => isShuttling(deck, shuttle) ? { deck: { ...deck, halted: true } } : { run: [call("play")] };
var cam = (column) => runs(call("pickSource", column));
var KEYS = {
  source: runs(call("sourceMode", true)),
  timeline: runs(call("sourceMode", false)),
  shuttle: navigate("shuttle"),
  jog: navigate("jog"),
  scroll: navigate("scroll"),
  in: runs(call("markIn")),
  out: runs(call("markOut")),
  escape: runs(call("clearMarks")),
  stopPlay,
  cut: runs(call("cut")),
  dissolve: runs(call("dissolve")),
  transition: runs(call("dissolve")),
  smoothCut: runs(call("smoothCut")),
  split: runs(call("splitOrJoin")),
  rippleDelete: runs(call("rippleDelete")),
  snap: runs(call("snap")),
  fullView: runs(call("fullView")),
  closeUp: runs(call("fitSelected")),
  smartInsert: runs(call("putSource", "smartInsert")),
  append: runs(call("putSource", "append")),
  rippleOverwrite: runs(call("putSource", "rippleOverwrite")),
  sourceOverwrite: runs(call("putSource", "sourceOverwrite")),
  placeOnTop: runs(call("putSource", "placeOnTop")),
  // (Resolve's live overwrite records what is live at the playhead: here the camera as it is now)
  liveOverwrite: runs(call("keyCamera")),
  cam1: cam(0),
  cam2: cam(1),
  cam3: cam(2),
  cam4: cam(3),
  cam5: cam(4),
  cam6: cam(5),
  cam7: cam(6),
  cam8: cam(7),
  cam9: cam(8)
};
var DOUBLES = {
  escape: runs(call("undo")),
  // (the first press turned the full view; the review shows it whole by itself)
  fullView: runs(call("fullView"), call("review")),
  in: runs(call("clearMark", "in")),
  out: runs(call("clearMark", "out")),
  transitionDuration: runs(call("setTransition")),
  closeUp: runs(call("fitAll"))
};
var WAITS = ["split"];
var HELD = {
  trimIn: ["trimIn", "trimIn"],
  trimOut: ["trimOut", "trimOut"],
  roll: ["roll", "slide"],
  slipSource: ["slipSource", "slipSource"],
  slipDestination: ["slipDestination", "slipDestination"],
  transitionDuration: ["transitionDuration", "transitionDuration"],
  split: [null, "move"]
};
function follow(deck, happened) {
  const pressed = happened.pressed.reduce((now, key) => pressedOnce(now, key, happened), { deck, run: [] });
  const editing = editOf(happened.held, pressed.deck.doubled);
  const turned2 = editing ?? deck.editing;
  const run = [...pressed.run];
  if (editing && editing !== deck.editing) run.push(...deck.editing ? [call("endWheelEdit")] : [], call("holdWheelEdit", editing));
  if (happened.steps) run.push(...turn(pressed.deck, turned2, happened));
  if (deck.editing && editing !== deck.editing && !editing) run.push(call("endWheelEdit"));
  const halted = pressed.deck.halted && Math.abs(shuttleSpeed(happened.shuttle)) > 0;
  return { deck: { ...pressed.deck, editing, halted }, run };
}
function settle(deck, at) {
  const { waiting } = deck;
  if (!waiting || at - waiting.at < DOUBLE_MS) return { deck, run: [] };
  const step = KEYS[waiting.key]?.(deck, 0) ?? {};
  return { deck: { ...step.deck ?? deck, waiting: null }, run: step.run ?? [] };
}
function wheelOf(deck) {
  return deck.navigation === "shuttle" && !deck.editing ? "absolute" : "relative";
}
function shuttling(deck, shuttle) {
  return isShuttling(deck, shuttle) ? shuttleSpeed(shuttle) : 0;
}
function isShuttling(deck, shuttle) {
  return deck.navigation === "shuttle" && !deck.editing && !deck.halted && shuttleSpeed(shuttle) !== 0;
}
function pressedOnce({ deck, run }, key, { at, shuttle }) {
  const isDouble = isSecondPress(deck, key, at);
  const marked = { ...deck, last: isDouble ? null : { key, at }, doubled: isDouble ? key : null, waiting: null };
  const waits = WAITS.includes(key);
  if (!isDouble && waits) return { deck: { ...marked, waiting: { key, at } }, run };
  const step = stepOf(key, isDouble, waits)?.(marked, shuttle);
  return { deck: step?.deck ?? marked, run: [...run, ...step?.run ?? []] };
}
function isSecondPress({ last }, key, at) {
  return last?.key === key && at - last.at <= DOUBLE_MS;
}
function stepOf(key, isDouble, waits) {
  if (!isDouble) return KEYS[key];
  return DOUBLES[key] ?? (waits ? void 0 : KEYS[key]);
}
function editOf(held, doubled) {
  for (const key of held) {
    const edits2 = HELD[key];
    const edit = edits2?.[key === doubled ? 1 : 0];
    if (edit) return edit;
  }
  return null;
}
function turn(deck, editing, { steps: steps2, pace }) {
  const geared = steps2 * gain(pace);
  if (editing) return [call("wheelEdit", editing, geared)];
  if (deck.navigation === "shuttle") return [];
  return [call("nudge", geared, deck.navigation === "scroll", isSlow(pace))];
}

// src/extensions/speed-editor/model/battery.ts
var LOW_BATTERY = 15;
function batteryText({ link, battery }) {
  if (link !== "bluetooth" || !battery) return "";
  return `${battery.level} %${battery.charging ? " ⚡" : ""}`;
}
function isLow({ link, battery }) {
  return link === "bluetooth" && !!battery && !battery.charging && battery.level < LOW_BATTERY;
}

// src/extensions/speed-editor/model/lights.ts
var CAMS2 = ["cam1", "cam2", "cam3", "cam4", "cam5", "cam6", "cam7", "cam8", "cam9"];
function lights(deck, facts4) {
  if (!facts4?.isOpen) return [];
  const column = facts4.source?.column;
  return [
    ...deck.editing === null ? [deck.navigation] : [],
    ...facts4.snaps ? ["snap"] : [],
    ...facts4.cut ? [facts4.cut] : [],
    ...column != null && column < CAMS2.length ? [CAMS2[column]] : []
  ];
}

// src/extensions/speed-editor/speed-editor.ts
var STILL_HERE_MS = 1e3;
var TICK_MS2 = 50;
var WHEEL_NAMES = {
  shuttle: "SHTL",
  jog: "JOG",
  scroll: "SCRL",
  trimIn: "TRIM IN",
  trimOut: "TRIM OUT",
  roll: "ROLL",
  slide: "SLIDE",
  slipSource: "SLIP SRC",
  slipDestination: "SLIP DEST",
  transitionDuration: "TRANS DUR",
  move: "MOVE"
};
var speedEditor = {
  id: "speed-editor",
  activate({ show: show2, window: window3, actions, subscriptions }) {
    const desk = new SpeedEditorDesk(show2, actions);
    const chip = html2`<span class="speed-editor" title="Speed Editor" hidden></span>`;
    const draw = () => {
      desk.follow();
      chip.hidden = !desk.isHeld;
      const battery = batteryText(show2.state.live.speedEditor.input);
      const { editing, navigation } = desk.deck;
      chip.textContent = desk.isHeld ? [desk.isSource ? "SOURCE" : "TIMELINE", WHEEL_NAMES[editing ?? navigation], battery].filter(Boolean).join(" · ") : "";
      chip.classList.toggle("speed-editor--low", desk.isHeld && isLow(show2.state.live.speedEditor.input));
    };
    const take = () => desk.take();
    document.addEventListener("pointerdown", take, true);
    document.addEventListener("keydown", take, true);
    const timers = [setInterval(() => desk.sayStillHere(), STILL_HERE_MS), setInterval(() => desk.tick(TICK_MS2 / 1e3), TICK_MS2)];
    subscriptions.push(
      window3.addTo("topbar", chip, 70),
      show2.onDidChange(["live"], draw),
      window3.onDidChangeScreen(() => {
        desk.take();
        draw();
      }),
      new Disposable(() => {
        timers.forEach(clearInterval);
        document.removeEventListener("pointerdown", take, true);
        document.removeEventListener("keydown", take, true);
      })
    );
    draw();
  }
};
var SpeedEditorDesk = class {
  #show;
  #actions;
  /** This page's name for the show: made up once. */
  #page = Math.random().toString(36).slice(2, 12);
  #deck = START;
  #seen = null;
  #pace = null;
  #lit = null;
  constructor(show2, actions) {
    this.#show = show2;
    this.#actions = actions;
  }
  get deck() {
    return this.#deck;
  }
  /** The show says that this page has it, and it is connected. */
  get isHeld() {
    const view = this.#show.state.live.speedEditor;
    return view.page === this.#page && !!view.input.device;
  }
  get isSource() {
    return !!this.#facts()?.source;
  }
  /** What came from the device since the last state: done, if this page has it and a timeline open. */
  follow() {
    const { input, page } = this.#show.state.live.speedEditor;
    const facts4 = this.#facts();
    if (this.#seen && page === this.#page && facts4?.isOpen) this.#take(changes(this.#seen, input), input);
    this.#seen = input;
    this.#light(false);
  }
  /** The operator turned to this page: it takes the Speed Editor, if it has a timeline open. */
  take() {
    if (this.#show.state.live.speedEditor.page !== this.#page) this.#light(true);
  }
  sayStillHere() {
    this.#lit = null;
    this.#light(false);
  }
  /** `seconds` passed: a press that waited for a second one does its work; while shuttling the playhead goes on by itself. */
  tick(seconds2) {
    if (!this.isHeld || !this.#facts()?.isOpen) return;
    this.#apply(settle(this.#deck, performance.now()));
    const speed = shuttling(this.#deck, this.#seen?.shuttle ?? 0);
    if (speed) this.#run([{ action: "timeline.seekBy", args: [speed * seconds2] }]);
  }
  #take({ pressed, steps: steps2 }, input) {
    const at = performance.now();
    if (steps2) this.#pace = paced(this.#pace, steps2, at);
    this.#apply(follow(this.#deck, { pressed, held: input.held, steps: steps2, shuttle: input.shuttle, at, pace: this.#pace }));
  }
  #apply(next) {
    this.#deck = next.deck;
    this.#run(next.run);
    this.#light(false);
  }
  /** Runs the actions there are (the dissolves' may not be there yet). */
  #run(calls) {
    for (const { action, args } of calls) if (this.#actions.has(action)) this.#actions.run(action, ...args);
  }
  #facts() {
    let facts4 = null;
    this.#run([{ action: "timeline.facts", args: [(said) => facts4 = said] }]);
    return facts4;
  }
  /** Tells the show which keys light, when they changed or it is asked to (`take`: from another page). Only while this page has a
   *  timeline open on the Timelines screen, or had until now. */
  #light(take) {
    const facts4 = this.#facts();
    const isMine = this.#show.state.live.speedEditor.page === this.#page;
    const isOpen = !!facts4?.isOpen;
    if (!(isOpen || isMine && !take)) return;
    const keys4 = isOpen ? lights(this.#deck, facts4) : [];
    const wheel2 = isOpen ? wheelOf(this.#deck) : "relative";
    const said = JSON.stringify([keys4, wheel2]);
    if (!take && said === this.#lit) return;
    this.#lit = said;
    this.#show.send({ do: "speedEditorLights", page: this.#page, lights: keys4, wheel: wheel2, take });
  }
};

// src/extensions/sound-outputs/model/outputs.ts
var USUAL_CHANNELS = 8;
function withNewOutput(settings3) {
  const { outputs } = settings3;
  const last = outputs.at(-1);
  const id = Math.max(0, ...outputs.map((output2) => output2.id)) + 1;
  const output = { id, name: `Output ${id}`, device: last?.device ?? "", channel: (last?.channel ?? 0) + 1, level: 0, role: last?.role ?? "pa" };
  return { ...settings3, outputs: [...outputs, output] };
}
function withoutOutput(settings3, id) {
  return { ...settings3, outputs: settings3.outputs.filter((output) => output.id !== id) };
}
function withOutput(settings3, id, change) {
  return { ...settings3, outputs: settings3.outputs.map((output) => output.id === id ? { ...output, ...change } : output) };
}
function deviceChoices({ devices: devices2 }, device) {
  const there = devices2.map(({ name, channels }) => ({ value: name, label: `${name} (${channels} channels)` }));
  const isKnown = device === "" || devices2.some(({ name }) => name === device);
  return [{ value: "", label: "the system's output" }, ...there, ...isKnown ? [] : [{ value: device, label: `${device} (not there)` }]];
}
function channelChoices({ devices: devices2 }, { device, channel }) {
  const there = devices2.find(({ name }) => name === device)?.channels ?? USUAL_CHANNELS;
  const channels = Array.from({ length: there }, (_, k) => k + 1);
  return channel > there ? [...channels, channel] : channels;
}

// src/extensions/sound-outputs/sound-outputs-view.ts
var LEVELS = { min: -60, max: 12 };
var ROLES = [
  { value: "pa", label: "PA" },
  { value: "monitor", label: "Monitor" }
];
var SoundOutputsView = class {
  #content = html2`<div class="sound-outputs__content"></div>`;
  element = html2`<section class="sound-outputs"><h3 class="sound-outputs__title">Sound of the songs</h3>${this.#content}</section>`;
  #act;
  /** As last drawn: what a field changes is changed in this. */
  #settings = { outputs: [], delay: 0 };
  constructor(act) {
    this.#act = act;
  }
  draw({ settings: settings3, now }) {
    this.#settings = settings3;
    const button3 = (label3, act) => html2`<button class="sound-outputs__button" onclick=${act}>${label3}</button>`;
    morphChildren(this.#content, [
      ...settings3.outputs.map((output) => this.#line(output, now)),
      html2`<div class="sound-outputs__actions">${button3("+ output", () => this.#act.change(withNewOutput(this.#settings)))}${button3("find devices", () => this.#act.findDevices())}</div>`,
      this.#delay(settings3.delay),
      ...now.warnings.map((warning2) => html2`<p class="sound-outputs__warning">${warning2}</p>`)
    ]);
  }
  #line(output, now) {
    const { id, name, device, channel, level, role } = output;
    const set = (change) => this.#act.change(withOutput(this.#settings, id, change));
    const chosen = (event) => event.target.value;
    const slider = numberInput(LEVELS, level, (value) => set({ level: Math.round(value * 2) / 2 }));
    slider.setAttribute("aria-label", `level of ${name}`);
    return html2`<div class="sound-outputs__line" id=${`sound-output-${id}`}>
      ${nameField(name, `Output ${id}`, (typed) => set({ name: typed || `Output ${id}` }))}
      <select class="sound-outputs__select" aria-label=${`role of ${name}`} title="what it carries" onchange=${(event) => set({ role: chosen(event) })}>
        ${ROLES.map(({ value, label: label3 }) => html2`<option value=${value} selected=${value === role}>${label3}</option>`)}
      </select>
      <select class="sound-outputs__select" aria-label=${`device of ${name}`} onchange=${(event) => set({ device: chosen(event) })}>
        ${deviceChoices(now, device).map(({ value, label: label3 }) => html2`<option value=${value} selected=${value === device}>${label3}</option>`)}
      </select>
      <select class="sound-outputs__select" aria-label=${`channel of ${name}`} onchange=${(event) => set({ channel: Number(chosen(event)) })}>
        ${channelChoices(now, output).map((each) => html2`<option value=${each} selected=${each === channel}>channel ${each}</option>`)}
      </select>
      <label class="sound-outputs__level">${slider}<span class="sound-outputs__value">${level.toFixed(1)} dB</span></label>
      <button class="sound-outputs__button" aria-label=${`test sound on ${name}`} disabled=${role === "monitor"} title=${role === "monitor" ? "PA only" : null} onclick=${() => this.#act.test(id)}>test sound</button>
      <button class="sound-outputs__button" aria-label=${`remove ${name}`} title="songs are not heard here any more" onclick=${() => this.#act.change(withoutOutput(this.#settings, id))}>remove</button>
    </div>`;
  }
  #delay(delay) {
    const changed = (event) => {
      const typed = parseFloat(event.target.value);
      if (Number.isFinite(typed)) this.#act.change({ ...this.#settings, delay: typed });
    };
    return html2`<div class="sound-outputs__delay"><label class="sound-outputs__delay-field">Delay <input class="field sound-outputs__number" type="number" step="5" min="-500" max="1000" value=${delay} title="the sound later, when the wall shows the picture late (below 0: earlier)" onchange=${changed}> ms</label><button class="sound-outputs__button" title="with camera and microphone" onclick=${() => this.#act.measureDelay()}>measure</button></div>`;
  }
};

// src/extensions/sound-outputs/sound-outputs.ts
var soundOutputs = {
  id: "sound-outputs",
  activate({ show: show2, window: window3, actions, subscriptions }) {
    const view = new SoundOutputsView({
      change: (settings3) => show2.change(SETTINGS, settings3, { do: "setSoundOutputs", outputs: settings3 }),
      test: (output) => show2.send({ do: "testSound", output }),
      findDevices: () => show2.send({ do: "findSoundDevices" }),
      // (the extension that measures it, if it is there)
      measureDelay: () => actions.has(MEASURE) && actions.run(MEASURE)
    });
    const draw = () => {
      if (window3.screen === SHOW) view.draw(show2.state.sound);
    };
    const open2 = () => {
      if (window3.screen === SHOW) show2.send({ do: "findSoundDevices" });
      draw();
    };
    subscriptions.push(window3.addTo("show", view.element, 15), show2.onDidChange(["sound"], draw), window3.onDidChangeScreen(open2));
    draw();
  }
};
var MEASURE = "delay-measure.open";
var SETTINGS = {
  key: "soundOutputs",
  of: (state) => state.sound.settings,
  with: (state, settings3) => ({ ...state, sound: { ...state.sound, settings: settings3 } })
};

// src/extensions/timeline/model/tracks/room.ts
var ROUNDING = 1e-7;
var NOTHING2 = 1e-3;
function endOf({ start, length }) {
  return start + length;
}
function makingRoom(pieces, placed3, cut, taken) {
  return [...pieces.flatMap((piece) => besides(piece, placed3, cut, taken)), placed3].sort((a, b) => a.start - b.start);
}
function freeId(taken, like) {
  let id = like === void 0 ? Math.floor(Math.random() * 4294967295) : Math.imul(like, 2654435761) + 1 >>> 0;
  while (taken.has(id)) id = id + 1 >>> 0;
  return id;
}
function besides(piece, placed3, cut, taken) {
  if (endOf(piece) <= placed3.start + ROUNDING || piece.start >= endOf(placed3) - ROUNDING) return [piece];
  const before = placed3.start - piece.start > NOTHING2 ? [cut.endingAt(piece, placed3.start)] : [];
  if (endOf(piece) - endOf(placed3) <= NOTHING2) return before;
  const after = cut.startingAt(piece, endOf(placed3));
  if (!before.length) return [after];
  const id = freeId(taken, piece.id);
  taken.add(id);
  return [...before, { ...after, id }];
}

// src/extensions/timeline/model/songs/songs.ts
var USUAL_BPM = 120;
function songStartingAt(song, start) {
  const by = start - song.start;
  return { ...song, start, from: Math.max(0, song.from + by), length: song.length - by };
}
function songEndingAt(song, end) {
  return { ...song, length: end - song.start };
}
var CUT = { startingAt: songStartingAt, endingAt: songEndingAt };
function findSong(timeline2, id) {
  return timeline2.songs.find((song) => song.id === id);
}
function songAt(timeline2, time) {
  return timeline2.songs.find((song) => time >= song.start && time < endOf(song));
}
function withSong(timeline2, song) {
  const others2 = timeline2.songs.filter((other) => other.id !== song.id);
  const taken = /* @__PURE__ */ new Set([...timeline2.songs.map(({ id }) => id), song.id]);
  return { ...timeline2, songs: makingRoom(others2, song, CUT, taken) };
}
function withoutSong(timeline2, id) {
  return { ...timeline2, songs: timeline2.songs.filter((song) => song.id !== id) };
}
function withChangedSong(timeline2, id, change) {
  return { ...timeline2, songs: timeline2.songs.map((song) => song.id === id ? change(song) : song) };
}
function splitSong(timeline2, id, time) {
  const song = findSong(timeline2, id);
  if (!song || time <= song.start + NOTHING2 || time >= endOf(song) - NOTHING2) return timeline2;
  return withSong(timeline2, { ...songStartingAt(song, time), id: freshSongId(timeline2, id) });
}
function freshSongId(timeline2, like) {
  return freeId(new Set(timeline2.songs.map((song) => song.id)), like);
}
function newSong(id, { file, seconds: seconds2, beat: beat2 }, start) {
  const grid2 = beat2 ? { ...beat2, pins: [] } : { bpm: USUAL_BPM, first: 0, pins: [] };
  return { id, file, start: Math.max(0, start), from: 0, length: seconds2 ?? 0, grid: grid2, parts: [] };
}
function isReady({ seconds: seconds2, looking }) {
  return seconds2 !== null && !looking;
}
function songEdits(before, after) {
  const removed = before.songs.filter((song) => !findSong(after, song.id)).map(({ id }) => ({ do: "removeSong", id }));
  const put = after.songs.filter((song) => !sameJson(findSong(before, song.id) ?? null, song)).map((song) => ({ do: "putSong", song }));
  return [...removed, ...put];
}

// src/extensions/timeline/model/tracks/tracks.ts
function sameTarget(a, b) {
  return a.me === b.me && (a.dsk ?? null) === (b.dsk ?? null);
}
function targetName(target) {
  return target.dsk === void 0 ? target.me : `${target.me} DSK ${target.dsk + 1}`;
}
function trackTargets(mes2, timeline2) {
  const known = mes2.flatMap((me) => [...me.dsks.map((_, dsk) => ({ me: me.name, dsk })), { me: me.name }]);
  const others2 = (timeline2?.tracks ?? []).filter((track) => track.clips.length && !known.some((target) => sameTarget(target, track.target)));
  return [...known, ...others2.map((track) => track.target)];
}
function clipsOn(timeline2, target) {
  return timeline2.tracks.find((track) => sameTarget(track.target, target))?.clips ?? [];
}
function allClips(timeline2) {
  return timeline2.tracks.flatMap((track) => track.clips);
}
function findClip(timeline2, id) {
  for (const { target, clips } of timeline2.tracks) {
    const clip = clips.find((other) => other.id === id);
    if (clip) return { clip, target };
  }
  return null;
}
function clipAt(timeline2, target, time) {
  return clipsOn(timeline2, target).find((clip) => time >= clip.start - ROUNDING && time < endOf(clip) - ROUNDING);
}
function endOfAll(timeline2) {
  return Math.max(0, ...[...allClips(timeline2), ...timeline2.songs].map(endOf));
}
function isRight(timeline2) {
  const follows2 = (clip, before) => !before || endOf(before) - clip.start <= ROUNDING;
  return timeline2.tracks.every(({ clips }) => clips.every((clip, k) => isRightClip(clip) && follows2(clip, clips[k - 1]) && isRightDissolve(clip, clips[k - 1])));
}
function isRightClip(clip) {
  const inOrder = (keyframes) => keyframes.every((keyframe, k) => k === 0 || keyframes[k - 1].at < keyframe.at);
  const areFadesRight = clip.fade >= 0 && clip.fadeOut >= 0 && clip.fade + clip.fadeOut <= clip.length + 1e-7;
  return clip.start >= 0 && clip.length > 0 && areFadesRight && fitsDissolve(clip) && Object.values(clip.keyframes ?? {}).every(inOrder);
}
function fitsDissolve(clip) {
  const dissolve = clip.dissolve ?? 0;
  return dissolve >= 0 && dissolve <= 2 * (clip.length - clip.fadeOut) + 1e-7 && !(dissolve > 0 && clip.fade > 0);
}
function isRightDissolve(clip, before) {
  const dissolve = clip.dissolve ?? 0;
  if (dissolve === 0) return true;
  if (!before || clip.start - endOf(before) >= 1e-3 || before.fadeOut > 0) return false;
  return before.fade + (before.dissolve ?? 0) / 2 + dissolve / 2 <= before.length + 1e-7;
}

// src/extensions/timeline/model/tracks/placing.ts
function withClip(timeline2, target, clip) {
  const rest = withoutClip(timeline2, clip.id);
  const taken = /* @__PURE__ */ new Set([...allClips(timeline2).map((other) => other.id), clip.id]);
  return withTrack(rest, target, (clips) => makingRoom(clips, clip, CUT2, taken));
}
function withoutClip(timeline2, id) {
  return { ...timeline2, tracks: timeline2.tracks.map((track) => ({ ...track, clips: track.clips.filter((clip) => clip.id !== id) })) };
}
function withTrack(timeline2, target, change) {
  const isThere = timeline2.tracks.some((track) => sameTarget(track.target, target));
  const tracks = isThere ? timeline2.tracks : [...timeline2.tracks, { target, clips: [] }];
  const changed = (track) => ({ ...track, clips: change(track.clips).sort((a, b) => a.start - b.start) });
  return { ...timeline2, tracks: tracks.map((track) => sameTarget(track.target, target) ? changed(track) : track) };
}
function split(timeline2, id, time) {
  const found2 = findClip(timeline2, id);
  if (!found2 || time <= found2.clip.start + NOTHING2 || time >= endOf(found2.clip) - NOTHING2) return timeline2;
  const second = { ...startingAt(found2.clip, time), id: freshId(timeline2, id) };
  return withClip(timeline2, found2.target, second);
}
function startingAt(clip, start) {
  const by = start - clip.start;
  if (by > 0 && clip.dissolve !== void 0) return startingAt(withoutDissolve(clip), start);
  const moved4 = Object.entries(clip.keyframes ?? {}).map(([name, keyframes]) => [name, keyframes.map((keyframe) => ({ ...keyframe, at: keyframe.at - by }))]);
  const length = clip.length - by;
  return { ...clip, start, length, fade: by > 0 ? 0 : clip.fade, fadeOut: Math.min(clip.fadeOut, length), keyframes: Object.fromEntries(moved4) };
}
function endingAt(clip, end) {
  const length = end - clip.start;
  const fade = Math.min(clip.fade, length);
  return { ...clip, length, fade, fadeOut: Math.min(clip.fadeOut, length - fade) };
}
function withoutDissolve(clip) {
  const { dissolve: _dissolve, ...rest } = clip;
  return rest;
}
var CUT2 = { startingAt, endingAt: (clip, end) => ({ ...endingAt(clip, end), fadeOut: 0 }) };
function freshId(timeline2, like) {
  return freeId(new Set(allClips(timeline2).map((clip) => clip.id)), like);
}

// src/extensions/timeline/model/tracks/dissolves.ts
var TOUCHING = 1e-3;
var STEPS_PER_BEAT = 4;
var DEFAULT_SECONDS = 1;
var SMOOTH_FRAMES = 2;
function dissolveOf(clip) {
  return clip.dissolve ?? 0;
}
function seenFrom(clip) {
  return clip.start - dissolveOf(clip) / 2;
}
function editsOn(timeline2, target) {
  const clips = clipsOn(timeline2, target);
  return clips.slice(1).flatMap((clip, k) => follows(clips[k], clip) ? [{ target, clip, before: clips[k] }] : []);
}
function editOf2(timeline2, id) {
  const found2 = findClip(timeline2, id);
  return (found2 && editsOn(timeline2, found2.target).find((edit) => edit.clip.id === id)) ?? null;
}
function longestDissolve(timeline2, edit) {
  const after = editsOn(timeline2, edit.target).find((other) => other.before.id === edit.clip.id);
  const roomBefore = edit.before.length - edit.before.fade - dissolveOf(edit.before) / 2;
  const roomAfter = edit.clip.length - edit.clip.fadeOut - (after ? dissolveOf(after.clip) / 2 : 0);
  return Math.max(0, 2 * Math.min(roomBefore, roomAfter));
}
function withDissolve(timeline2, edit, length) {
  const dissolve = Math.max(0, Math.min(length, longestDissolve(timeline2, edit)));
  const change = (clip) => {
    if (clip.id === edit.clip.id) return dissolve > 0 ? { ...clip, fade: 0, dissolve } : withoutDissolve2(clip);
    return clip.id === edit.before.id && dissolve > 0 ? { ...clip, fadeOut: 0 } : clip;
  };
  return withTrack(timeline2, edit.target, (clips) => clips.map(change));
}
function withFittingDissolves(timeline2) {
  const hasDissolve = timeline2.tracks.some(({ clips }) => clips.some((clip) => dissolveOf(clip) > 0));
  if (!hasDissolve) return timeline2;
  return timeline2.tracks.reduce((now, { target, clips }) => clips.filter((clip) => dissolveOf(clip) > 0).reduce((then, clip) => fitted(then, target, clip.id), now), timeline2);
}
function fitted(timeline2, target, id) {
  const edit = editsOn(timeline2, target).find((each) => each.clip.id === id);
  if (edit) return withDissolve(timeline2, edit, dissolveOf(edit.clip));
  return withTrack(timeline2, target, (clips) => clips.map((clip) => clip.id === id ? withoutDissolve2(clip) : clip));
}
function measured2(timeline2, edit, length, measure) {
  const step = stepAt(timeline2, edit, measure);
  return Math.max(step, Math.round(length / step) * step);
}
function stepAt(timeline2, edit, { snaps, frameRate: frameRate2 }) {
  const beat2 = snaps ? beatSecondsAt(timeline2, edit.clip.start) : null;
  return beat2 ? beat2 / STEPS_PER_BEAT : 1 / frameRate2;
}
function defaultDissolve(timeline2, edit, { snaps }) {
  return snaps && beatSecondsAt(timeline2, edit.clip.start) || DEFAULT_SECONDS;
}
function smoothCut({ frameRate: frameRate2 }) {
  return SMOOTH_FRAMES / frameRate2;
}
function beatSecondsAt(timeline2, time) {
  const song = songAt(timeline2, time - ROUNDING) ?? songAt(timeline2, time);
  return song ? 60 / song.grid.bpm : null;
}
function follows(before, clip) {
  return clip.start - endOf(before) < TOUCHING;
}
function withoutDissolve2(clip) {
  const { dissolve: _dissolve, ...rest } = clip;
  return rest;
}

// src/extensions/timeline/cut-actions.ts
function cutActions(actions, editor, { isShown, fitAll }) {
  const all = [
    ["seekBy", (seconds2) => editor.seekBy(seconds2)],
    ["nudge", (steps2, coarse, slow) => editor.navigation.nudge(steps2, coarse, slow)],
    ["markIn", () => editor.mark("in")],
    ["markOut", () => editor.mark("out")],
    ["clearMarks", () => editor.clearMarks()],
    ["clearMark", (which) => editor.clearMark(which)],
    ["holdWheelEdit", (edit) => editor.wheel.hold(edit)],
    ["wheelEdit", (edit, steps2) => editor.wheel.turn(edit, steps2)],
    ["endWheelEdit", () => editor.wheel.end()],
    ["rippleDelete", () => editor.rippleDelete()],
    ["splitOrJoin", () => editor.splitOrJoin()],
    ["fullView", () => editor.toggleFullView()],
    ["review", () => editor.review.start()],
    ["setTransition", () => editor.transitions.setUsual()],
    ["fitAll", fitAll],
    ["sourceMode", (on) => editor.deck.turn(on)],
    ["pickSource", (column) => editor.deck.pick(column)],
    ["putSource", (edit) => editor.deck.put(edit)],
    ["facts", (reply) => reply(facts2(editor, isShown()))]
  ];
  return all.map(([name, act]) => actions.register(`timeline.${name}`, act));
}
function facts2(editor, isShown) {
  const { view, session, deck } = editor;
  const { timeline: timeline2 } = session;
  const source = view.now.source;
  const edit = timeline2 && editor.transitions.changed;
  return {
    isOpen: isShown && view.now.scene !== null,
    snaps: view.now.snaps,
    playing: !!session.state?.playing,
    source: source && { column: nullIfMissing(deck.bank.indexOf(source.scene)) },
    cut: edit ? dissolveOf(edit.clip) > 0 ? "dissolve" : "cut" : null
  };
}
function nullIfMissing(index) {
  return index < 0 ? null : index;
}

// src/core/camera/camera.ts
var CAMERA_NAMES = ["camPosX", "camPosY", "camPosZ", "camTargetX", "camTargetY", "camTargetZ", "camRoll", "camFov"];
var NEAREST = 0.05;
var POLE = 0.02;
function isCameraName(name) {
  return CAMERA_NAMES.includes(lastPart(name));
}
function cameraNamesOf(names) {
  const prefixes = [...new Set(names.filter(isCameraName).map((name) => name.slice(0, Math.max(0, name.lastIndexOf("/")))))];
  for (const prefix of prefixes) {
    const set = CAMERA_NAMES.map((name) => prefix ? `${prefix}/${name}` : name);
    if (set.every((name) => names.includes(name))) return set;
  }
  return null;
}
function cameraParams(params) {
  const names = cameraNamesOf(params.map((param) => param.name));
  const found2 = names?.map((name) => params.find((param) => param.name === name && param.kind === "float"));
  return found2?.every(Boolean) ? found2 : null;
}
function lastPart(name) {
  return name.slice(name.lastIndexOf("/") + 1);
}
function cameraOf(valueOf3) {
  const v = CAMERA_NAMES.map((name, k) => valueOf3(name, k));
  return { pos: [v[0], v[1], v[2]], target: [v[3], v[4], v[5]], roll: v[6], fov: v[7] };
}
function cameraValues(camera) {
  const v = [...camera.pos, ...camera.target, camera.roll, camera.fov];
  return CAMERA_NAMES.map((name, k) => [name, v[k]]);
}
function viewOf(camera) {
  const fwd = normalize(sub(camera.target, camera.pos)) ?? [0, 0, -1];
  const worldUp = Math.abs(fwd[1]) > 0.999 ? [0, 0, -Math.sign(fwd[1])] : [0, 1, 0];
  const r0 = normalize(cross(fwd, worldUp)) ?? [1, 0, 0];
  const u0 = cross(r0, fwd);
  const roll2 = camera.roll * Math.PI / 180;
  const [sin, cos] = [Math.sin(roll2), Math.cos(roll2)];
  return { pos: camera.pos, fwd, right: add(scale(r0, cos), scale(u0, sin)), up: sub(scale(u0, cos), scale(r0, sin)), tan: Math.tan(camera.fov * Math.PI / 360) };
}
function orbit(camera, yaw, pitch) {
  const offset = sub(camera.pos, camera.target);
  const distance2 = Math.hypot(...offset);
  const azimuth = Math.atan2(offset[0], offset[2]) - yaw;
  const elevation = clamp(Math.asin(clamp(offset[1] / (distance2 || 1), -1, 1)) + pitch, -Math.PI / 2 + POLE, Math.PI / 2 - POLE);
  const pos = add(camera.target, [distance2 * Math.cos(elevation) * Math.sin(azimuth), distance2 * Math.sin(elevation), distance2 * Math.cos(elevation) * Math.cos(azimuth)]);
  return { ...camera, pos };
}
function dolly(camera, factor) {
  const offset = sub(camera.pos, camera.target);
  const distance2 = Math.max(Math.hypot(...offset) * factor, NEAREST);
  return { ...camera, pos: add(camera.target, scale(normalize(offset) ?? [0, 0, 1], distance2)) };
}
function pan(camera, right, up) {
  const view = viewOf(camera);
  const height = 2 * view.tan * Math.hypot(...sub(camera.target, camera.pos));
  const by = add(scale(view.right, -right * height), scale(view.up, -up * height));
  return { ...camera, pos: add(camera.pos, by), target: add(camera.target, by) };
}
function look(camera, yaw, pitch) {
  const offset = sub(camera.target, camera.pos);
  const distance2 = Math.hypot(...offset) || 1;
  const azimuth = Math.atan2(offset[0], -offset[2]) + yaw;
  const elevation = clamp(Math.asin(clamp(offset[1] / distance2, -1, 1)) + pitch, -Math.PI / 2 + POLE, Math.PI / 2 - POLE);
  const direction = [Math.cos(elevation) * Math.sin(azimuth), Math.sin(elevation), -Math.cos(elevation) * Math.cos(azimuth)];
  return { ...camera, target: add(camera.pos, scale(direction, distance2)) };
}
function move(camera, { forward, right, up }) {
  const view = viewOf(camera);
  const by = add(add(scale(view.fwd, forward), scale(view.right, right)), scale(view.up, up));
  return { ...camera, pos: add(camera.pos, by), target: add(camera.target, by) };
}
function distanceOf(camera) {
  return Math.hypot(...sub(camera.target, camera.pos));
}
var TURN = Math.PI;
var WHEEL_STEP = 0.12;
function dragged(camera, steering, { dx, dy, shift }) {
  if (steering === "fly") return shift ? move(camera, sideways(camera, dx, dy)) : look(camera, dx * TURN * 0.5, dy * TURN * 0.5);
  return shift ? pan(camera, dx, dy) : orbit(camera, dx * TURN, -dy * TURN * 0.5);
}
function twoFingered(camera, steering, { dx, dy, spread }) {
  if (steering === "fly") return move(camera, { ...sideways(camera, dx, dy), forward: (spread - 1) * Math.max(distanceOf(camera), 1) * 2 });
  return dolly(pan(camera, dx, dy), 1 / Math.max(spread, 0.01));
}
function wheeled(camera, steering, steps2) {
  if (steering === "fly") return move(camera, { forward: -steps2 * WHEEL_STEP * Math.max(distanceOf(camera), 1), right: 0, up: 0 });
  return dolly(camera, Math.exp(steps2 * WHEEL_STEP));
}
function sideways(camera, dx, dy) {
  const height = 2 * viewOf(camera).tan * Math.max(distanceOf(camera), 1);
  return { forward: 0, right: -dx * height, up: -dy * height };
}
function add(a, b) {
  return [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
}
function sub(a, b) {
  return [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
}
function scale(a, s) {
  return [a[0] * s, a[1] * s, a[2] * s];
}
function cross(a, b) {
  return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
}
function normalize(a) {
  const length = Math.hypot(...a);
  return length > 1e-12 ? scale(a, 1 / length) : null;
}
function clamp(x, low, high) {
  return Math.min(high, Math.max(low, x));
}

// src/extensions/timeline/model/values/keyframes.ts
var NEAR2 = 0.03;
var SOFT_PIECES = 16;
function keyframesOf(clip, name) {
  return clip.keyframes?.[name] ?? [];
}
function keyframeAt(clip, name, at) {
  return keyframesOf(clip, name).find((keyframe) => Math.abs(keyframe.at - at) < NEAR2);
}
function isInside(clip, at) {
  return at >= -0.01 && at <= clip.length + 0.01;
}
function jumps(param) {
  return !["float", "color", "point"].includes(param.kind);
}
function keyedValue(keyframes, at, onlyJumps = false) {
  const next = keyframes.findIndex((keyframe) => keyframe.at > at);
  if (next === 0) return keyframes[0].value;
  const from2 = keyframes[next < 0 ? keyframes.length - 1 : next - 1];
  const to = keyframes[next];
  if (!to || onlyJumps) return from2.value;
  if (from2.ease === "smooth") return smooth(keyframes, keyframes.indexOf(from2), at) ?? from2.value;
  return between(from2.value, to.value, progress(from2.ease, (at - from2.at) / (to.at - from2.at)));
}
function smooth(keyframes, k, at) {
  const [t0, t1] = [keyframes[k].at, keyframes[k + 1].at];
  const h = t1 - t0;
  const x = (at - t0) / h;
  const [x2, x3] = [x * x, x * x * x];
  const weights = [0, 2 * x3 - 3 * x2 + 1, -2 * x3 + 3 * x2, 0];
  for (const [end, factor] of [[k, (x3 - 2 * x2 + x) * h], [k + 1, (x3 - x2) * h]]) {
    if (end > 0 && end + 1 < keyframes.length) {
      const span = keyframes[end + 1].at - keyframes[end - 1].at;
      weights[end + 2 - k] += factor / span;
      weights[end - k] -= factor / span;
    }
  }
  const terms = weights.flatMap((weight, i) => weight !== 0 ? [{ value: keyframes[k + i - 1].value, weight }] : []);
  return weightedSum(terms);
}
function weightedSum(terms) {
  const parts = terms.map(({ value }) => typeof value === "number" ? [value] : Array.isArray(value) ? value.map(Number) : null);
  const size = parts[0]?.length;
  if (!size || parts.some((part) => part?.length !== size)) return null;
  const sum = Array.from({ length: size }, (_, c) => terms.reduce((total, { weight }, i) => total + parts[i][c] * weight, 0));
  return typeof terms[0].value === "number" ? sum[0] : sum;
}
function waypoints(keyframes, length, onlyJumps = false) {
  const inside = keyframes.flatMap((_, k) => piecesTo(keyframes, k, onlyJumps)).filter(({ at }) => at > 0 && at < length);
  return [{ at: 0, value: keyedValue(keyframes, 0, onlyJumps) }, ...inside, { at: length, value: keyedValue(keyframes, length, onlyJumps) }];
}
function withKeyframe(clip, name, at, value) {
  const there = keyframeAt(clip, name, at);
  return withKeyframes(clip, name, [...others(clip, name, there), { at: there?.at ?? at, ease: there?.ease ?? (isCameraName(name) ? "smooth" : "soft"), value }]);
}
function withoutKeyframe(clip, name, at) {
  const there = keyframeAt(clip, name, at);
  if (!there) return clip;
  const left = others(clip, name, there);
  const next = withKeyframes(clip, name, left);
  return left.length ? next : { ...next, values: { ...next.values, [name]: there.value } };
}
function movingKeyframe(clip, name, { from: from2, at, value }) {
  const moved4 = keyframeAt(clip, name, from2);
  if (!moved4) return clip;
  const left = others(clip, name, moved4).filter((keyframe) => Math.abs(keyframe.at - at) >= NEAR2);
  return withKeyframes(clip, name, [...left, { ...moved4, at, value: value ?? moved4.value }]);
}
function withEase(clip, name, at, ease) {
  const there = keyframeAt(clip, name, at);
  return there ? withKeyframes(clip, name, [...others(clip, name, there), { ...there, ease }]) : clip;
}
function others(clip, name, keyframe) {
  return keyframesOf(clip, name).filter((other) => other !== keyframe);
}
function withKeyframes(clip, name, keyframes) {
  const { [name]: _old, ...rest } = clip.keyframes ?? {};
  return { ...clip, keyframes: keyframes.length ? { ...rest, [name]: keyframes.sort((a, b) => a.at - b.at) } : rest };
}
function piecesTo(keyframes, k, onlyJumps) {
  const [from2, to] = [keyframes[k], keyframes[k + 1]];
  if (!to) return [from2];
  if (onlyJumps || from2.ease === "hold") return [from2, { at: to.at, value: from2.value }];
  const pieces = from2.ease === "line" ? 1 : SOFT_PIECES;
  return Array.from({ length: pieces }, (_, piece) => {
    const at = from2.at + (to.at - from2.at) * (piece / pieces);
    return { at, value: keyedValue(keyframes, at) };
  });
}
function progress(ease, x) {
  if (ease === "hold") return 0;
  return ease === "soft" ? x * x * (3 - 2 * x) : x;
}
function between(a, b, x) {
  if (typeof a === "number" && typeof b === "number") return a + (b - a) * x;
  if (Array.isArray(a) && Array.isArray(b) && a.length === b.length) return a.map((v, k) => v + (b[k] - v) * x);
  return a;
}

// src/extensions/timeline/model/dragging/magnet.ts
function edgesBesides(timeline2, moving) {
  const clips = allClips(timeline2).filter((clip) => clip.id !== moving.clip);
  const songs = timeline2.songs.filter((song) => song.id !== moving.song);
  return [...clips, ...songs].flatMap((piece) => [piece.start, endOf(piece)]);
}
function snapped(magnet, edges, time) {
  const free = { time: Math.max(0, time), line: null };
  if (!magnet.reach) return free;
  const all = [0, magnet.playhead, ...markNear(magnet, time), ...edges];
  const nearest2 = all.reduce((best, edge) => Math.abs(edge - time) < Math.abs(best - time) ? edge : best);
  return Math.abs(nearest2 - time) <= magnet.reach ? { time: nearest2, line: nearest2 } : free;
}
function markNear({ beat: beat2, seconds: seconds2 }, time) {
  const at = beat2?.(time) ?? (seconds2 ? Math.round(time) : null);
  return at === null ? [] : [Math.max(0, at)];
}
function placed2(magnet, edges, start, length) {
  const byStart = snapped(magnet, edges, start);
  const byEnd = snapped(magnet, edges, start + length);
  if (byEnd.line === null || byEnd.time < length) return byStart;
  const endIsNearer = Math.abs(byEnd.time - length - start) < Math.abs(byStart.time - start);
  return byStart.line === null || endIsNearer ? { time: byEnd.time - length, line: byEnd.line } : byStart;
}

// src/extensions/timeline/model/dragging/keyframe-drag.ts
function withChangedClip(timeline2, id, change) {
  const found2 = findClip(timeline2, id);
  return found2 ? withClip(timeline2, found2.target, change(found2.clip)) : timeline2;
}
function draggedKeyframe(before, grip, to, magnet) {
  const clip = findClip(before, grip.clip)?.clip;
  if (!clip) return { timeline: before, line: null, at: grip.from };
  const { time, line } = snapped(magnet, [...edgesBesides(before, {}), ...otherMoments(clip, grip.name)], to.time);
  const inClip = Math.min(endOf(clip), Math.max(clip.start, time));
  const at = Math.min(clip.length, Math.max(0, inClip - clip.start));
  const move2 = { from: grip.from, at, value: to.value };
  return { timeline: withChangedClip(before, clip.id, (now) => movingKeyframe(now, grip.name, move2)), line: inClip === time ? line : null, at };
}
function otherMoments(clip, name) {
  const others2 = Object.entries(clip.keyframes ?? {}).filter(([other]) => other !== name);
  return others2.flatMap(([, keyframes]) => keyframes.map(({ at }) => clip.start + at));
}

// src/extensions/timeline/model/songs/beats.ts
var BAR = 4;
var TEMPO = { min: 30, max: 300 };
function beatAt(grid2, at) {
  const { from: from2, seconds: seconds2 } = around(grid2, (pin) => pin.at <= at);
  return from2.beat + (at - from2.at) / seconds2;
}
function timeOfBeat(grid2, beat2) {
  const { from: from2, seconds: seconds2 } = around(grid2, (pin) => pin.beat <= beat2);
  return from2.at + (beat2 - from2.beat) * seconds2;
}
function around({ bpm, first, pins }, before) {
  const start = { beat: 0, at: first };
  const passed = before(start) ? pins.filter(before) : [];
  const from2 = passed.at(-1) ?? start;
  const to = before(start) ? pins[passed.length] : void 0;
  return { from: from2, seconds: to ? (to.at - from2.at) / (to.beat - from2.beat) : 60 / bpm };
}
function nearestBeat(song, time) {
  const at = time - song.start + song.from;
  return timeOfBeat(song.grid, Math.round(beatAt(song.grid, at))) - song.from + song.start;
}
function barsOf(song, apart2) {
  let every = BAR;
  while (every * 60 / song.grid.bpm < apart2) every *= 2;
  return marksOf(song, every);
}
function beatsOf2(song, apart2) {
  return 60 / song.grid.bpm < apart2 ? [] : marksOf(song, 1);
}
function barNumber(song, at) {
  return Math.round(beatAt(song.grid, song.from + at) / BAR) + 1;
}
function marksOf(song, every) {
  const [first, last] = [song.from, song.from + song.length].map((at) => beatAt(song.grid, at));
  const from2 = Math.ceil(first / every);
  const marks = Array.from({ length: Math.max(0, Math.floor(last / every) - from2 + 1) }, (_, k) => timeOfBeat(song.grid, (from2 + k) * every) - song.from);
  return marks.filter((at) => at < endOf(song) - song.start);
}
function withTempo(grid2, bpm) {
  return { ...grid2, bpm: Math.min(TEMPO.max, Math.max(TEMPO.min, bpm)) };
}
function scaled(grid2, by) {
  const bpm = grid2.bpm * by;
  if (bpm < TEMPO.min || bpm > TEMPO.max) return grid2;
  const pins = grid2.pins.map((pin) => ({ ...pin, beat: pin.beat * by })).filter((pin) => Number.isInteger(pin.beat));
  return { ...grid2, bpm, pins };
}
function withFirstBeat(grid2, first) {
  return { ...grid2, first };
}

// src/extensions/timeline/model/tracks/trims.ts
var SHORTEST = 0.2;
var trimStart = (timeline2, id, by) => rippled(timeline2, id, (clip) => {
  const cut = Math.min(by, clip.length - SHORTEST);
  return { ...startingAt(clip, clip.start + cut), start: clip.start };
});
var trimEnd = (timeline2, id, by) => rippled(timeline2, id, (clip) => endingAt(clip, Math.max(clip.start + SHORTEST, endOf(clip) + by)));
var roll = (timeline2, id, by) => onTrack(timeline2, id, (clips, k) => {
  const [clip, next] = [clips[k], clips[k + 1]];
  const touches = !!next && next.start - endOf(clip) <= ROUNDING;
  const latest = next ? touches ? endOf(next) - SHORTEST : next.start : Infinity;
  const end = Math.min(latest, Math.max(clip.start + SHORTEST, endOf(clip) + by));
  const rolled = touches ? [endingAt(clip, end), startingAt(next, end)] : [endingAt(clip, end), ...next ? [next] : []];
  return [...clips.slice(0, k), ...rolled, ...clips.slice(k + 2)];
});
var slip = (timeline2, id, by) => onTrack(timeline2, id, (clips, k) => {
  const clip = clips[k];
  const keyframes = Object.fromEntries(Object.entries(clip.keyframes ?? {}).map(([name, list3]) => [name, list3.map((keyframe) => ({ ...keyframe, at: keyframe.at + by }))]));
  return clips.map((each, j) => j === k ? { ...clip, keyframes } : each);
});
var slide = (timeline2, id, by) => onTrack(timeline2, id, (clips, k) => {
  const [before, clip, after] = [clips[k - 1], clips[k], clips[k + 1]];
  const left = neighbour(before, (other) => clip.start - endOf(other) <= ROUNDING);
  const right = neighbour(after, (other) => other.start - endOf(clip) <= ROUNDING);
  const earliest = !before ? 0 : left.touches ? before.start + SHORTEST : endOf(before);
  const latest = !after ? Infinity : (right.touches ? endOf(after) - SHORTEST : after.start) - clip.length;
  const moved4 = { ...clip, start: Math.min(latest, Math.max(earliest, clip.start + by)) };
  const gives = left.touches ? [endingAt(before, moved4.start)] : left.list;
  const follows2 = right.touches ? [startingAt(after, endOf(moved4))] : right.list;
  return [...clips.slice(0, Math.max(0, k - 1)), ...gives, moved4, ...follows2, ...clips.slice(k + 2)];
});
function neighbour(clip, touches) {
  return clip ? { touches: touches(clip), list: [clip] } : { touches: false, list: [] };
}
function rippleDelete(timeline2, id) {
  const found2 = findClip(timeline2, id);
  if (!found2) return timeline2;
  const { clip, target } = found2;
  return withTrack(withoutClip(timeline2, id), target, (clips) => shiftedFrom(clips, endOf(clip) - ROUNDING, -clip.length));
}
function shiftedFrom(clips, from2, by) {
  return clips.map((clip) => clip.start >= from2 ? { ...clip, start: Math.max(0, clip.start + by) } : clip);
}
function rippled(timeline2, id, change) {
  return onTrack(timeline2, id, (clips, k) => {
    const changed = change(clips[k]);
    const by = endOf(changed) - endOf(clips[k]);
    return [...clips.slice(0, k), changed, ...shiftedFrom(clips.slice(k + 1), -Infinity, by)];
  });
}
function onTrack(timeline2, id, change) {
  const found2 = findClip(timeline2, id);
  if (!found2) return timeline2;
  const clips = clipsOn(timeline2, found2.target);
  return withTrack(timeline2, found2.target, () => change([...clips], clips.findIndex((clip) => clip.id === id)));
}
function cutNear(timeline2, target, time) {
  const cuts = clipsOn(timeline2, target).flatMap((clip) => [
    { at: clip.start, clip, coming: true },
    { at: endOf(clip), clip, coming: false }
  ]);
  return cuts.reduce((best, cut) => !best || Math.abs(cut.at - time) <= Math.abs(best.at - time) + ROUNDING ? cut : best, null);
}

// src/extensions/timeline/model/tracks/moves.ts
var SAME_MOMENT = 1e-6;
function moved2(timeline2, id, places) {
  const found2 = findClip(timeline2, id);
  if (!found2 || !places) return timeline2;
  const { clip, target } = found2;
  const clips = clipsOn(timeline2, target);
  const from2 = clips.findIndex((each) => each.id === id);
  const to = Math.max(0, Math.min(clips.length - 1, from2 + places));
  if (to === from2) return timeline2;
  const without = rippleDelete(timeline2, id);
  const rest = clipsOn(without, target);
  const at = to > from2 ? endOf(rest[to - 1]) : rest[to].start;
  const made = withTrack(without, target, (now) => shiftedFrom(now, at - ROUNDING, clip.length));
  return withClip(made, target, { ...withoutDissolve3(clip), start: at });
}
function splitAt(timeline2, target, time, near) {
  const clips = clipsOn(timeline2, target);
  const k = clips.findIndex((clip, j) => j > 0 && Math.abs(clip.start - time) <= near && isSplit(clips[j - 1], clip));
  return k < 0 ? null : { first: clips[k - 1], second: clips[k] };
}
function joined2(timeline2, { first, second }) {
  const found2 = findClip(timeline2, first.id);
  if (!found2) return timeline2;
  const one = { ...first, length: endOf(second) - first.start, fadeOut: second.fadeOut };
  return withTrack(timeline2, found2.target, (clips) => clips.filter((clip) => clip.id !== second.id).map((clip) => clip.id === first.id ? one : clip));
}
function isSplit(first, second) {
  const same = (a, b) => JSON.stringify(a ?? {}) === JSON.stringify(b ?? {});
  const touches = Math.abs(endOf(first) - second.start) <= ROUNDING * 10;
  const isPlain = !second.dissolve && second.fade === 0 && first.fadeOut === 0;
  return touches && isPlain && first.scene === second.scene && first.preset === second.preset && same(first.values, second.values) && same(moments(first, first.length), moments(second, 0));
}
function moments(clip, by) {
  const round2 = (at) => Math.round((at - by) / SAME_MOMENT) * SAME_MOMENT;
  return Object.fromEntries(Object.entries(clip.keyframes ?? {}).map(([name, list3]) => [name, list3.map((keyframe) => ({ ...keyframe, at: round2(keyframe.at) }))]));
}
function withoutDissolve3(clip) {
  const { dissolve: _dissolve, ...rest } = clip;
  return rest;
}

// src/extensions/timeline/model/tracks/smart-edit.ts
function smartEdit(timeline2, targets, time) {
  const all = targets.flatMap((target) => editsOf(timeline2, target));
  return all.reduce((best, edit) => !best || Math.abs(edit.at - time) < Math.abs(best.at - time) - ROUNDING ? edit : best, null);
}
function editsOf(timeline2, target) {
  const clips = clipsOn(timeline2, target);
  return clips.flatMap((clip, k) => {
    const before = clips[k - 1];
    const after = clips[k + 1];
    const touches = (a, b) => !!a && Math.abs(endOf(a) - b.start) <= 1e-3;
    const start = touches(before, clip) ? [] : [{ target, at: clip.start, before: null, after: clip }];
    const end = { target, at: endOf(clip), before: clip, after: after && touches(clip, after) ? after : null };
    return [...start, end];
  });
}
function asEdit({ target, before, after }) {
  return before && after ? { target, before, clip: after } : null;
}

// src/extensions/timeline/model/tracks/edits.ts
function edits(before, after) {
  return [...clipEdits(before, after), ...songEdits(before, after), ...presetEdits(before, after)];
}
function applied(timeline2, list3) {
  return list3.reduce(withEdit, timeline2);
}
function takingBack(before, list3) {
  return list3.flatMap((edit) => {
    if (edit.do === "setPreset") return [{ ...edit, preset: before.presets[edit.scene]?.[edit.slot] ?? null }];
    if (edit.do === "putSong" || edit.do === "removeSong") {
      const id2 = edit.do === "putSong" ? edit.song.id : edit.id;
      const song = findSong(before, id2);
      return [song ? { do: "putSong", song } : { do: "removeSong", id: id2 }];
    }
    const id = edit.do === "putClip" ? edit.clip.id : edit.id;
    const was = findClip(before, id);
    return [was ? { do: "putClip", ...was } : { do: "removeClip", id }];
  });
}
function clipEdits(before, after) {
  const [old, now] = [byId(before), byId(after)];
  const removed = [...old.keys()].filter((id) => !now.has(id)).map((id) => ({ do: "removeClip", id }));
  const isAsBefore = ({ target, clip }) => {
    const was = old.get(clip.id);
    return !!was && sameTarget(was.target, target) && isSame(was.clip, clip);
  };
  const put = [...now.values()].filter((placed3) => !isAsBefore(placed3)).map((placed3) => ({ do: "putClip", ...placed3 }));
  return [...removed, ...put];
}
function byId(timeline2) {
  return new Map(timeline2.tracks.flatMap(({ target, clips }) => clips.map((clip) => [clip.id, { target, clip }])));
}
function presetEdits(before, after) {
  return keysOf(before.presets, after.presets).flatMap((scene) => {
    const [old, now] = [before.presets[scene] ?? {}, after.presets[scene] ?? {}];
    const changed = keysOf(old, now).map(Number).filter((slot) => !isSame(old[slot] ?? {}, now[slot] ?? {}));
    return changed.map((slot) => ({ do: "setPreset", scene, slot, preset: now[slot] ?? null }));
  });
}
function isSame(a, b) {
  return sameJson(withoutEmpty(a), withoutEmpty(b));
}
function withoutEmpty(record) {
  const isEmpty = (value) => value === void 0 || typeof value === "object" && value !== null && !Object.keys(value).length;
  return Object.fromEntries(Object.entries(record).filter(([, value]) => !isEmpty(value)));
}
function keysOf(a, b) {
  return [.../* @__PURE__ */ new Set([...Object.keys(a), ...Object.keys(b)])];
}
function withEdit(timeline2, edit) {
  switch (edit.do) {
    case "removeClip":
      return withoutClip(timeline2, edit.id);
    case "putClip":
      return withTrack(withoutClip(timeline2, edit.clip.id), edit.target, (clips) => [...clips, edit.clip]);
    case "putSong":
      return { ...timeline2, songs: [...withoutSong(timeline2, edit.song.id).songs, edit.song].sort((a, b) => a.start - b.start) };
    case "removeSong":
      return withoutSong(timeline2, edit.id);
    case "setPreset":
      return withPreset(timeline2, edit);
  }
}
function withPreset(timeline2, { scene, slot, preset }) {
  const { [slot]: _old, ...others2 } = timeline2.presets[scene] ?? {};
  return { ...timeline2, presets: { ...timeline2.presets, [scene]: preset ? { ...others2, [slot]: preset } : others2 } };
}

// src/extensions/timeline/editor/history.ts
var History = class {
  #done = [];
  #undone = [];
  get canUndo() {
    return this.#done.length > 0;
  }
  get canRedo() {
    return this.#undone.length > 0;
  }
  /** `before` became `after`, as one step. */
  add(before, after) {
    const redo = edits(before, after);
    if (!redo.length) return;
    this.#done = [...this.#done, { undo: edits(after, before), redo }];
    this.#undone = [];
  }
  /** The edits that take the last step back (null: there is none). */
  undo() {
    const step = this.#done.at(-1);
    if (!step) return null;
    this.#done = this.#done.slice(0, -1);
    this.#undone = [...this.#undone, step];
    return step.undo;
  }
  /** The edits that do the step taken back last again. */
  redo() {
    const step = this.#undone.at(-1);
    if (!step) return null;
    this.#undone = this.#undone.slice(0, -1);
    this.#done = [...this.#done, step];
    return step.redo;
  }
  /** The show refused something and has `timeline`: the last step goes if it is not in there, one taken back that still is comes
   *  back. */
  settle(timeline2) {
    const isIn = (step) => !!step && !edits(timeline2, applied(timeline2, step.redo)).length;
    if (isIn(this.#undone.at(-1))) this.redo();
    else if (!isIn(this.#done.at(-1))) this.#done = this.#done.slice(0, -1);
  }
};

// src/extensions/timeline/editor/editing-session.ts
var SETTLED_MS = 600;
var EditingSession = class {
  #show;
  #ports;
  #changed = new EventEmitter();
  #scene = null;
  #content = null;
  #history = new History();
  #running = null;
  /** As the show was last told. */
  #told = null;
  #lastSent = [];
  /** The show did not take these: they are not sent again while the gesture stands still. */
  #refusedEdits = null;
  /** The show's count of refused lists, as far as it was looked into. */
  #refused = 0;
  /** Changed since the content was fetched. */
  #isChanged = false;
  #changedAt = -Infinity;
  #isFetching = false;
  #isRefused = false;
  #isTellingSoon = false;
  #later;
  constructor(show2, ports) {
    this.#show = show2;
    this.#ports = ports;
  }
  /** After what is in the timeline, or what can be done with it, changed. */
  onDidChange = this.#changed.event;
  /** What is in it (null: not here yet, or none is open). */
  get timeline() {
    return this.#content?.timeline ?? null;
  }
  /** Where it is, and whether it can be changed. */
  get state() {
    return this.#show.state.timelines.find((timeline2) => timeline2.scene === this.#scene);
  }
  get isEditable() {
    const { state } = this;
    return !!state && !state.locked && !state.error && this.#content !== null;
  }
  get canUndo() {
    return this.isEditable && this.#history.canUndo;
  }
  get canRedo() {
    return this.isEditable && this.#history.canRedo;
  }
  /** Follows the timeline of `scene` from now on (with every state: it is fetched when the show has another version). */
  follow(scene) {
    if (scene !== this.#scene) this.#open(scene);
    const { state } = this;
    if (!state || this.#isFetching) return;
    if (this.#content && state.refused !== this.#refused) void this.#redo(state);
    else if (!this.#content || this.#isOutdated(state)) void this.#load(state);
  }
  /** Begins a gesture; one still under way ends. null: the timeline cannot be changed now. */
  begin() {
    this.#end(this.#running, true);
    const before = this.timeline;
    if (!before || !this.isEditable || this.#running) {
      if (this.state?.locked) this.#ports.say("locked: it is on air");
      return null;
    }
    const running = { before, change: (now) => now, sent: [], isOver: false };
    this.#running = running;
    return { update: (change) => this.#update(running, change), end: (keep2 = true) => this.#end(running, keep2) };
  }
  /** Changes the timeline, as one step to undo. */
  change(change) {
    const gesture = this.begin();
    gesture?.update(change);
    gesture?.end();
  }
  undo() {
    this.#step(() => this.#history.undo());
  }
  redo() {
    this.#step(() => this.#history.redo());
  }
  #open(scene) {
    this.#end(this.#running, true);
    this.#scene = scene;
    this.#content = this.#told = this.#running = null;
    this.#history = new History();
    this.#isChanged = false;
    this.#changed.fire();
  }
  #isOutdated(state) {
    const isSettled = performance.now() - this.#changedAt > SETTLED_MS;
    return !this.#running && isSettled && this.#content?.revision !== state.revision;
  }
  #update(running, change) {
    if (this.#running !== running || running.isOver) return;
    running.change = (before) => withFittingDissolves(change(before));
    this.#put(running.change(running.before));
    this.#tellSoon();
  }
  #end(running, keep2) {
    if (!running || this.#running !== running || running.isOver) return;
    if (!keep2) running.change = (before) => before;
    running.isOver = true;
    if (this.#isRefused) return;
    const after = running.change(running.before);
    this.#running = null;
    this.#history.add(running.before, after);
    if (after !== this.timeline) this.#put(after);
    this.#tell();
  }
  #step(take) {
    const now = this.timeline;
    if (!now || this.#running || !this.isEditable) return;
    const list3 = take();
    if (!list3) return;
    const next = applied(now, list3);
    if (!isRight(next)) return this.#ports.say("not possible any more: something else is there now");
    this.#put(next);
    this.#tell();
  }
  /** Shows `timeline` from now on. */
  #put(timeline2) {
    this.#content = { ...this.#content, timeline: timeline2 };
    this.#isChanged = true;
    this.#changedAt = performance.now();
    this.#followLater();
    this.#changed.fire();
  }
  #tellSoon() {
    if (this.#isTellingSoon) return;
    this.#isTellingSoon = true;
    this.#ports.nextFrame(() => {
      this.#isTellingSoon = false;
      this.#tell();
    });
  }
  /** Tells the show what is different from what it was last told. */
  #tell() {
    if (!this.#content || !this.#told || this.#isRefused) return;
    const list3 = edits(this.#told, this.#content.timeline);
    if (!list3.length || this.#running && sameJson(list3, this.#refusedEdits)) return;
    this.#told = this.#content.timeline;
    this.#lastSent = list3;
    this.#running?.sent.push(...list3);
    this.#show.send({ timeline: this.#content.scene, do: "edit", edits: list3 });
  }
  /** Looks again after a while (with no state in between nothing else would). */
  #followLater() {
    clearTimeout(this.#later);
    this.#later = setTimeout(() => this.follow(this.#scene), SETTLED_MS + 20);
  }
  async #load(state) {
    const from2 = performance.now();
    const content = await this.#fetch(state.scene);
    if (!content || this.#running || this.#changedAt >= from2) return;
    if (!this.#content) this.#refused = state.refused;
    this.#take(content);
    this.#changed.fire();
  }
  /** The show refused a list of edits: what is in hand is done again on what it has; anything else is dropped. */
  async #redo(state) {
    this.#isRefused = true;
    const content = await this.#fetch(state.scene);
    this.#isRefused = false;
    if (!content) return;
    this.#refused = state.refused;
    const { timeline: lost } = this;
    const [wasChanged, running] = [this.#isChanged, this.#running];
    this.#refusedEdits = this.#lastSent;
    this.#take(content);
    if (running && this.isEditable) this.#goOn(running);
    else this.#drop(wasChanged && !!lost && edits(content.timeline, lost).length > 0);
  }
  /** The gesture goes on from what the show has: without what the gesture itself had changed there already, if that is
   *  possible. */
  #goOn(running) {
    const fresh = this.timeline;
    const without = applied(fresh, takingBack(running.before, running.sent));
    running.before = isRight(running.change(without)) ? without : fresh;
    this.#put(running.change(running.before));
    if (!running.isOver) return this.#tellSoon();
    running.isOver = false;
    this.#end(running, true);
  }
  /** Shows what the show has; `isLost`: something that was done here is not in there. */
  #drop(isLost) {
    this.#running = null;
    if (isLost) {
      this.#history.settle(this.timeline);
      this.#ports.say(this.state?.locked ? "not changed: it is on air and locked" : "not changed: the timeline is another one by now");
    }
    this.#changed.fire();
  }
  #take(content) {
    this.#content = content;
    this.#told = content.timeline;
    this.#isChanged = false;
  }
  /** What is in the timeline (null: the connection is down, or another one is open by now; it is asked for again later). */
  async #fetch(scene) {
    this.#isFetching = true;
    try {
      const content = await this.#ports.fetchContent(scene);
      return content.timeline && scene === this.#scene ? content : null;
    } catch {
      return null;
    } finally {
      this.#isFetching = false;
      this.#followLater();
    }
  }
};

// src/extensions/timeline/model/transport/time-text.ts
function timeText(seconds2) {
  const tenths = Math.floor(seconds2 * 10 + 0.01);
  return `${Math.floor(tenths / 600)}:${(tenths % 600 / 10).toFixed(1).padStart(4, "0")}`;
}

// src/extensions/timeline/model/transport/on-air.ts
function transportInterruption(state, scene, step) {
  const timeline2 = state.timelines.find((each) => each.scene === scene);
  if (!timeline2) return null;
  if (step.do === "play") return timeline2.playing && !timeline2.fadingOut ? null : fadesOthers(state, timeline2);
  if (!timeline2.onAir || !timeline2.locked) return null;
  const name = nameOf2(state, scene);
  const onAir = mesWith(state, scene);
  if (step.do === "stop") return timeline2.playing ? { question: `Stop ${name} on air?`, effects: [`${name} stands on ${list2(onAir)}.`], onAir, confirm: "stop" } : null;
  return { question: `Move ${name} on air?`, effects: [`${name} jumps to ${timeText(step.at)} on ${list2(onAir)}.`], onAir, confirm: "move" };
}
function fadesOthers(state, timeline2) {
  if (!timeline2.hasSongs) return null;
  const fading2 = state.timelines.filter((other) => other.scene !== timeline2.scene && other.onAir && other.hasSongs && other.playing && !other.fadingOut);
  if (!fading2.length) return null;
  const names = fading2.map((other) => nameOf2(state, other.scene));
  return {
    question: `Play ${nameOf2(state, timeline2.scene)} and fade out ${list2(names)}?`,
    effects: names.map((name) => `${name} is on air: its songs fade out, then its picture stands.`),
    onAir: [...new Set(fading2.flatMap((other) => mesWith(state, other.scene)))],
    confirm: "play"
  };
}
function nameOf2(state, scene) {
  return sceneById(state, scene)?.name ?? scene;
}
function mesWith(state, scene) {
  return state.live.mes.filter((me) => me.program?.scene === scene).map((me) => me.name);
}
function list2(names) {
  return names.length < 2 ? names.join() : `${names.slice(0, -1).join(", ")} and ${names.at(-1)}`;
}

// src/extensions/timeline/editor/scrub-sender.ts
var SCRUB_EVERY_MS = 20;
var ScrubSender = class {
  #ports;
  #sent = -Infinity;
  /** the latest place, waiting for its turn */
  #waiting = null;
  constructor(ports) {
    this.#ports = ports;
  }
  moved(scene, at) {
    const mark4 = { scene, at, moment: this.#ports.now() };
    if (this.#waiting) {
      this.#waiting = mark4;
      return;
    }
    const wait = this.#sent + SCRUB_EVERY_MS - mark4.moment;
    if (wait <= 0) return this.#send(mark4);
    this.#waiting = mark4;
    this.#ports.later(() => this.#sendWaiting(), wait);
  }
  #sendWaiting() {
    const mark4 = this.#waiting;
    this.#waiting = null;
    if (mark4) this.#send(mark4);
  }
  #send({ scene, at, moment }) {
    this.#sent = this.#ports.now();
    this.#ports.send({ timeline: scene, do: "scrub", at, moment: moment / 1e3 });
  }
};

// src/extensions/timeline/editor/player.ts
var LONGEST_WAIT = 1;
var Player = class {
  #show;
  #ask;
  #said = /* @__PURE__ */ new Map();
  #scrub;
  constructor(show2, ask) {
    this.#show = show2;
    this.#ask = ask;
    this.#scrub = new ScrubSender({ send: (command) => show2.send(command), now: () => performance.now(), later: (run, ms) => setTimeout(run, ms) });
  }
  stateOf(scene) {
    return this.#show.state.timelines.find((timeline2) => timeline2.scene === scene);
  }
  /** Seconds from the start of the timeline `scene` (0: there is none). */
  positionOf(scene) {
    const state = this.stateOf(scene);
    if (!state) return 0;
    const since = Math.min(LONGEST_WAIT, (performance.now() - this.#saidAt(state)) / 1e3);
    return state.position + (state.playing ? since : 0);
  }
  playOrStop(scene) {
    const state = this.stateOf(scene);
    if (state) void this.#step(scene, { do: state.playing ? "stop" : "play" });
  }
  /** Its songs fade out, then it stands. */
  fadeOut(scene) {
    this.#tell(scene, { do: "fadeOut" });
  }
  seek(scene, at) {
    const to = Math.max(0, at);
    const isStanding = !this.stateOf(scene)?.playing;
    void this.#step(scene, { do: "seek", at: to }).then((isDone) => {
      if (isDone && isStanding) this.#scrub.moved(scene, to);
    });
  }
  /** On air it cannot be changed while it is locked. */
  lock(scene, locked) {
    this.#tell(scene, { do: "lock", locked });
  }
  /** Whether it was told. */
  async #step(scene, step) {
    const interruption = transportInterruption(this.#show.state, scene, step);
    const isWanted = !interruption || await this.#ask(interruption);
    if (isWanted) this.#tell(scene, step);
    return isWanted;
  }
  #tell(scene, command) {
    this.#show.send({ timeline: scene, ...command });
  }
  #saidAt(state) {
    const last = this.#said.get(state.scene);
    if (last?.state === state) return last.at;
    const at = performance.now();
    this.#said.set(state.scene, { state, at });
    return at;
  }
};

// src/extensions/timeline/library/scene-tile.ts
function clipScenes(state) {
  return columnsInOrder(state).map((k) => state.show.scenes[k]).filter((scene) => scene.kind !== "timeline");
}
function sceneToAdd(state, scene, preset) {
  return { scene, presets: controlsOf(state, scene).presets ?? {}, preset };
}
function tileContent(state, scene) {
  const name = html2`<span class="scene-tile__name">${nameOf(state, scene.id)}</span>`;
  return { name, picture: scene.thumbnail ? { backgroundImage: `url("${scene.thumbnail}")` } : {} };
}

// src/extensions/timeline/model/dragging/clip-drag.ts
var SHORTEST2 = 0.2;
var NEW_LENGTH = 8;
function gripOf(clip, part, time) {
  const held = { body: clip.start, start: clip.start, end: endOf(clip), fade: clip.start + clip.fade, fadeOut: endOf(clip) - clip.fadeOut }[part];
  return { clip: clip.id, part, offset: time - held };
}
function draggedClip(before, grip, to, magnet) {
  const found2 = findClip(before, grip.clip);
  if (!found2) return { timeline: before, line: null };
  const time = to.time - grip.offset;
  const target = grip.part === "body" ? to.target ?? found2.target : found2.target;
  const { clip, line } = moved3(found2.clip, { part: grip.part, time, edges: edgesBesides(before, { clip: grip.clip }), magnet });
  return { timeline: withClip(before, target, clip), line };
}
function moved3(clip, { part, time, edges, magnet }) {
  if (part === "fade") return { clip: { ...clip, fade: Math.min(clip.length - clip.fadeOut, Math.max(0, time - clip.start)) }, line: null };
  if (part === "fadeOut") return { clip: { ...clip, fadeOut: Math.min(clip.length - clip.fade, Math.max(0, endOf(clip) - time)) }, line: null };
  if (part === "body") {
    const to2 = placed2(magnet, edges, time, clip.length);
    return { clip: { ...clip, start: to2.time }, line: to2.line };
  }
  const to = snapped(magnet, edges, time);
  if (part === "end") return { clip: endingAt(clip, Math.max(to.time, clip.start + SHORTEST2)), line: to.line };
  return { clip: startingAt(clip, Math.min(to.time, Math.max(clip.start, endOf(clip) - SHORTEST2))), line: to.line };
}
function withNewClip(before, id, scene, { time, target }) {
  const { timeline: timeline2, clip } = newClip(before, id, scene);
  const later = clipsOn(before, target).filter((other) => other.start > time);
  const free = clipAt(before, target, time) ? Infinity : Math.min(Infinity, ...later.map((other) => other.start - time));
  return withClip(timeline2, target, { ...clip, start: Math.max(0, time), length: Math.min(NEW_LENGTH, free) });
}
function newClip(before, id, { scene, presets, preset }) {
  const own = before.presets[scene];
  const slots = own ?? presets;
  const [first] = Object.keys(slots).map(Number).sort((a, b) => a - b);
  const slot = preset ?? first;
  const timeline2 = own || first === void 0 ? before : { ...before, presets: { ...before.presets, [scene]: slots } };
  return { timeline: timeline2, clip: { id, start: 0, length: NEW_LENGTH, scene, fade: 0, fadeOut: 0, ...slot !== void 0 && { preset: slot } } };
}

// src/extensions/timeline/model/navigation/source-tape.ts
var SCENE_SECONDS = 8;
var SHORTEST3 = 0.2;
var SourceTape = class {
  scenes;
  constructor(scenes) {
    this.scenes = scenes;
  }
  get length() {
    return this.scenes.length * SCENE_SECONDS;
  }
  /** `at` on the tape: not before its start, not after the last scene's last moment. */
  clamp(at) {
    return Math.max(0, Math.min(this.length - SHORTEST3, at));
  }
  /** The scene at `at` (null: the tape is empty). */
  sceneAt(at) {
    return this.scenes[this.#indexAt(at)] ?? null;
  }
  /** Where `scene` begins on the tape (null: not on it). */
  startOf(scene) {
    const k = this.scenes.indexOf(scene);
    return k < 0 ? null : k * SCENE_SECONDS;
  }
  /** Where the scenes begin: where a slow turn pauses with SNAP. */
  get starts() {
    return this.scenes.map((_, k) => k * SCENE_SECONDS);
  }
  /** The clip the source makes: from In (else the start of the scene at Out, else under the playhead) to Out (else the end of
   *  that scene). Its scene is the one at its start. */
  clip({ at, in: from2, out }) {
    const start = from2 ?? this.#index0(out ?? at) * SCENE_SECONDS;
    const scene = this.sceneAt(start);
    if (!scene) return null;
    const end = out !== null && out > start ? out : (this.#indexAt(start) + 1) * SCENE_SECONDS;
    return { scene, length: Math.max(SHORTEST3, end - start) };
  }
  #indexAt(at) {
    return Math.max(0, Math.min(this.scenes.length - 1, Math.floor(at / SCENE_SECONDS)));
  }
  /** (An Out at the very end of a scene belongs to it.) */
  #index0(at) {
    return this.#indexAt(at - SHORTEST3 / 2);
  }
};

// src/extensions/timeline/model/tracks/source-edits.ts
function withSourceClip(timeline2, clip, edit, { target, above, at }) {
  const put = (on, start, before = timeline2) => {
    const placed3 = { ...clip, start: Math.max(0, start) };
    return { timeline: withClip(before, on, placed3), clip: placed3 };
  };
  switch (edit) {
    case "append":
      return put(target, Math.max(0, ...clipsOn(timeline2, target).map(endOf)));
    case "smartInsert": {
      const start = cutNear(timeline2, target, at)?.at ?? at;
      return put(target, start, withTrack(timeline2, target, (clips) => shiftedFrom(clips, start, clip.length)));
    }
    case "rippleOverwrite": {
      const old = clipAt(timeline2, target, at);
      if (!old) return put(target, at);
      const rest = withTrack(withoutClip(timeline2, old.id), target, (clips) => shiftedFrom(clips, endOf(old), clip.length - old.length));
      return put(target, old.start, rest);
    }
    case "sourceOverwrite":
      return put(target, at);
    case "placeOnTop":
      return put(above ?? target, at);
  }
}

// src/extensions/timeline/editor/view-state.ts
var NO_MARKS = { in: null, out: null };
var KEPT4 = "cn-timeline";
var KEPT_LOCK = "cn-timeline-songs-locked";
var ViewState = class {
  #changed = new EventEmitter();
  #now = { scene: kept(KEPT4), clip: null, song: null, keyframe: null, dissolve: null, showsLanes: false, pixelsPerSecond: 20, locksSongs: kept(KEPT_LOCK) !== null, snaps: true, marks: NO_MARKS, source: null, fullView: true };
  onDidChange = this.#changed.event;
  get now() {
    return this.#now;
  }
  change(change) {
    const names = Object.keys(change);
    if (names.every((name) => change[name] === this.#now[name])) return;
    this.#now = { ...this.#now, ...change };
    this.#changed.fire();
  }
  /** Opens the timeline of `scene`; `forGood`: also the next time the page is opened. */
  open(scene, forGood) {
    if (forGood) keep(KEPT4, scene);
    if (scene !== this.#now.scene) this.change({ scene, clip: null, song: null, keyframe: null, dissolve: null, marks: NO_MARKS });
  }
  lockSongs(locksSongs) {
    keep(KEPT_LOCK, locksSongs ? "yes" : null);
    this.change({ locksSongs });
  }
  /** Selects the clip `id` (null: nothing is selected). */
  select(id) {
    this.change({ clip: id, song: null, keyframe: null, dissolve: null });
  }
  selectSong(id) {
    this.change({ clip: null, song: id, keyframe: null, dissolve: null });
  }
  /** Selects the dissolve into the clip `id` (null: nothing is selected). */
  selectDissolve(id) {
    this.change({ clip: null, song: null, keyframe: null, dissolve: id });
  }
};

// src/extensions/timeline/editor/source-deck.ts
var PLAY_TICK_MS = 100;
var SourceDeck = class {
  #editor;
  #playing;
  constructor(editor) {
    this.#editor = editor;
  }
  get source() {
    return this.#editor.view.now.source;
  }
  /** The scenes of the active ME's bank, in its columns (null: an empty one). */
  get bank() {
    const { show: show2 } = this.#editor;
    return sceneIdsInBanks(show2.state, show2.activeMe)[show2.activeMe.bank] ?? [];
  }
  /** The scenes of all of the active ME's banks, one after the other. */
  get tape() {
    const { show: show2 } = this.#editor;
    return new SourceTape(sceneIdsInBanks(show2.state, show2.activeMe).flat().filter((id) => id !== null));
  }
  get isPlaying() {
    return this.#playing !== void 0;
  }
  /** Source mode on: the tape at the selected clip's scene, else at the bank's first. Off: the timeline is on PVW again. */
  turn(on) {
    if (!on) return this.#off();
    if (this.source) return;
    const { selected } = this.#editor;
    const scene = selected?.clip.scene ?? this.bank.find((id) => id !== null);
    const at = scene ? this.tape.startOf(scene) : null;
    if (at !== null) this.#moveTo(at, { in: null, out: null }, selected?.clip.preset);
  }
  /** The scene in `column` of the bank; the one that is the source already: its next preset. */
  pick(column) {
    const scene = this.bank[column];
    if (!scene) return this.#editor.say(`column ${column + 1}: no scene`);
    const now = this.source;
    if (now?.scene === scene) return this.#editor.view.change({ source: { ...now, preset: this.#nextPreset(now) } });
    const at = this.tape.startOf(scene);
    if (at !== null) this.#moveTo(at, { in: null, out: null });
  }
  /** The source playhead `seconds` on (back: negative). */
  moveBy(seconds2) {
    const { source } = this;
    if (source) this.moveTo(source.at + seconds2);
  }
  moveTo(at) {
    if (this.source) this.#moveTo(at, this.source, this.source.preset);
  }
  /** In or Out at the source playhead. */
  mark(which) {
    const { source } = this;
    if (source) this.#editor.view.change({ source: { ...source, [which]: source.at } });
  }
  /** In or Out (at the playhead when not set) `seconds` later: TRIM IN / TRIM OUT in Source mode. */
  moveMark(which, seconds2) {
    const { source } = this;
    if (source) this.#editor.view.change({ source: { ...source, [which]: this.tape.clamp((source[which] ?? source.at) + seconds2) } });
  }
  clearMarks() {
    const { source } = this;
    if (source) this.#editor.view.change({ source: { ...source, in: null, out: null } });
  }
  /** The source playhead runs as the time goes, or stops. */
  playOrStop() {
    if (this.#playing !== void 0) return this.#stop();
    this.#playing = setInterval(() => {
      const before = this.source?.at;
      this.moveBy(PLAY_TICK_MS / 1e3);
      if (this.source?.at === before) this.#stop();
    }, PLAY_TICK_MS);
  }
  /** The source's clip into the timeline as `edit` says, selected; the playhead after it. */
  put(edit) {
    const { source } = this;
    const { session, view, show: show2 } = this.#editor;
    const now = session.timeline;
    const clip = source && this.tape.clip(source);
    if (!source || !clip || !now) return;
    const { marks } = view.now;
    const length = marks.in !== null && marks.out !== null && marks.out > marks.in ? marks.out - marks.in : clip.length;
    const preset = clip.scene === source.scene ? source.preset : void 0;
    const place4 = { ...this.#place(), at: marks.in ?? this.#editor.playhead };
    const id = freshId(now);
    let end = place4.at;
    session.change((before) => {
      const made = newClip(before, id, sceneToAdd(show2.state, clip.scene, preset));
      const put = withSourceClip(made.timeline, { ...made.clip, length }, edit, place4);
      end = endOf(put.clip);
      return withFittingDissolves(put.timeline);
    });
    view.change({ clip: id, song: null, keyframe: null, dissolve: null, marks: NO_MARKS, source: { ...source, in: null, out: null } });
    this.#editor.noteEdit(end);
    this.#editor.seek(end);
  }
  #off() {
    this.#stop();
    if (this.source) this.#editor.view.change({ source: null });
    this.#editor.cue();
  }
  #stop() {
    clearInterval(this.#playing);
    this.#playing = void 0;
  }
  /** The selected clip's track, else the active ME's background; above it the ME's first key. */
  #place() {
    const target = this.#editor.editTarget;
    const me = this.#editor.show.state.live.mes.find(({ name }) => name === target.me);
    const above = target.dsk === void 0 && me?.dsks.length ? { me: target.me, dsk: 0 } : null;
    return { target, above };
  }
  /** The playhead at `at` with these marks; another scene under it goes on PVW (with its first preset). */
  #moveTo(at, marks, preset) {
    const { tape } = this;
    const clamped = tape.clamp(at);
    const scene = tape.sceneAt(clamped);
    if (!scene) return;
    const isOther = scene !== this.source?.scene;
    this.#editor.view.change({ source: { scene, preset: isOther && this.source ? void 0 : preset, at: clamped, in: marks.in, out: marks.out } });
    if (!isOther) return;
    const { show: show2 } = this.#editor;
    show2.send({ me: show2.state.show.activeMe, do: "cue", scene });
  }
  #nextPreset(source) {
    const { session, show: show2 } = this.#editor;
    const own = session.timeline?.presets[source.scene];
    const slots = Object.keys(own ?? sceneToAdd(show2.state, source.scene).presets).map(Number).sort((a, b) => a - b);
    if (!slots.length) return void 0;
    return slots[(slots.indexOf(source.preset ?? slots[0]) + 1) % slots.length];
  }
};

// src/extensions/timeline/editor/transitions.ts
var FALLBACK_RATE = 50;
var Transitions = class {
  #editor;
  /** set by TRANS DUR pressed twice (null: a beat when snapping, else a second) */
  #usual = null;
  constructor(editor) {
    this.#editor = editor;
  }
  /** The selected dissolve's edit (null: none is selected, or it is gone). */
  get selected() {
    const { timeline: timeline2 } = this.#editor.session;
    const edit = timeline2 && editOf2(timeline2, this.#editor.view.now.dissolve);
    return edit && dissolveOf(edit.clip) > 0 ? edit : null;
  }
  /** How a dissolve on `edit` is measured: by beats when snapping, else by the frames of its ME. */
  measureOf(edit) {
    const me = this.#editor.show.state.live.mes.find(({ name }) => name === edit.target.me);
    return { snaps: this.#editor.view.now.snaps, frameRate: me?.frameRate || FALLBACK_RATE };
  }
  /** A dissolve of the usual length on the edit (a beat when snapping, else a second, or as SET made it); one that is there stays. */
  dissolve() {
    this.#set((timeline2, edit) => dissolveOf(edit.clip) > 0 ? dissolveOf(edit.clip) : this.#usualAt(timeline2, edit));
  }
  /** The dissolve that TRANS DUR changes is the usual length from now on (SET). */
  setUsual() {
    const edit = this.lengthened;
    const { timeline: timeline2 } = this.#editor.session;
    if (!edit || !timeline2) return this.#editor.say("no dissolve there");
    const seconds2 = dissolveOf(edit.clip);
    const beat2 = this.#editor.view.now.snaps ? beatSecondsAt(timeline2, edit.clip.start) : null;
    this.#usual = { seconds: seconds2, beats: beat2 && seconds2 / beat2 };
  }
  #usualAt(timeline2, edit) {
    const measure = this.measureOf(edit);
    const usual = this.#usual;
    if (!usual) return defaultDissolve(timeline2, edit, measure);
    const beat2 = measure.snaps && usual.beats ? beatSecondsAt(timeline2, edit.clip.start) : null;
    return measured2(timeline2, edit, beat2 && usual.beats ? usual.beats * beat2 : usual.seconds, measure);
  }
  /** A hard cut instead of the dissolve. */
  cut() {
    this.#set(() => 0);
  }
  /** A dissolve of two frames: a cut that does not jump. */
  smoothCut() {
    this.#set((_, edit) => smoothCut(this.measureOf(edit)));
  }
  /** The dissolve longer (`by` > 0) or shorter by steps: quarter beats when snapping, else frames. Never shorter than a step. */
  changeLength(by) {
    const edit = this.lengthened;
    if (edit && by) this.#editor.session.change((now) => this.longer(now, edit, by));
  }
  /** The dissolve whose length a key or a wheel changes: the selected one, else the one at the Smart Indicator (null: none). */
  get lengthened() {
    return this.selected ?? this.#near((each) => dissolveOf(each.clip) > 0);
  }
  /** The edit CUT, DIS and SMTH CUT change: the selected dissolve's, else the one at the Smart Indicator (null: none). */
  get changed() {
    return this.selected ?? this.#near(() => true);
  }
  /** `timeline` with the dissolve on `edit` `by` steps longer than it is there (a wheel adds up its turns from where it began). */
  longer(timeline2, edit, by) {
    return withEdit2(timeline2, edit, (fresh) => {
      const measure = this.measureOf(fresh);
      return withDissolve(timeline2, fresh, measured2(timeline2, fresh, dissolveOf(fresh.clip) + by * stepAt(timeline2, fresh, measure), measure));
    });
  }
  /** The dissolve on `edit` `length` seconds long (as long as its clips allow), from where it was dragged. */
  dragged(timeline2, edit, length) {
    return withEdit2(timeline2, edit, (fresh) => withDissolve(timeline2, fresh, measured2(timeline2, fresh, length, this.measureOf(fresh))));
  }
  /** The edit gets the dissolve `lengthOf` gives it, and is selected when it has one. */
  #set(lengthOf) {
    const edit = this.changed;
    if (!edit) return this.#editor.say("no edit there");
    this.#editor.session.change((now) => withEdit2(now, edit, (fresh) => withDissolve(now, fresh, lengthOf(now, fresh))));
    const isDissolve = dissolveOf(editOf2(this.#editor.session.timeline, edit.clip.id)?.clip ?? edit.clip) > 0;
    this.#editor.view.selectDissolve(isDissolve ? edit.clip.id : null);
    this.#editor.noteEdit(edit.clip.start);
  }
  /** The edit at the Smart Indicator, if it is one between two clips and `fits`. */
  #near(fits) {
    const smart = this.#editor.smartEdit;
    const edit = smart && asEdit(smart);
    return edit && fits(edit) ? edit : null;
  }
};
function withEdit2(timeline2, edit, change) {
  const fresh = editOf2(timeline2, edit.clip.id);
  return fresh ? change(fresh) : timeline2;
}

// src/extensions/timeline/model/navigation/marks.ts
var SAME = 1e-3;
function stepThrough(marks, time, count2) {
  const sorted = [...new Set(marks)].sort((a, b) => a - b);
  if (count2 > 0) {
    const ahead = sorted.filter((mark4) => mark4 > time + SAME);
    return ahead[Math.min(count2, ahead.length) - 1] ?? time;
  }
  const behind = sorted.filter((mark4) => mark4 < time - SAME).reverse();
  return behind[Math.min(-count2, behind.length) - 1] ?? time;
}
function beatsAround(song, time, every, reach) {
  const inFile = (at) => at - song.start + song.from;
  const here = Math.floor(beatAt(song.grid, inFile(time)) / every);
  const numbers = Array.from({ length: 2 * reach + 3 }, (_, k) => (here - reach - 1 + k) * every);
  return numbers.map((beat2) => timeOfBeat(song.grid, beat2) - song.from + song.start).filter((at) => at >= song.start - SAME && at <= endOf(song) + SAME);
}
function stopOnTheWay(stops, time, seconds2) {
  const [from2, to] = seconds2 > 0 ? [time + SAME, time + seconds2] : [time + seconds2, time - SAME];
  const passed = stops.filter((stop) => stop >= from2 && stop <= to).sort((a, b) => a - b);
  return (seconds2 > 0 ? passed[0] : passed.at(-1)) ?? null;
}

// src/extensions/timeline/editor/navigation.ts
var COARSE_SECONDS = 0.5;
var PAUSE_STEPS = 4;
var AIMED_MS = 500;
var BAR2 = 4;
var Navigation = class {
  #editor;
  /** steps that did not make a whole beat yet */
  #carry = 0;
  /** steps the playhead still holds at an edit */
  #pause = 0;
  #aimed = null;
  constructor(editor) {
    this.#editor = editor;
  }
  /** The wheel turned `steps` (geared): `coarse` SCRL, else JOG; `slow`: turned slowly. */
  nudge(steps2, coarse, slow) {
    const left = this.#afterPause(steps2);
    if (!left) return;
    const ground = this.#ground();
    if (ground.song) return this.#throughBeats(ground, left, coarse ? BAR2 : 1);
    this.#carry = 0;
    const seconds2 = left * (coarse ? COARSE_SECONDS : 1 / this.#editor.frameRate);
    const stop = this.#editor.view.now.snaps && slow ? stopOnTheWay(ground.stops, ground.time, seconds2) : null;
    if (stop !== null) this.#pause = PAUSE_STEPS;
    this.#go(stop ?? ground.time + seconds2);
  }
  /** The playhead `seconds` on (back: negative), from where the last move went: SHTL. */
  seekBy(seconds2) {
    this.#go(this.#ground().time + seconds2);
  }
  /** The steps left after the playhead held at an edit. */
  #afterPause(steps2) {
    const held = Math.min(this.#pause, Math.abs(steps2));
    this.#pause -= held;
    return Math.sign(steps2) * (Math.abs(steps2) - held);
  }
  #throughBeats({ time, stops, song }, steps2, every) {
    const count2 = this.#carry + steps2;
    const whole = Math.trunc(count2);
    this.#carry = count2 - whole;
    if (!whole || !song) return;
    const beats = beatsAround(song, time, every, Math.abs(whole));
    this.#go(stepThrough([...beats, ...stops], time, whole));
  }
  #ground() {
    const editor = this.#editor;
    const { source, snaps } = editor.view.now;
    const said = source ? source.at : editor.playhead;
    const time = this.#aimed && performance.now() - this.#aimed.when < AIMED_MS ? this.#aimed.at : said;
    if (source) return { time, stops: editor.deck.tape.starts, song: null };
    const timeline2 = editor.session.timeline;
    const stops = timeline2 ? editor.targets.flatMap((target) => editsOf(timeline2, target).map(({ at }) => at)) : [];
    const song = snaps && timeline2 && songAt(timeline2, time) || null;
    return { time, stops, song };
  }
  #go(at) {
    const editor = this.#editor;
    this.#aimed = { at: Math.max(0, at), when: performance.now() };
    if (editor.view.now.source) editor.deck.moveTo(at);
    else editor.seek(at);
  }
};

// src/extensions/timeline/editor/review.ts
var ROLL_SECONDS = 2;
var START_MS = 300;
var Review = class {
  #editor;
  #running = null;
  constructor(editor) {
    this.#editor = editor;
  }
  get isRunning() {
    return this.#running !== null;
  }
  start() {
    const editor = this.#editor;
    const { scene, fullView } = editor.view.now;
    if (!scene || editor.view.now.source) return;
    this.stop();
    const at = editor.lastEdit ?? editor.smartEdit?.at ?? editor.playhead;
    const from2 = Math.max(0, at - ROLL_SECONDS);
    const back = editor.playhead;
    editor.view.change({ fullView: true });
    editor.seek(from2);
    if (!editor.session.state?.playing) editor.player.playOrStop(scene);
    const timer = setTimeout(() => this.stop(), (at + ROLL_SECONDS - from2) * 1e3 + START_MS);
    this.#running = { back, fullView, timer };
  }
  /** It ends (early: STOP/PLAY): the timeline stands where it stood, the view as it was. */
  stop() {
    const running = this.#running;
    if (!running) return;
    this.#running = null;
    clearTimeout(running.timer);
    const editor = this.#editor;
    const { scene } = editor.view.now;
    if (scene && editor.session.state?.playing) editor.player.playOrStop(scene);
    editor.seek(running.back);
    editor.view.change({ fullView: running.fullView });
  }
};

// src/extensions/timeline/model/values/clip-values.ts
function presetOf(timeline2, clip) {
  return clip.preset === void 0 ? void 0 : timeline2.presets[clip.scene]?.[clip.preset];
}
function setsItself(clip, name) {
  return clip.values?.[name] !== void 0 || keyframesOf(clip, name).length > 0;
}
function valueOf2(timeline2, clip, param, at) {
  const keyframes = keyframesOf(clip, param.name);
  if (keyframes.length) return keyedValue(keyframes, at, jumps(param));
  return clip.values?.[param.name] ?? presetOf(timeline2, clip)?.values[param.name] ?? param.default;
}
function withValue(clip, name, at, value) {
  return keyframesOf(clip, name).length ? withKeyframe(clip, name, at, value) : { ...clip, values: { ...clip.values, [name]: value } };
}
function followingPreset(clip, name) {
  const { [name]: _value, ...values } = clip.values ?? {};
  const { [name]: _keyframes, ...keyframes } = clip.keyframes ?? {};
  return { ...clip, values, keyframes };
}
function storingPreset(timeline2, id, { slot, params, at }) {
  const found2 = findClip(timeline2, id);
  if (!found2) return timeline2;
  const { clip, target } = found2;
  const values = Object.fromEntries(params.filter((param) => param.kind !== "event").map((param) => [param.name, valueOf2(timeline2, clip, param, at)]));
  const followed2 = presetOf(timeline2, clip);
  const animations2 = Object.fromEntries(Object.entries(followed2?.animations ?? {}).filter(([name]) => !setsItself(clip, name)));
  const stored = withPreset(timeline2, { scene: clip.scene, slot, preset: { ...followed2, values, animations: animations2 } });
  return withClip(stored, target, { ...clip, preset: slot, values: {} });
}
function keyframeBeside(timeline2, id, name, { time, by }) {
  const found2 = findClip(timeline2, id);
  if (!found2) return void 0;
  const ofScene = clipsOn(timeline2, found2.target).filter((clip) => clip.scene === found2.clip.scene);
  const moments2 = ofScene.flatMap((clip) => keyframesOf(clip, name).filter(({ at }) => isInside(clip, at)).map(({ at }) => ({ clip: clip.id, time: clip.start + at })));
  return moments2.filter((moment) => (moment.time - time) * by > 0.03).sort((a, b) => (a.time - b.time) * by)[0];
}

// src/extensions/timeline/model/values/camera-keys.ts
var NEAR3 = 0.03;
function cameraKeyTimes(clip, camera) {
  const all = camera.flatMap(({ name }) => keyframesOf(clip, name).map(({ at }) => at)).filter((at) => isInside(clip, at)).sort((a, b) => a - b);
  return all.filter((at, k) => k === 0 || at - all[k - 1] >= NEAR3);
}
function withCameraKey(timeline2, clip, { at, camera }) {
  const keyed = camera.reduce((next, param) => withKeyframe(next, param.name, at, valueOf2(timeline2, clip, param, at)), clip);
  const values = Object.fromEntries(Object.entries(keyed.values ?? {}).filter(([name]) => !camera.some((param) => param.name === name)));
  return { ...keyed, values };
}
function withoutCameraKey(clip, at, camera) {
  return camera.reduce((next, { name }) => withoutKeyframe(next, name, at), clip);
}
function cameraKeyNear(clip, at, near, camera) {
  return cameraKeyTimes(clip, camera).reduce((best, time) => Math.abs(time - at) <= near && (best === null || Math.abs(time - at) < Math.abs(best - at)) ? time : best, null);
}

// src/extensions/timeline/editor/camera-keys.ts
var NEAR_FRAMES = 2;
var CameraKeys = class {
  #editor;
  constructor(editor) {
    this.#editor = editor;
  }
  /** The clip whose camera the keys are of: the selected one, else the one at the playhead; null: none, or its scene has no camera. */
  get clip() {
    const editor = this.#editor;
    const { timeline: timeline2 } = editor.session;
    const clip = editor.selected?.clip ?? (timeline2 && clipAt(timeline2, editor.editTarget, editor.playhead));
    const scene = clip && sceneById(editor.show.state, clip.scene);
    const camera = scene?.camera ? cameraParams(scene.params) : null;
    return clip && camera ? { clip, camera } : null;
  }
  /** The camera keys of that clip, in the timeline's seconds. */
  get times() {
    const found2 = this.clip;
    return found2 ? cameraKeyTimes(found2.clip, found2.camera).map((at) => found2.clip.start + at) : [];
  }
  /** A key of the camera as it is at the playhead (with SNAP on the nearest beat of the song there). One undo step. */
  key() {
    const editor = this.#editor;
    const found2 = this.clip;
    if (!found2 || !editor.session.isEditable) return editor.say(found2 ? "The timeline is locked: it is on air." : "No clip with a 3D camera here.");
    const { clip, camera } = found2;
    const at = Math.min(clip.length, Math.max(0, this.#snapped(editor.playhead) - clip.start));
    editor.session.change((now) => withChangedClip(now, clip.id, (changed) => withCameraKey(now, changed, { at, camera })));
    editor.view.change({ clip: clip.id, keyframe: { name: camera[0].name, at } });
    editor.noteEdit(clip.start + at);
  }
  /** To the next camera key (`by` 1) or the one before. */
  go(by) {
    const editor = this.#editor;
    const now = editor.playhead;
    const next = this.times.filter((time) => (time - now) * by > 0.01).sort((a, b) => (a - b) * by)[0];
    if (next !== void 0) editor.seek(next);
  }
  /** The camera key at the playhead goes. */
  remove() {
    const editor = this.#editor;
    const found2 = this.clip;
    if (!found2 || !editor.session.isEditable) return;
    const at = cameraKeyNear(found2.clip, editor.playhead - found2.clip.start, NEAR_FRAMES / editor.frameRate, found2.camera);
    if (at === null) return editor.say("No camera key at the playhead.");
    editor.session.change((now) => withChangedClip(now, found2.clip.id, (clip) => withoutCameraKey(clip, at, found2.camera)));
    editor.view.change({ keyframe: null });
  }
  #snapped(time) {
    const { timeline: timeline2 } = this.#editor.session;
    const song = this.#editor.view.now.snaps && timeline2 ? songAt(timeline2, time) : void 0;
    return song ? nearestBeat(song, time) : time;
  }
};

// src/extensions/timeline/editor/wheel-edits.ts
var TRIMS = { trimIn: trimStart, trimOut: trimEnd, roll, slide, slipSource: slip, slipDestination: slip };
var STEPS_PER_PLACE = 3;
var WheelEdits = class {
  #editor;
  #changed = new EventEmitter();
  #turning = null;
  constructor(editor) {
    this.#editor = editor;
  }
  /** After an edit began or ended. */
  onDidChange = this.#changed.event;
  /** The edit under way and its clip (null: none). */
  get now() {
    return this.#turning && { edit: this.#turning.edit, clip: this.#turning.clip };
  }
  /** Its key went down: the edit begins on the clip there is now (it is selected). */
  hold(edit) {
    if (!this.#isOnMarks(edit)) this.#follow(edit);
  }
  /** The wheel turned `steps` while the key of `edit` is held. In Source mode TRIM IN and TRIM OUT move the source's marks. */
  turn(edit, steps2) {
    if (this.#isOnMarks(edit)) return this.#editor.deck.moveMark(edit === "trimIn" ? "in" : "out", steps2 / this.#editor.frameRate);
    const turning = this.#follow(edit);
    if (!turning) return;
    turning.steps += steps2;
    const units = { snaps: this.#editor.view.now.snaps, frameRate: this.#editor.frameRate, steps: turning.steps };
    turning.gesture.update((before) => withFittingDissolves(this.#edited(before, edit, turning.clip, units)));
  }
  /** The key came up: the edit is one step to undo. */
  end() {
    const turning = this.#turning;
    if (!turning) return;
    this.#turning = null;
    turning.gesture.end();
    const timeline2 = this.#editor.session.timeline;
    const clip = timeline2 && findClip(timeline2, turning.clip)?.clip;
    if (clip) this.#editor.noteEdit(turning.edit === "trimOut" || turning.edit === "roll" ? endOf(clip) : clip.start);
    this.#changed.fire();
  }
  #isOnMarks(edit) {
    return !!this.#editor.view.now.source && (edit === "trimIn" || edit === "trimOut");
  }
  #edited(before, edit, clip, units) {
    if (edit === "transitionDuration") return this.#longer(before, clip, units.steps);
    if (edit === "move") return moved2(before, clip, Math.trunc(units.steps / STEPS_PER_PLACE));
    const found2 = findClip(before, clip)?.clip;
    return found2 ? TRIMS[edit](before, clip, seconds(before, edit, found2, units)) : before;
  }
  #longer(before, clip, steps2) {
    const { transitions } = this.#editor;
    const dissolve = transitions.lengthened;
    return dissolve && dissolve.clip.id === clip ? transitions.longer(before, dissolve, steps2) : before;
  }
  /** The edit under way, or a new one when it was another edit. */
  #follow(edit) {
    if (this.#turning?.edit === edit) return this.#turning;
    this.end();
    const clip = this.#clipOf(edit);
    if (clip === null) {
      this.#editor.say(edit === "transitionDuration" ? "no dissolve there" : "no clip there");
      return null;
    }
    const gesture = this.#editor.session.begin();
    this.#turning = gesture && { edit, clip, gesture, steps: 0 };
    this.#changed.fire();
    return this.#turning;
  }
  /** The clip the edit changes: for a dissolve the clip after its edit. */
  #clipOf(edit) {
    if (edit === "transitionDuration") return this.#editor.transitions.lengthened?.clip.id ?? null;
    return this.#editor.clipToEdit(edit);
  }
};
function seconds(before, edit, clip, { snaps, frameRate: frameRate2, steps: steps2 }) {
  const edge = edit === "trimOut" || edit === "roll" ? endOf(clip) : edit === "slide" ? clip.start : null;
  const song = snaps ? songAt(before, edge ?? clip.start) : void 0;
  if (!song) return steps2 / frameRate2;
  const count2 = Math.round(steps2);
  if (edge === null) return count2 * 60 / song.grid.bpm;
  return stepThrough(beatsAround(song, edge, 1, Math.abs(count2)), edge, count2) - edge;
}

// src/extensions/timeline/editor/editor.ts
var SNAPS_PX = 9;
var SECONDS_FROM_PX = 14;
var FALLBACK_RATE2 = 50;
var Editor = class {
  show;
  view = new ViewState();
  player;
  session;
  peaks;
  /** The dissolves between clips. */
  transitions = new Transitions(this);
  /** Tells the operator something. */
  say;
  /** Edits made by turning a wheel (the Speed Editor's). */
  wheel = new WheelEdits(this);
  /** Source mode: a scene to put into the timeline. */
  deck = new SourceDeck(this);
  /** The playhead moved by a wheel. */
  navigation = new Navigation(this);
  /** The last edit played again (RVW). */
  review = new Review(this);
  /** The keys of a 3D scene's camera (Key camera). */
  cameraKeys = new CameraKeys(this);
  /** Where the last edit by a controller was (seconds; null: none since the page opened): RVW plays it. */
  #lastEdit = null;
  constructor(show2, ports) {
    this.show = show2;
    this.say = (message) => ports.say(message);
    this.peaks = new Peaks(ports.fetchPeaks);
    this.player = new Player(show2, ports.ask);
    this.session = new EditingSession(show2, ports);
  }
  /** After what is open or selected, what is in the timeline, or a waveform changed. */
  onDidChange(listener) {
    return Disposable.from(this.view.onDidChange(listener), this.session.onDidChange(listener), this.peaks.onDidChange(listener), this.wheel.onDidChange(listener));
  }
  /** The playhead of the open timeline (seconds). */
  get playhead() {
    return this.player.positionOf(this.view.now.scene);
  }
  get targets() {
    return trackTargets(this.show.state.live.mes, this.session.timeline);
  }
  /** The selected clip and its track. */
  get selected() {
    const { timeline: timeline2 } = this.session;
    return timeline2 && findClip(timeline2, this.view.now.clip);
  }
  get selectedSong() {
    const { timeline: timeline2 } = this.session;
    return timeline2 ? findSong(timeline2, this.view.now.song) : void 0;
  }
  /** The track an edit without a selected clip is made on: the selected clip's, else the active ME's background. */
  get editTarget() {
    return this.selected?.target ?? { me: this.show.activeMe.name };
  }
  /** The Smart Indicator: the edit nearest the playhead on the selected clip's track, else on any (null: no clips). */
  get smartEdit() {
    const { timeline: timeline2 } = this.session;
    return timeline2 && smartEdit(timeline2, this.selected ? [this.selected.target] : this.targets, this.playhead);
  }
  /** Frames per second of the active ME: a step of the wheel. */
  get frameRate() {
    return this.show.state.live.mes[this.show.state.show.activeMe]?.frameRate || FALLBACK_RATE2;
  }
  /** The clip an edit by the wheel changes, as in Resolve's cut page, at the Smart Indicator: TRIM IN the clip that starts there,
   *  TRIM OUT and ROLL the one that ends there, SLIP SRC the one before it, SLIP DEST the one after; SLIDE and MOVE the selected
   *  clip, else the one at the playhead. It is selected. null: there is none. */
  clipToEdit(edit) {
    const { timeline: timeline2 } = this.session;
    if (!timeline2) return null;
    const smart = this.smartEdit;
    const atPlayhead = () => this.selected?.clip ?? clipAt(timeline2, this.editTarget, this.playhead) ?? smart?.after;
    const byEdit = {
      trimIn: () => smart?.after ?? smart?.before,
      trimOut: () => smart?.before ?? smart?.after,
      roll: () => smart?.before,
      slipSource: () => smart?.before ?? smart?.after,
      slipDestination: () => smart?.after ?? smart?.before,
      slide: atPlayhead,
      move: atPlayhead
    };
    const clip = byEdit[edit]() ?? null;
    if (clip && clip.id !== this.view.now.clip) this.view.select(clip.id);
    return clip?.id ?? null;
  }
  get lastEdit() {
    return this.#lastEdit;
  }
  /** A controller edited at `at`: RVW plays it. */
  noteEdit(at) {
    this.#lastEdit = at;
  }
  /** Whether the songs can be changed now: not while their track is locked. */
  get canEditSongs() {
    return this.session.isEditable && !this.view.now.locksSongs;
  }
  /** The sound files beside the open timeline. */
  get songFiles() {
    return this.show.state.sound.songs[this.view.now.scene ?? ""] ?? [];
  }
  get selectedKeyframe() {
    const { keyframe } = this.view.now;
    const { selected } = this;
    return keyframe && selected ? keyframeAt(selected.clip, keyframe.name, keyframe.at) : void 0;
  }
  /** What attracts a dragged edge at this scale. */
  get magnet() {
    const { snaps, pixelsPerSecond } = this.view.now;
    return { reach: snaps ? SNAPS_PX / pixelsPerSecond : 0, playhead: this.playhead, seconds: pixelsPerSecond >= SECONDS_FROM_PX, beat: (time) => this.#beatNear(time) };
  }
  /** The nearest beat of the song at `time`, where beats are far enough apart. */
  #beatNear(time) {
    const { timeline: timeline2 } = this.session;
    const song = timeline2 && songAt(timeline2, time);
    const isFine = !!song && 60 / song.grid.bpm * this.view.now.pixelsPerSecond >= SECONDS_FROM_PX;
    return isFine ? nearestBeat(song, time) : null;
  }
  /** Plays or stops; in Source mode the source tape; a review ends. */
  playOrStop() {
    if (this.review.isRunning) return this.review.stop();
    if (this.view.now.source) return this.deck.playOrStop();
    const { scene } = this.view.now;
    if (scene) this.player.playOrStop(scene);
  }
  seek(at) {
    const { scene } = this.view.now;
    if (scene) this.player.seek(scene, at);
  }
  /** The playhead `seconds` on (back: negative); in Source mode the source playhead. */
  seekBy(seconds2) {
    this.navigation.seekBy(seconds2);
  }
  /** The In (`"in"`) or Out mark at the playhead; in Source mode the source's. */
  mark(which) {
    if (this.view.now.source) return this.deck.mark(which);
    this.view.change({ marks: { ...this.view.now.marks, [which]: this.playhead } });
  }
  /** No marks: the timeline's, and the source's. */
  clearMarks() {
    this.deck.clearMarks();
    this.view.change({ marks: NO_MARKS });
  }
  /** No In (`"in"`) or no Out mark; in Source mode the source's. */
  clearMark(which) {
    const { source, marks } = this.view.now;
    if (source) this.view.change({ source: { ...source, [which]: null } });
    else this.view.change({ marks: { ...marks, [which]: null } });
  }
  /** The multiview shows the preview whole, or its tiles again (FULL VIEW). */
  toggleFullView() {
    this.view.change({ fullView: !this.view.now.fullView });
  }
  /** SPLIT on the Speed Editor: all clips at the playhead in two; where the playhead is at a split, its parts are one again. */
  splitOrJoin() {
    const { timeline: timeline2 } = this.session;
    if (!timeline2) return;
    const near = 1 / this.frameRate;
    const splits = this.targets.flatMap((target) => splitAt(timeline2, target, this.playhead, near) ?? []);
    const at = this.playhead;
    if (splits.length) this.session.change((now) => splits.reduce(joined2, now));
    else this.session.change((now) => this.targets.flatMap((target) => clipAt(now, target, at) ?? []).reduce((next, clip) => split(next, clip.id, at), now));
    this.noteEdit(at);
  }
  /** The selected clip goes, else the one at the playhead; the clips after it on its track close the gap. */
  rippleDelete() {
    const { timeline: timeline2 } = this.session;
    const clip = this.selected?.clip ?? (timeline2 && clipAt(timeline2, this.editTarget, this.playhead));
    if (!clip) return;
    this.session.change((now) => withFittingDissolves(rippleDelete(now, clip.id)));
    this.view.select(null);
    this.noteEdit(clip.start);
  }
  /** To the next whole second (`by` 1) or the one before (-1). */
  step(by) {
    const at = this.playhead;
    this.seek(by > 0 ? Math.floor(at + 0.02) + 1 : Math.ceil(at - 0.02) - 1);
  }
  /** On the preview of the MEs it has clips for (the show puts it on all of them). It goes on air on the live screen. */
  cue() {
    const { scene } = this.view.now;
    if (!scene) return;
    const { activeMe } = this.show.state.show;
    const { mes: mes2 } = this.show.state.live;
    const plays = (name) => this.session.timeline?.tracks.some(({ target, clips }) => target.me === name && clips.length);
    const me = plays(mes2[activeMe].name) ? activeMe : Math.max(0, mes2.findIndex(({ name }) => plays(name)));
    this.show.send({ me, do: "cue", scene });
  }
  /** The selected clip or song in two at the playhead; without one, all clips that are there. */
  split() {
    const { selected, selectedSong: song, playhead, targets } = this;
    if (song) return this.canEditSongs ? this.session.change((now) => splitSong(now, song.id, playhead)) : void 0;
    this.session.change((now) => {
      const clips = selected ? [selected.clip] : targets.flatMap((target) => clipAt(now, target, playhead) ?? []);
      return clips.reduce((next, clip) => split(next, clip.id, playhead), now);
    });
  }
  /** The selected keyframe goes; without one, the selected clip, song or dissolve (a cut then). */
  remove() {
    if (this.transitions.selected) return this.#removeDissolve();
    if (this.selectedSong) return this.#removeSong(this.selectedSong.id);
    const { clip: id, keyframe } = this.view.now;
    if (id === null || !this.selected || !this.session.isEditable) return;
    if (this.selectedKeyframe && keyframe) this.session.change((now) => withChangedClip(now, id, (clip) => withoutKeyframe(clip, keyframe.name, keyframe.at)));
    else this.session.change((now) => withoutClip(now, id));
    this.view.select(keyframe ? id : null);
  }
  #removeDissolve() {
    this.transitions.cut();
    this.view.select(null);
  }
  #removeSong(id) {
    if (!this.canEditSongs) return;
    this.session.change((now) => withoutSong(now, id));
    this.view.select(null);
  }
  /** Another way from the selected keyframe to the next one. */
  ease(ease) {
    const { clip: id, keyframe } = this.view.now;
    if (id !== null && keyframe) this.session.change((now) => withChangedClip(now, id, (clip) => withEase(clip, keyframe.name, keyframe.at, ease)));
  }
  /** Nothing is selected: first no keyframe, then no clip, song or dissolve. */
  deselect() {
    this.view.select(this.view.now.keyframe ? this.view.now.clip : null);
  }
  toggleSnaps() {
    this.view.change({ snaps: !this.view.now.snaps });
  }
  toggleLanes() {
    this.view.change({ showsLanes: !this.view.now.showsLanes, keyframe: null });
  }
};

// src/extensions/timeline/screen/edited-timeline.ts
var SAY_AGAIN_MS = 1e3;
var EditedTimeline = class {
  #editor;
  #said = null;
  #saidView = null;
  #cued = null;
  #sayAgain;
  constructor(editor) {
    this.#editor = editor;
  }
  /** `scene`: the one open on this screen now; null: another screen is shown, or none is open. */
  follow(scene) {
    if (scene !== this.#said || scene !== null && this.#view !== this.#saidView) this.#say(scene);
    if (scene !== null) this.#cueOnce(scene);
  }
  dispose() {
    this.follow(null);
  }
  #say(scene) {
    const { show: show2 } = this.#editor;
    if (this.#said !== null && this.#said !== scene) show2.send({ do: "closeTimeline", scene: this.#said });
    if (scene !== this.#said) this.#cued = null;
    this.#said = scene;
    this.#saidView = this.#view;
    clearInterval(this.#sayAgain);
    if (scene === null) return;
    const say = () => show2.send({ do: "editTimeline", scene, view: this.#view });
    say();
    this.#sayAgain = setInterval(say, SAY_AGAIN_MS);
  }
  get #view() {
    const { fullView, source } = this.#editor.view.now;
    return !fullView ? "tiles" : source ? "preview" : "timeline";
  }
  /** (Its MEs are known once its tracks are here.) */
  #cueOnce(scene) {
    const { session, show: show2 } = this.#editor;
    if (this.#cued === scene || !session.timeline || !session.state) return;
    this.#cued = scene;
    const isCued = show2.state.live.mes.some(({ preview }) => preview?.scene === scene);
    if (!isCued && !session.state.onAir) this.#editor.cue();
  }
};

// src/extensions/timeline/clip-strip/clip-target.ts
var ClipTarget = class {
  scene;
  size;
  clipId;
  #editor;
  /** The control in hand: `at` is where the clip was when it was touched, so that a movement while the time goes on stays one
   *  value. */
  #held = null;
  constructor(editor, clipId, { scene, size }) {
    this.#editor = editor;
    this.clipId = clipId;
    this.scene = scene;
    this.size = size;
  }
  onDidChange = (listener) => this.#editor.onDidChange(listener);
  get isHeld() {
    return this.#held !== null;
  }
  get movedNote() {
    return this.#editor.session.isEditable ? "It has keyframes: set it with the playhead in the clip." : "The timeline is locked: it is on air.";
  }
  /** The playhead, in seconds after the clip's start; beside the clip: at its nearer end. */
  get at() {
    const clip = this.#clip;
    return clip ? Math.min(clip.length, Math.max(0, this.#editor.playhead - clip.start)) : 0;
  }
  /** The playhead is in the clip. */
  get isAtPlayhead() {
    const clip = this.#clip;
    return !!clip && isInside(clip, this.#editor.playhead - clip.start);
  }
  isShown() {
    return this.#editor.view.now.clip === this.clipId && !!this.#clip;
  }
  valueOf(param) {
    const { timeline: timeline2 } = this.#editor.session;
    const clip = this.#clip;
    if (!timeline2 || !clip) return param.default;
    return valueOf2(timeline2, clip, param, this.#heldAt(param) ?? this.at);
  }
  /** (A value that moves has its keyframes in the clip: with the playhead beside it there is none to change.) */
  isMoved(param) {
    if (!this.#editor.session.isEditable) return true;
    const clip = this.#clip;
    return !!clip && keyframesOf(clip, param.name).length > 0 && !this.isAtPlayhead && this.#heldAt(param) === void 0;
  }
  hold(param, held) {
    if (!held) return this.release();
    if (this.#held?.name === param.name || this.isMoved(param)) return;
    this.release();
    const gesture = this.#editor.session.begin();
    if (gesture) this.#held = { name: param.name, at: this.at, gesture };
  }
  /** The control in hand is let go. */
  release() {
    const held = this.#held;
    this.#held = null;
    held?.gesture.end();
  }
  set(param, value) {
    if (this.isMoved(param)) return;
    const at = this.#heldAt(param) ?? this.at;
    this.change((clip) => withValue(clip, param.name, at, value), param);
  }
  /** Several values at once (a camera's eight): one change, at the moment the first of them was taken in hand. */
  setGroup(values) {
    const settable = values.filter(([param]) => !this.isMoved(param));
    const held = settable.find(([param]) => this.#heldAt(param) !== void 0)?.[0];
    const at = (held && this.#heldAt(held)) ?? this.at;
    this.change((clip) => settable.reduce((next, [param, value]) => withValue(next, param.name, at, value), clip), held);
  }
  /** Changes the clip; while `param` is in hand it is part of that change. */
  change(how, param) {
    const changed = (now) => withChangedClip(now, this.clipId, how);
    if (param && this.#held?.name === param.name) this.#held.gesture.update(changed);
    else this.#editor.session.change(changed);
  }
  /** What is half typed would be on air. */
  waitsForEnter() {
    return !!this.#editor.session.state?.onAir;
  }
  get #clip() {
    const { timeline: timeline2 } = this.#editor.session;
    return (timeline2 && findClip(timeline2, this.clipId)?.clip) ?? void 0;
  }
  #heldAt(param) {
    return this.#held?.name === param.name ? this.#held.at : void 0;
  }
};

// src/extensions/timeline/clip-strip/keyframe-nav.ts
function keyframeNav(editor, target, param) {
  const { name } = param;
  const go = (by) => () => goToKeyframe(editor, target.clipId, name, by);
  const here = navButton("a keyframe at the playhead: set, or removed", `${param.label}: keyframe here`, () => setOrRemove(editor, target, param));
  here.append(html2`<i class="keyframe-nav__diamond"></i>`);
  const reset = navButton("back to the preset", `${param.label}: back to the preset`, () => target.change((clip) => followingPreset(clip, name)));
  reset.append("↺");
  const [before, next] = [navButton("the keyframe before", `${param.label}: keyframe before`, go(-1)), navButton("the next keyframe", `${param.label}: next keyframe`, go(1))];
  before.append("‹");
  next.append("›");
  const sync = () => {
    const clip = editor.selected?.clip;
    if (!clip) return;
    here.classList.toggle("keyframe-nav__button--keyed", keyframesOf(clip, name).length > 0);
    here.classList.toggle("keyframe-nav__button--here", !!keyframeAt(clip, name, target.at));
    here.disabled = !target.isAtPlayhead;
    reset.disabled = !setsItself(clip, name);
  };
  return { element: html2`<div class="keyframe-nav">${before}${here}${next}${reset}</div>`, sync };
}
function navButton(hint, label3, act) {
  return html2`<button class="keyframe-nav__button" title=${hint} aria-label=${label3} onclick=${act}></button>`;
}
function setOrRemove(editor, target, param) {
  const { timeline: timeline2 } = editor.session;
  const clip = editor.selected?.clip;
  if (!timeline2 || !clip || !target.isAtPlayhead) return;
  const { at } = target;
  const isThere = !!keyframeAt(clip, param.name, at);
  const value = valueOf2(timeline2, clip, param, at);
  target.change((now) => isThere ? withoutKeyframe(now, param.name, at) : withKeyframe(now, param.name, at, value));
  if (editor.view.now.showsLanes) editor.view.change({ keyframe: isThere ? null : { name: param.name, at } });
}
function goToKeyframe(editor, clip, name, by) {
  const { timeline: timeline2 } = editor.session;
  const next = timeline2 && keyframeBeside(timeline2, clip, name, { time: editor.playhead, by });
  if (!next) return;
  editor.view.select(next.clip);
  editor.seek(next.time);
}

// src/extensions/timeline/clip-strip/clip-strip.ts
var PRESET_SLOTS2 = 14;
var USUAL_SIZE = [1920, 1080];
var ClipStrip = class {
  element = html2`<div class="clip-strip"></div>`;
  #editor;
  #controls;
  #builtFrom = "";
  #target = null;
  #values = [];
  #presets = [];
  constructor(editor, controls) {
    this.#editor = editor;
    this.#controls = controls;
  }
  draw() {
    const { selected, show: show2 } = this.#editor;
    this.element.hidden = !!this.#editor.selectedSong;
    if (!selected) return this.#say("");
    const { clip, target } = selected;
    const scene = sceneById(show2.state, clip.scene);
    if (!scene) return this.#say(`${clip.scene} is not in the show any more.`);
    this.#build(clip, target, scene);
    this.#sync(clip);
  }
  /** Makes the controls again: there are more kinds of them. */
  forget() {
    this.#builtFrom = "";
  }
  #say(note) {
    this.#target?.release();
    this.#target = null;
    this.#values = this.#presets = [];
    this.#builtFrom = "";
    if (this.element.textContent !== note) this.element.replaceChildren(html2`<p class="clip-strip__note">${note}</p>`);
  }
  #build(clip, target, scene) {
    if (this.#target?.isHeld && this.#target.isShown()) return;
    const { show: show2, view } = this.#editor;
    const size = show2.state.live.mes.find((me) => me.name === target.me)?.size ?? USUAL_SIZE;
    const from2 = JSON.stringify([view.now.scene, clip.id, target, scene.id, scene.params, scene.paramsKnown, scene.images, nameOf(show2.state, scene.id), size]);
    if (from2 === this.#builtFrom) return;
    this.#target?.release();
    this.#builtFrom = from2;
    const controlled = this.#target = new ClipTarget(this.#editor, clip.id, { scene, size });
    const params = scene.params.filter((param) => param.kind !== "event");
    this.#presets = Array.from({ length: PRESET_SLOTS2 }, (_, k) => this.#preset(controlled, params, k + 1));
    const camera = this.#controls.createCamera(scene, controlled);
    const own = params.filter((param) => !camera?.names.has(param.name));
    this.#values = [...camera ? [{ control: camera.control, nav: { sync: () => {
    } } }] : [], ...own.flatMap((param) => this.#value(controlled, param))];
    this.element.replaceChildren(
      html2`<div class="clip-strip__head">
        <div class="clip-strip__title">${nameOf(show2.state, scene.id)}<span class="clip-strip__kind">clip on ${targetName(target)}</span></div>
        <div class="clip-strip__presets">${this.#presets}</div>
      </div>`,
      html2`<div class="controls clip-strip__values">${this.#values.map(({ control }) => control.element)}</div>`,
      ...params.length ? [] : [html2`<p class="clip-strip__note">${whyEmpty2(scene)}</p>`]
    );
  }
  #value(target, param) {
    const control = this.#controls.create(param, target);
    if (!control) return [];
    const nav = keyframeNav(this.#editor, target, param);
    control.element.append(nav.element);
    return [{ control, nav }];
  }
  #preset(target, params, slot) {
    const { session } = this.#editor;
    const follow2 = () => {
      if (session.timeline?.presets[target.scene.id]?.[slot]) target.change((clip) => ({ ...clip, preset: slot, values: {} }));
    };
    const store = () => {
      const { at } = target;
      session.change((now) => storingPreset(now, target.clipId, { slot, params, at }));
    };
    const button3 = holdButton(String(slot), { tap: follow2, hold: store });
    button3.title = "tap: the clip follows it · hold: store";
    return button3;
  }
  #sync(clip) {
    const { session } = this.#editor;
    this.element.classList.toggle("clip-strip--locked", !session.isEditable);
    for (const { control, nav } of this.#values) {
      control.sync();
      nav.sync();
      control.element.classList.toggle("clip-strip__value--own", setsItself(clip, control.param.name));
    }
    const stored = session.timeline?.presets[clip.scene] ?? {};
    this.#presets.forEach((button3, k) => {
      button3.classList.toggle("hold-button--full", !!stored[k + 1]);
      button3.classList.toggle("clip-strip__preset--followed", clip.preset === k + 1 && !!stored[k + 1]);
    });
  }
};
function whyEmpty2(scene) {
  return scene.paramsKnown ? "This scene has nothing to set." : "Its controls show here once it has run (cue it in Live, or play the timeline over it).";
}

// src/extensions/timeline/library/add-scene.ts
var MARGIN3 = 8;
function addScene(editor, window3, { anchor, target, time, x }) {
  const { session, show: show2, view } = editor;
  const { timeline: timeline2 } = session;
  if (!timeline2) return;
  const choose = (scene, preset) => {
    window3.closeFlyout();
    const now = session.timeline;
    if (!now) return;
    const id = freshId(now);
    const wanted = sceneToAdd(show2.state, scene, preset);
    session.change((before) => withNewClip(before, id, wanted, { time, target }));
    view.select(id);
  };
  const row6 = (scene) => {
    const { name, picture: picture2 } = tileContent(show2.state, scene);
    const slots = Object.keys(timeline2.presets[scene.id] ?? sceneToAdd(show2.state, scene.id).presets).map(Number);
    return html2`<div class="add-scene">
      <button class="scene-tile add-scene__scene" style=${picture2} onclick=${() => choose(scene.id)}>${name}</button>
      ${slots.map((slot) => html2`<button class="add-scene__preset" onclick=${() => choose(scene.id, slot)} aria-label=${`${name.textContent} preset ${slot}`}>${slot}</button>`)}
    </div>`;
  };
  placeAt(window3.openFlyout(anchor, html2`<div><h4>Scene, and its presets</h4>${fittingFirst(clipScenes(show2.state), target).map(row6)}</div>`), x);
}
function placeAt(flyout, x) {
  if (!flyout || x === void 0) return;
  flyout.element.style.left = `${Math.max(MARGIN3, Math.min(innerWidth - flyout.element.offsetWidth - MARGIN3, x))}px`;
}
function fittingFirst(scenes, target) {
  const fits = (scene) => scene.look.role === "key" === (target.dsk !== void 0);
  return [...scenes.filter(fits), ...scenes.filter((scene) => !fits(scene))];
}

// src/extensions/timeline/songs/linked-songs.ts
var LinkedSongs = class {
  #parts;
  #folders;
  #content;
  #place = null;
  constructor(parts) {
    this.#parts = parts;
    const { editor, window: window3, server } = parts;
    this.#folders = new LinkedFolders({ show: editor.show, server, choose: (file) => this.#choose(file), say: (message) => window3.showMessage(message) });
    this.#content = html2`<div class="linked-songs">${this.#folders.element}</div>`;
  }
  open(place4) {
    const flyout = this.#parts.window.openFlyout(place4.anchor, this.#content);
    if (!flyout) return;
    this.#place = place4;
    placeAt(flyout, place4.x);
    void this.#folders.open().then(() => {
      flyout.place();
      placeAt(flyout, place4.x);
      this.#folders.focusSearch();
    });
    flyout.onDidClose(() => this.#place = null);
  }
  /** After the show's state changed: a folder may have been linked or unlinked. */
  follow() {
    this.#folders.follow();
  }
  #choose(file) {
    const { editor, window: window3, waiting } = this.#parts;
    const { scene } = editor.view.now;
    const place4 = this.#place;
    window3.closeFlyout();
    if (!scene || !place4) return;
    editor.show.send({ timeline: scene, do: "addSongFile", file });
    waiting.add({ scene, files: [file], time: place4.time });
    waiting.placeReady();
  }
};

// src/extensions/timeline/built-from.ts
var BuiltFrom = class {
  #last = null;
  isOutdated(...from2) {
    const isSame2 = this.#last?.length === from2.length && from2.every((each, k) => each === this.#last[k]);
    this.#last = from2;
    return !isSame2;
  }
};

// src/extensions/timeline/model/songs/channel-outputs.ts
function songOutputs({ outputs }) {
  return outputs.filter(({ role }) => role === "pa");
}
function outputsOf(settings3, channels, chosen) {
  const ids = songOutputs(settings3).map(({ id }) => id);
  const each = (of2) => Array.from({ length: channels }, (_, channel) => of2(channel));
  if (chosen) return each((channel) => (chosen[channel] ?? []).filter((id) => ids.includes(id)));
  return channels === 1 ? [ids.slice(0, 2)] : each((channel) => ids.slice(channel, channel + 1));
}
function toggled(heard, channel, output) {
  const change = (ids) => ids.includes(output) ? ids.filter((id) => id !== output) : [...ids, output];
  return heard.map((ids, k) => k === channel ? change(ids) : ids);
}

// src/extensions/timeline/songs/song-box.ts
var NUMBERS_APART = 52;
function songBox(song, { isSelected, isLocked, file, wave: wave2, pixelsPerSecond, px: px2 }) {
  const problem = songProblem(file);
  const look2 = classes("song", isSelected && "song--selected", isLocked && "song--locked", problem && "song--missing");
  const numbers = barsOf(song, NUMBERS_APART / pixelsPerSecond).filter((at) => barNumber(song, at) > 0);
  return html2`<div class=${look2} data-song=${song.id} title=${problem ? `${song.file}: ${problem}` : song.file} style=${{ left: px2(song.start), width: px2(song.length) }}>
    ${wave2}
    ${numbers.map((at) => html2`<i class="song__number" style=${{ left: px2(at) }}>${barNumber(song, at)}</i>`)}
    <b class="song__name">${fileName(song.file)}${problem ? ` · ${problem}` : ""}<span class="song__tempo">${tempoText(song.grid.bpm)} BPM</span></b>
    <i class="song__edge song__edge--start" data-part="start"></i><i class="song__edge song__edge--end" data-part="end"></i>
  </div>`;
}
function songProblem(file) {
  return file ? file.error : "its file is not there";
}
function tempoText(bpm) {
  return String(Math.round(bpm * 10) / 10);
}

// src/extensions/timeline/songs/song-strip.ts
var NUDGE = 0.01;
var SongStrip = class {
  element = html2`<div class="song-strip" hidden></div>`;
  #editor;
  #from = new BuiltFrom();
  constructor(editor) {
    this.#editor = editor;
  }
  draw() {
    const { selectedSong: song, canEditSongs, songFiles } = this.#editor;
    this.element.hidden = !song;
    if (!song) return;
    if (!this.#from.isOutdated(song, JSON.stringify(songFiles), this.#editor.show.state.sound.settings, canEditSongs)) return;
    const file = songFiles.find((each) => each.file === song.file);
    const problem = songProblem(file);
    this.element.classList.toggle("song-strip--locked", !canEditSongs);
    morphChildren(this.element, [
      html2`<div class="song-strip__title">${fileName(song.file)}<span class="song-strip__kind">song · ${timeText(song.length)}${song.from > 0 ? ` from ${timeText(song.from)} of the file` : ""}</span></div>`,
      ...problem ? [html2`<p class="song-strip__problem">It is not heard: ${problem}.</p>`] : [],
      row5("Tempo", this.#tempo(song, file)),
      row5("First beat", this.#firstBeat(song)),
      ...file?.channels ? [row5("Heard on", this.#outputs(song, file.channels))] : []
    ]);
  }
  #tempo(song, file) {
    const { grid: grid2 } = song;
    const found2 = file?.beat;
    const isFound = !!found2 && Math.abs(found2.bpm - grid2.bpm) < 5e-3 && Math.abs(found2.first - grid2.first) < 5e-4;
    const setGrid = (change) => () => this.#setGrid(song, change);
    return [
      this.#number(grid2.bpm, 2, { label: "beats per minute", save: (bpm) => this.#setGrid(song, (now) => withTempo(now, bpm)) }),
      html2`<span class="song-strip__unit">bpm</span>`,
      button("÷ 2", "half as many beats", setGrid((now) => scaled(now, 0.5))),
      button("× 2", "twice as many beats", setGrid((now) => scaled(now, 2))),
      ...found2 && !isFound ? [button(`as found: ${found2.bpm.toFixed(2)}`, "the tempo and first beat found in the sound", setGrid(() => ({ ...found2, pins: [] })))] : []
    ];
  }
  #firstBeat(song) {
    const { first } = song.grid;
    const setFirst = (at) => () => this.#setGrid(song, (now) => withFirstBeat(now, at(now.first)));
    const here = button("at the playhead", "a bar begins where the playhead is", () => this.#firstAtPlayhead(song));
    return [
      this.#number(first, 3, { label: "first beat, seconds in the file", save: (at) => this.#setGrid(song, (now) => withFirstBeat(now, at)) }),
      html2`<span class="song-strip__unit">s</span>`,
      button("−10 ms", "earlier", setFirst((at) => at - NUDGE)),
      button("+10 ms", "later", setFirst((at) => at + NUDGE)),
      here
    ];
  }
  #firstAtPlayhead(song) {
    const { playhead, session } = this.#editor;
    const isThere = session.timeline && songAt(session.timeline, playhead)?.id === song.id;
    if (!isThere) return this.#editor.say("put the playhead on the first beat of a bar in this song");
    this.#setGrid(song, (now) => withFirstBeat(now, playhead - song.start + song.from));
  }
  /** A line per channel of the file, a button per output. */
  #outputs(song, channels) {
    const { settings: settings3 } = this.#editor.show.state.sound;
    const heard = outputsOf(settings3, channels, song.outputs);
    const line = (ids, channel) => html2`<div class="song-strip__channel">
      <span class="song-strip__unit">channel ${channel + 1}</span>
      ${songOutputs(settings3).map(({ id, name }) => {
      const isOn2 = ids.includes(id);
      return html2`<button class=${classes("song-strip__button", isOn2 && "song-strip__button--on")} aria-pressed=${String(isOn2)} onclick=${() => this.#setOutputs(song, toggled(heard, channel, id))}>${name || `output ${id}`}</button>`;
    })}
      ${ids.length ? null : html2`<span class="song-strip__silent">not heard</span>`}
    </div>`;
    const usual = song.outputs ? [button("as usual", "the channels on the first outputs, in order", () => this.#setOutputs(song))] : [];
    return [html2`<div class="song-strip__channels">${heard.map(line)}${usual}</div>`];
  }
  #setOutputs(song, outputs) {
    this.#editor.session.change((now) => withChangedSong(now, song.id, ({ outputs: _before, ...others2 }) => outputs ? { ...others2, outputs } : others2));
  }
  #setGrid(song, change) {
    this.#editor.session.change((now) => withChangedSong(now, song.id, (before) => ({ ...before, grid: change(before.grid) })));
  }
  /** A field whose number counts when it is left, or with Enter. */
  #number(value, digits, { label: label3, save }) {
    const changed = (event) => {
      const input = event.target;
      const typed = parseFloat(input.value.replace(",", "."));
      if (Number.isFinite(typed)) save(typed);
      else input.value = value.toFixed(digits);
    };
    const leaveOnEnter = (event) => {
      if (event.key === "Enter") event.target.blur();
    };
    return html2`<input class="field song-strip__number" inputmode="decimal" aria-label=${label3} value=${value.toFixed(digits)} onchange=${changed} onkeydown=${leaveOnEnter}>`;
  }
};
function row5(label3, content) {
  return html2`<div class="song-strip__row"><span class="song-strip__label">${label3}</span><div class="song-strip__content">${content}</div></div>`;
}
function button(label3, hint, act) {
  return html2`<button class="song-strip__button" title=${hint} onclick=${act}>${label3}</button>`;
}

// src/extensions/timeline/songs/drop-files.ts
function takeDroppedFiles(element, { upload: upload2, timeAt, isOpen, say }) {
  onSoundFilesDropped(element, {
    light: (on) => element.classList.toggle("timelines--takes-files", on && isOpen()),
    take: (sounds, event) => {
      if (!isOpen()) return say("open a timeline first: the files go into its folder");
      void upload2.bringIn(sounds, timeAt(event));
    },
    say
  });
}

// src/extensions/timeline/songs/upload-song.ts
var UploadSong = class {
  #editor;
  #ports;
  /** The file picker; it has to be in the page. */
  element;
  /** Where the files picked next become songs; null: they only go into the folder. */
  #time = null;
  isRunning = false;
  constructor(editor, ports) {
    this.#editor = editor;
    this.#ports = ports;
    this.element = soundFilePicker((files2) => void this.bringIn(files2, this.#time));
  }
  /** Opens the file picker; the files become songs from `time` on (null: they only go into the folder). */
  pick(time) {
    this.#time = time;
    this.element.click();
  }
  /** `files` into the open timeline's folder, and from `time` on into the timeline. */
  async bringIn(files2, time) {
    const { scene } = this.#editor.view.now;
    if (!scene || !files2.length) return;
    this.#set(true);
    const names = [];
    try {
      for (const file of files2) names.push(await (this.#ports.send ?? sendSoundFile)(scene, file));
    } catch (error) {
      this.#ports.say(`upload: ${error instanceof Error ? error.message : error}`);
    }
    if (time !== null && names.length) this.#ports.waiting.add({ scene, files: names, time });
    this.#set(false);
  }
  #set(isRunning3) {
    this.isRunning = isRunning3;
    this.#ports.changed();
  }
};

// src/extensions/timeline/songs/waiting-songs.ts
var LONGEST_UNKNOWN_MS = 3e4;
var WaitingSongs = class {
  #editor;
  #say;
  #all = [];
  /** when each batch's first file was chosen, or its turn came */
  #since = /* @__PURE__ */ new WeakMap();
  constructor(editor, say) {
    this.#editor = editor;
    this.#say = say;
  }
  /** Those of the open timeline. */
  get here() {
    return this.#all.filter(({ scene }) => scene === this.#editor.view.now.scene);
  }
  add(batch) {
    this.#all.push(batch);
    this.#since.set(batch, Date.now());
  }
  /** Files the show has read meanwhile become songs. */
  placeReady() {
    const { session, view } = this.#editor;
    for (const batch of this.here) {
      const [name, ...files2] = batch.files;
      const file = this.#editor.songFiles.find((each) => each.file === name);
      const givenUp = this.#whyGivenUp(batch, !!file);
      if (givenUp) {
        this.#say(`not placed: ${batch.files.join(", ")}: ${givenUp}`);
        this.#replace(batch, { ...batch, files: [] });
      } else if (file?.error) {
        this.#say(`${name}: ${file.error}`);
        this.#replace(batch, { ...batch, files: files2 });
      } else if (file && isReady(file) && session.timeline && session.isEditable) {
        const song = newSong(freshSongId(session.timeline), file, batch.time);
        this.#replace(batch, { ...batch, files: files2, time: endOf(song) });
        session.change((before) => withSong(before, song));
        view.selectSong(song.id);
      }
    }
  }
  /** Why `batch` is not placed any more; null: it waits on. `isKnown`: the show knows its first file. */
  #whyGivenUp(batch, isKnown) {
    if (this.#editor.session.state?.locked) return "the timeline is on air";
    const isLong = Date.now() - (this.#since.get(batch) ?? 0) > LONGEST_UNKNOWN_MS;
    return !isKnown && isLong ? "the show did not take it" : null;
  }
  #replace(batch, by) {
    this.#since.set(by, Date.now());
    this.#all = this.#all.map((each) => each === batch ? by : each).filter(({ files: files2 }) => files2.length);
  }
};

// src/extensions/timeline/source-tape/source-tape-view.ts
var PIXELS_PER_SECOND = 40;
var SourceTapeView = class {
  #editor;
  #head = html2`<div class="source-tape__head"></div>`;
  #strip = html2`<div class="source-tape__strip"></div>`;
  #range = html2`<div class="source-tape__range" hidden></div>`;
  #marks = { in: mark3("in"), out: mark3("out") };
  #scenes = [];
  #from = new BuiltFrom();
  element = html2`<div class="source-tape" hidden>
    ${this.#head}
    <div class="source-tape__window">${this.#strip}<div class="source-tape__playhead"></div></div>
  </div>`;
  constructor(editor) {
    this.#editor = editor;
  }
  draw() {
    const { view, deck, show: show2 } = this.#editor;
    const { source } = view.now;
    this.element.hidden = !source;
    if (!source) return;
    const { tape } = deck;
    const thumbnails = tape.scenes.map((scene) => sceneById(show2.state, scene)?.thumbnail ?? "");
    if (this.#from.isOutdated(tape.scenes.join(), thumbnails.join(), JSON.stringify(show2.state.show.scenes.map(({ id }) => nameOf(show2.state, id))))) this.#build(tape.scenes, thumbnails);
    const window3 = this.#strip.parentElement;
    const middle = (window3.clientWidth || 1200) / 2;
    this.#strip.style.transform = `translateX(${(middle - source.at * PIXELS_PER_SECOND).toFixed(1)}px)`;
    this.#scenes.forEach((each, k) => each.classList.toggle("source-tape__scene--current", tape.scenes[k] === source.scene));
    this.#showMarks(source.in, source.out);
    const clip = tape.clip(source);
    const preset = source.preset ? ` · preset ${source.preset}` : "";
    const marks = [source.in !== null && `In ${timeText(source.in)}`, source.out !== null && `Out ${timeText(source.out)}`, clip && `${clip.length.toFixed(2)} s`].filter(Boolean).join(" · ");
    this.#head.replaceChildren(html2`<b class="source-tape__title">Source</b>`, html2`<span class="source-tape__name">${nameOf(show2.state, source.scene)}${preset}</span>`, html2`<span class="source-tape__marks">${marks}</span>`);
  }
  #build(scenes, thumbnails) {
    const { show: show2 } = this.#editor;
    this.#scenes.length = 0;
    this.#scenes.push(
      ...scenes.map((scene, k) => {
        const picture2 = thumbnails[k] ? { backgroundImage: `url("${thumbnails[k]}")` } : {};
        return html2`<div class="source-tape__scene" style=${{ left: px(k * SCENE_SECONDS), width: px(SCENE_SECONDS), ...picture2 }}>
          <span class="source-tape__label">${nameOf(show2.state, scene)}</span>
        </div>`;
      })
    );
    const seconds2 = Array.from({ length: scenes.length * SCENE_SECONDS }, (_, k) => html2`<i class=${classes("source-tape__tick", k % SCENE_SECONDS === 0 && "source-tape__tick--scene")} style=${{ left: px(k) }}></i>`);
    this.#strip.replaceChildren(...this.#scenes, ...seconds2, this.#range, this.#marks.in, this.#marks.out);
  }
  #showMarks(from2, to) {
    for (const [which, at] of [["in", from2], ["out", to]]) {
      this.#marks[which].hidden = at === null;
      if (at !== null) this.#marks[which].style.left = px(at);
    }
    this.#range.hidden = from2 === null && to === null;
    const start = from2 ?? to ?? 0;
    this.#range.style.left = px(Math.min(start, to ?? start));
    this.#range.style.width = px(from2 !== null && to !== null ? Math.max(0, to - from2) : 0);
  }
};
function mark3(which) {
  return html2`<i class=${`source-tape__mark source-tape__mark--${which}`} hidden>${which === "in" ? "IN" : "OUT"}</i>`;
}
function px(seconds2) {
  return `${(seconds2 * PIXELS_PER_SECOND).toFixed(1)}px`;
}

// src/extensions/timeline/songs/song-tile.ts
function songTileContent(file) {
  return [html2`<b class="song-tile__name">${fileName(file.file)}</b>`, html2`<span class="song-tile__facts">${facts3(file)}</span>`];
}
function facts3({ error, seconds: seconds2, looking, beat: beat2 }) {
  if (error) return "cannot be read";
  if (seconds2 === null) return "is read…";
  const length = timeText(seconds2).replace(/\..*$/, "");
  if (looking) return `${length} · finding its beat…`;
  return `${length} · ${beat2 ? `${beat2.bpm.toFixed(1)} bpm` : "no clear beat"}`;
}

// src/extensions/timeline/songs/add-song.ts
function addSong({ editor, window: window3, upload: upload2, linked }, { anchor, time, x }) {
  const { session, view, songFiles } = editor;
  const files2 = songFiles.filter(isReady);
  const choose = (file) => {
    window3.closeFlyout();
    if (!session.timeline) return;
    const id = freshSongId(session.timeline);
    session.change((before) => withSong(before, newSong(id, file, time)));
    view.selectSong(id);
  };
  const pick = () => {
    window3.closeFlyout();
    upload2.pick(time);
  };
  const browse = () => {
    window3.closeFlyout();
    linked.open({ anchor, time, x });
  };
  const row6 = (file) => html2`<button class="song-tile" onclick=${() => choose(file)}>${songTileContent(file)}</button>`;
  const another = html2`<button class="song-tile song-tile--another" onclick=${pick}>＋ sound file…</button>`;
  const folders = html2`<button class="song-tile song-tile--another" onclick=${browse}>linked folders…</button>`;
  placeAt(window3.openFlyout(anchor, html2`<div><h4>Song</h4>${another}${folders}${files2.map(row6)}</div>`), x);
}

// src/extensions/timeline/songs/wave.ts
var PER_SECOND = 50;
var BARS_APART = 12;
var BEATS_APART = 10;
var Waves = class {
  #drawn = /* @__PURE__ */ new Map();
  of(wanted) {
    const { id } = wanted.song;
    const last = this.#drawn.get(id);
    if (last && looksSame(last.of, wanted)) return last.element;
    const element = wave(wanted);
    this.#drawn.set(id, { of: wanted, element });
    return element;
  }
  /** Forgets the songs that are not there any more. */
  keepOnly(songs) {
    const ids = new Set(songs.map(({ id }) => id));
    this.#drawn = new Map([...this.#drawn].filter(([id]) => ids.has(id)));
  }
};
function looksSame(a, b) {
  const seen = ({ from: from2, length, grid: grid2 }) => [from2, length, grid2];
  return a.peaks === b.peaks && a.pixelsPerSecond === b.pixelsPerSecond && sameJson(seen(a.song), seen(b.song));
}
function wave({ song, peaks, pixelsPerSecond }) {
  const lines2 = (moments2) => moments2.map((at) => `M${(at * PER_SECOND).toFixed(2)} 0V2`).join("");
  return svg2`<svg class="song__wave" preserveAspectRatio="none" viewBox=${`0 0 ${song.length * PER_SECOND} 2`}>
    ${peaks ? svg2`<path class="song__loudness" d=${outline2(peaks, song, pixelsPerSecond)}></path>` : null}
    <path class="song__beats" d=${lines2(beatsOf2(song, BEATS_APART / pixelsPerSecond))}></path>
    <path class="song__bars" d=${lines2(barsOf(song, BARS_APART / pixelsPerSecond))}></path>
  </svg>`;
}
function outline2(peaks, { from: from2, length }, pixelsPerSecond) {
  const every = Math.max(1, Math.round(PER_SECOND / pixelsPerSecond * 1.5));
  const first = Math.floor(from2 * PER_SECOND / every) * every;
  const count2 = Math.ceil(length * PER_SECOND / every) + 1;
  const points = Array.from({ length: count2 }, (_, k) => {
    const at = first + k * every;
    return { x: at - from2 * PER_SECOND, height: Math.max(0, ...peaks.subarray(at, at + every)) / 255 };
  });
  const above = points.map(({ x, height }) => `${x.toFixed(1)} ${(1 - height).toFixed(3)}`);
  const below = points.reverse().map(({ x, height }) => `${x.toFixed(1)} ${(1 + height).toFixed(3)}`);
  return `M${[...above, ...below].join("L")}Z`;
}

// src/extensions/timeline/model/values/ranges.ts
function rangeOf(param, keyframes) {
  if (isRanged(param)) return { min: param.min, max: param.max, isFixed: true };
  const values = keyframes.map(({ value }) => Number(value));
  const [min, max] = [Math.min(...values), Math.max(...values)];
  const room = (max - min) / 4 || Math.abs(max) / 2 || 1;
  return { min: min - room, max: max + room, isFixed: false };
}

// src/extensions/timeline/value-lanes/value-text.ts
function textOf(param, value) {
  switch (param.kind) {
    case "float":
      return param.name === INTENSITY ? percent(Number(value)) : formatValue(Number(value));
    case "color":
      return toHex(value);
    case "bool":
      return value ? "on" : "off";
    case "choice":
      return param.labels[param.values.indexOf(Number(value))] ?? String(value);
    case "point":
      return value.map(formatValue).join(", ");
    default:
      return String(value).split("/").at(-1);
  }
}

// src/extensions/timeline/value-lanes/value-drawing.ts
var HEIGHT3 = 42;
var EDGE2 = 5;
function heightOf(value, { min, max }) {
  return HEIGHT3 - EDGE2 - (value - min) / (max - min) * (HEIGHT3 - 2 * EDGE2);
}
function curve({ keyframes, length, width, range }) {
  const points = waypoints(keyframes, length).map(({ at, value }) => `${(at / length * width).toFixed(1)},${heightOf(Number(value), range).toFixed(1)}`);
  return svg2`<svg class="value-lane__curve" viewBox=${`0 0 ${width.toFixed(1)} ${HEIGHT3}`} preserveAspectRatio="none"><polyline points=${points.join(" ")} /></svg>`;
}
function bandOf(param, way) {
  if (param.kind === "color") return [html2`<i class="value-lane__band" style=${{ background: gradient(way) }}></i>`];
  const { keyframes, length } = way;
  return keyframes.flatMap((keyframe, k) => {
    const from2 = k === 0 ? 0 : Math.max(0, keyframe.at);
    const to = Math.min(length, keyframes[k + 1]?.at ?? length);
    if (to <= from2) return [];
    const look2 = classes("value-lane__piece", param.kind === "bool" && keyframe.value === true && "value-lane__piece--on", jumps(param) && "value-lane__piece--jumps");
    const place4 = { left: `${from2 / length * 100}%`, width: `${(to - from2) / length * 100}%`, paddingLeft: k === 0 && keyframe.at > 0 ? `calc(${(keyframe.at / length * way.width).toFixed(1)}px + 12px)` : "12px" };
    return [html2`<span class=${look2} style=${place4}>${textOf(param, keyframe.value)}</span>`];
  });
}
function gradient({ keyframes, length }) {
  const stops = waypoints(keyframes, length).map(({ at, value }) => `${toHex(value)} ${(at / length * 100).toFixed(2)}%`);
  return `linear-gradient(to right, ${stops.join(", ")})`;
}

// src/extensions/timeline/value-lanes/value-lanes.ts
var ValueLanes = class {
  #editor;
  #pane;
  /** The ranges of the numbers drawn (they stay while a point is dragged: it is where the pointer is). */
  #ranges = /* @__PURE__ */ new Map();
  #shown = [];
  constructor(editor, pane) {
    this.#editor = editor;
    this.#pane = pane;
  }
  build() {
    const clip = this.#editor.selected?.clip;
    if (!clip) return { heads: [], lanes: [] };
    const params = (sceneById(this.#editor.show.state, clip.scene)?.params ?? []).filter(({ name }) => keyframesOf(clip, name).length);
    this.#follow(clip, params);
    this.#shown = params.map((param) => ({ param, text: html2`<span class="value-lane__value"></span>` }));
    if (!params.length) return { heads: [html2`<div class="value-lane value-lane--empty"></div>`], lanes: [emptyLane()] };
    const heads = this.#shown.map(({ param, text }) => html2`<div class="value-lane value-lane--head"><span class="value-lane__name" title=${param.label}>${param.label}</span>${text}</div>`);
    return { heads, lanes: params.map((param) => html2`<div class="value-lane">${this.#box(clip, param)}</div>`) };
  }
  /** The values at the playhead. */
  sync() {
    const { selected, session, playhead } = this.#editor;
    if (!selected || !session.timeline) return;
    const at = Math.min(selected.clip.length, Math.max(0, playhead - selected.clip.start));
    for (const { param, text } of this.#shown) text.textContent = textOf(param, valueOf2(session.timeline, selected.clip, param, at));
  }
  /** What the value of `keyframe`, pressed at `fromY`, is with the pointer at `y`; undefined: it is no number, and stays. */
  valueDrag(name, keyframe, fromY) {
    const range = this.#ranges.get(name);
    const from2 = keyframe?.value;
    if (!range || typeof from2 !== "number") return () => void 0;
    const perPixel = (range.max - range.min) / (HEIGHT3 - 2 * EDGE2);
    return (y) => {
      const value = from2 + (fromY - y) * perPixel;
      return range.isFixed ? Math.min(range.max, Math.max(range.min, value)) : value;
    };
  }
  #follow(clip, params) {
    if (this.#pane.isDragging) return;
    this.#ranges = new Map(params.flatMap((param) => param.kind === "float" ? [[param.name, rangeOf(param, keyframesOf(clip, param.name))]] : []));
  }
  #box(clip, param) {
    const keyframes = keyframesOf(clip, param.name);
    const range = this.#ranges.get(param.name);
    const width = clip.length * this.#pane.pixelsPerSecond;
    const drawing = range ? curve({ keyframes, length: clip.length, range, width }) : bandOf(param, { keyframes, length: clip.length, width });
    const points = keyframes.filter(({ at }) => isInside(clip, at)).map((keyframe) => this.#point(param, keyframe, range));
    return html2`<div class="value-lane__box" data-value=${param.name} title="double click: a keyframe" style=${{ left: this.#pane.px(clip.start), width: `${width.toFixed(1)}px` }}>${drawing}${points}</div>`;
  }
  #point(param, { at, value }, range) {
    const { keyframe: selected } = this.#editor.view.now;
    const isSelected = selected?.name === param.name && Math.abs(selected.at - at) < 1e-3;
    const top = range ? heightOf(Number(value), range) : HEIGHT3 / 2;
    return html2`<i class=${classes("value-lane__point", isSelected && "value-lane__point--selected")} data-point=${at} title=${textOf(param, value)} style=${{ left: this.#pane.px(at), top: `${top.toFixed(1)}px` }}></i>`;
  }
};
function emptyLane() {
  return html2`<div class="value-lane value-lane--empty"><span class="value-lane__note">No keyframes yet: set one with ◆ under a value.</span></div>`;
}

// src/extensions/timeline/tracks/clip-box.ts
function clipBox(state, clip, { isSelected, isLocked, px: px2 }) {
  const scene = sceneById(state, clip.scene);
  const label3 = labelOf2(state, clip);
  const look2 = classes("clip", isSelected && "clip--selected", !scene && "clip--missing", isLocked && "clip--locked");
  const picture2 = scene?.thumbnail ? { backgroundImage: `url("${scene.thumbnail}")` } : {};
  return html2`<div class=${look2} data-clip=${clip.id} title=${scene ? label3 : `${clip.scene}: not in the show`} style=${{ left: px2(clip.start), width: px2(clip.length), ...picture2 }}>
    ${clip.fade > 0 ? html2`<i class="clip__fade" style=${{ width: px2(clip.fade) }}></i>` : null}
    ${clip.fadeOut > 0 ? html2`<i class="clip__fade clip__fade--out" style=${{ width: px2(clip.fadeOut) }}></i>` : null}
    <b class="clip__name">${label3}</b>
    ${keyframeMoments(clip).map((at) => html2`<i class="clip__keyframe" style=${{ left: px2(at) }}></i>`)}
    <i class="clip__edge clip__edge--start" data-part="start"></i><i class="clip__edge clip__edge--end" data-part="end"></i>
    ${clip.dissolve ? null : html2`<i class="clip__fade-handle" data-part="fade" style=${{ left: px2(clip.fade) }}></i>`}
    <i class="clip__fade-handle clip__fade-handle--out" data-part="fadeOut" style=${{ right: px2(clip.fadeOut) }}></i>
  </div>`;
}
function labelOf2(state, clip) {
  const isOwn = Object.keys(clip.values ?? {}).length > 0;
  return `${nameOf(state, clip.scene)}${clip.preset ? ` ${clip.preset}` : ""}${isOwn ? " *" : ""}`;
}
function keyframeMoments(clip) {
  const moments2 = Object.values(clip.keyframes ?? {}).flatMap((keyframes) => keyframes.map(({ at }) => at.toFixed(2)));
  return [...new Set(moments2)].map(Number).filter((at) => isInside(clip, at));
}

// src/extensions/timeline/tracks/dissolve-box.ts
function dissolveBox(clip, { isSelected, isLocked, px: px2 }) {
  const look2 = classes("dissolve", isSelected && "dissolve--selected", isLocked && "dissolve--locked");
  return html2`<div class=${look2} data-dissolve=${clip.id} title="Dissolve" style=${{ left: px2(seenFrom(clip)), width: px2(dissolveOf(clip)) }}>
    ${svg2`<svg class="dissolve__bow" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true"><path d="M0 0L100 100M0 100L100 0" vector-effect="non-scaling-stroke"></path></svg>`}
    <i class="dissolve__edge dissolve__edge--start" data-part="start"></i><i class="dissolve__edge dissolve__edge--end" data-part="end"></i>
  </div>`;
}

// src/extensions/timeline/tracks/kept-rows.ts
function showRows(content, rows) {
  const known = /* @__PURE__ */ new Map();
  for (const element of content.querySelectorAll("[data-clip], [data-song], [data-lane], [data-songs], .tracks__ruler")) known.set(keyOf(element), element);
  place3(content, rows.map((row6) => kept2(known, row6)));
}
function keyOf({ dataset, classList }) {
  if (dataset.clip !== void 0) return `clip ${dataset.clip}`;
  if (dataset.song !== void 0) return `song ${dataset.song}`;
  if (dataset.lane !== void 0) return `lane ${dataset.lane}`;
  if (dataset.songs !== void 0) return "songs";
  return classList.contains("tracks__ruler") ? "ruler" : null;
}
function kept2(known, next) {
  const old = known.get(keyOf(next) ?? "");
  const element = old ?? next;
  if (old && old !== next) {
    for (const { name, value } of next.attributes) if (old.getAttribute(name) !== value) old.setAttribute(name, value);
  }
  const isTrack = next.dataset.lane !== void 0 || next.dataset.songs !== void 0;
  if (isTrack) place3(element, [...next.children].map((child) => kept2(known, child)));
  else if (element.innerHTML !== next.innerHTML) element.replaceChildren(...next.childNodes);
  return element;
}
function place3(parent, children) {
  const wanted = new Set(children);
  for (const child of [...parent.childNodes]) if (!wanted.has(child)) child.remove();
  children.forEach((child, k) => {
    if (parent.childNodes[k] !== child) parent.insertBefore(child, parent.childNodes[k] ?? null);
  });
}

// src/extensions/timeline/tracks/smart-edit-marker.ts
var MOVES_CLIP = ["slipSource", "slipDestination", "slide", "move"];
function isTrimming(edit) {
  return !!edit && !MOVES_CLIP.includes(edit);
}
var SmartEditMarker = class {
  #editor;
  #arrow = html2`<div class="smart-edit smart-edit--arrow" title="Edit" hidden></div>`;
  #handle = html2`<div class="smart-edit smart-edit--handle" hidden></div>`;
  constructor(editor) {
    this.#editor = editor;
  }
  /** What lies over the rows. */
  get elements() {
    return [this.#arrow, this.#handle];
  }
  /** Where the indicator is now, over the lanes in `content` (`data-lane` k: the k-th of the editor's targets). */
  place(content, px2) {
    const editor = this.#editor;
    const smart = editor.smartEdit;
    const editing = editor.wheel.now;
    this.#outline(content, editing && !isTrimming(editing.edit) ? editing.clip : null);
    const lane = smart && this.#laneOf(content, smart.target);
    for (const part of this.elements) part.hidden = !lane;
    if (!smart || !lane) return;
    this.#look(px2(smart.at), editor.view.now.marks.in !== null, isTrimming(editing?.edit));
    this.#handle.style.top = `${lane.offsetTop}px`;
    this.#handle.style.height = `${lane.offsetHeight}px`;
  }
  #look(x, isMarked, isTrimmed) {
    const look2 = classes("smart-edit", isMarked && "smart-edit--marked", isTrimmed && "smart-edit--trimming");
    for (const part of this.elements) {
      part.className = `${look2} ${part === this.#arrow ? "smart-edit--arrow" : "smart-edit--handle"}`;
      part.style.transform = `translateX(${x})`;
    }
  }
  #laneOf(content, target) {
    const k = this.#editor.targets.findIndex((each) => sameTarget(each, target));
    return content.querySelector(`[data-lane="${k}"]`);
  }
  #outline(content, clip) {
    for (const each of content.querySelectorAll(".clip--moving")) if (Number(each.dataset.clip) !== clip) each.classList.remove("clip--moving");
    if (clip !== null) content.querySelector(`[data-clip="${clip}"]`)?.classList.add("clip--moving");
  }
};

// src/extensions/timeline/tracks/ruler.ts
var APART = 56;
var STEPS = [1, 2, 5, 10, 20, 30, 60];
function ruler(seconds2, pixelsPerSecond) {
  const every = STEPS.find((step) => step * pixelsPerSecond >= APART) ?? 120;
  const marks = Array.from({ length: Math.ceil(seconds2 / every) }, (_, k) => k * every);
  return html2`<div class="tracks__ruler">
    ${marks.map((time) => html2`<span class="tracks__time" style=${{ left: `${(time * pixelsPerSecond).toFixed(1)}px` }}>${timeText(time).replace(/\.0$/, "")}</span>`)}
  </div>`;
}

// src/extensions/timeline/model/songs/song-drag.ts
var SHORTEST4 = 0.2;
function songGrip(song, part, time, fileSeconds) {
  return { song: song.id, part, offset: time - (part === "end" ? endOf(song) : song.start), fileSeconds };
}
function draggedSong(before, grip, time, magnet) {
  const song = findSong(before, grip.song);
  if (!song) return { timeline: before, line: null };
  const own = { ...magnet, beat: void 0 };
  const { song: moved4, line } = dragged2(song, grip, { time: time - grip.offset, edges: edgesBesides(before, { song: song.id }), magnet: own });
  return { timeline: withSong(before, moved4), line };
}
function dragged2(song, { part, fileSeconds }, { time, edges, magnet }) {
  if (part === "body") {
    const to2 = placed2(magnet, edges, time, song.length);
    return { song: { ...song, start: to2.time }, line: to2.line };
  }
  const to = snapped(magnet, edges, time);
  const [earliest, latest] = part === "end" ? [song.start + SHORTEST4, song.start + (fileSeconds ?? Infinity) - song.from] : [Math.max(0, song.start - song.from), endOf(song) - SHORTEST4];
  const at = Math.max(earliest, Math.min(latest, to.time));
  return { song: part === "end" ? songEndingAt(song, at) : songStartingAt(song, at), line: at === to.time ? to.line : null };
}

// src/extensions/timeline/tracks/track-gestures.ts
var TrackGestures = class {
  #editor;
  #window;
  #adding;
  #pane;
  #lanes;
  constructor({ adding, pane, lanes }) {
    this.#adding = adding;
    this.#editor = adding.editor;
    this.#window = adding.window;
    this.#pane = pane;
    this.#lanes = lanes;
    pane.content.addEventListener("pointerdown", (event) => event.button === 0 && event.isPrimary && this.#press(event, event.target));
    pane.content.addEventListener("click", (event) => this.#click(event.target));
    pane.content.addEventListener("dblclick", (event) => this.#doubleClick(event, event.target));
  }
  #press(event, pressed) {
    if (pressed.closest(".tracks__ruler")) return this.#seek(event);
    const { point } = pressed.dataset;
    if (point !== void 0) return this.#dragKeyframe(event, pressed.closest("[data-value]").dataset.value, Number(point));
    const song = pressed.closest("[data-song]");
    if (song) return this.#dragSong(event, Number(song.dataset.song), pressed.dataset.part ?? "body");
    const dissolve = pressed.closest("[data-dissolve]");
    if (dissolve) return pressed.dataset.part ? this.#dragDissolve(event, Number(dissolve.dataset.dissolve)) : void 0;
    const clip = pressed.closest("[data-clip]");
    if (clip) this.#dragClip(event, Number(clip.dataset.clip), pressed.dataset.part ?? "body");
  }
  #click(pressed) {
    if (pressed.closest(".tracks__ruler, .value-lane")) return;
    const song = pressed.closest("[data-song]");
    if (song) return this.#editor.view.selectSong(Number(song.dataset.song));
    const dissolve = pressed.closest("[data-dissolve]");
    if (dissolve) return this.#editor.view.selectDissolve(Number(dissolve.dataset.dissolve));
    const clip = pressed.closest("[data-clip]");
    this.#editor.view.select(clip ? Number(clip.dataset.clip) : null);
  }
  #doubleClick(event, pressed) {
    const value = pressed.closest("[data-value]")?.dataset.value;
    if (value !== void 0) {
      if (pressed.dataset.point === void 0) this.#addKeyframe(value, this.#pane.timeAt(event));
      return;
    }
    if (this.#editor.session.isEditable && !pressed.closest("[data-clip], [data-song]")) this.#addAt(event, pressed);
  }
  /** The list of what can be added opens where a track is empty. */
  #addAt(event, pressed) {
    const lane = pressed.closest("[data-songs], [data-lane]");
    if (!lane) return;
    const { time, target } = this.#pane.pointAt(event);
    if (lane.dataset.songs !== void 0) {
      if (this.#editor.canEditSongs) addSong(this.#adding, { anchor: lane, time, x: event.clientX });
    } else if (target) addScene(this.#editor, this.#window, { anchor: lane, target, time, x: event.clientX });
  }
  /** The playhead goes where the pointer is, and along with it. */
  #seek(down) {
    const seek = (event) => this.#editor.seek(this.#pane.timeAt(event));
    seek(down);
    followPointer(down, this.#pane.element, { move: seek, done: () => {
    } });
  }
  #dragClip(down, id, part) {
    const { session, view } = this.#editor;
    if (down.pointerType === "touch" && view.now.clip !== id) return;
    const clip = session.timeline && findClip(session.timeline, id)?.clip;
    if (!clip) return;
    const grip = gripOf(clip, part, this.#pane.timeAt(down));
    view.select(id);
    this.#follow(down, {
      move: (event, gesture) => {
        const to = this.#pane.pointAt(event);
        const { magnet } = this.#editor;
        return this.#drag(gesture, (before) => draggedClip(before, grip, to, magnet));
      }
    });
  }
  /** An end of the dissolve into the clip `id`: both ends move, the edit stays in its middle. */
  #dragDissolve(down, id) {
    const { session, view, transitions } = this.#editor;
    if (down.pointerType === "touch" && view.now.dissolve !== id) return;
    const edit = session.timeline && editOf2(session.timeline, id);
    if (!edit) return;
    view.selectDissolve(id);
    this.#follow(down, {
      move: (event, gesture) => {
        const length = 2 * Math.abs(this.#pane.timeAt(event) - edit.clip.start);
        return this.#drag(gesture, (before) => ({ timeline: transitions.dragged(before, edit, length), line: null }));
      }
    });
  }
  #dragSong(down, id, part) {
    const { session, view, songFiles } = this.#editor;
    if (down.pointerType === "touch" && view.now.song !== id) return;
    const song = session.timeline && findSong(session.timeline, id);
    if (!song) return;
    if (!this.#editor.canEditSongs) return view.selectSong(id);
    const file = songFiles.find((each) => each.file === song.file);
    const grip = songGrip(song, part, this.#pane.timeAt(down), file?.seconds ?? null);
    view.selectSong(id);
    this.#follow(down, {
      move: (event, gesture) => this.#drag(gesture, (before) => draggedSong(before, grip, this.#pane.timeAt(event), this.#editor.magnet))
    });
  }
  #dragKeyframe(down, name, from2) {
    const { view, selected } = this.#editor;
    if (!selected) return;
    const { clip } = selected;
    view.change({ keyframe: { name, at: from2 } });
    const offset = this.#pane.timeAt(down) - clip.start - from2;
    const valueAt = this.#lanes.valueDrag(name, keyframeAt(clip, name, from2), down.clientY);
    this.#follow(down, {
      move: (event, gesture) => {
        const to = { time: this.#pane.timeAt(event) - offset, value: valueAt(event.clientY) };
        const { magnet } = this.#editor;
        let at = from2;
        const line = this.#drag(gesture, (before) => {
          const dragged3 = draggedKeyframe(before, { clip: clip.id, name, from: from2 }, to, magnet);
          at = dragged3.at;
          return dragged3;
        });
        view.change({ keyframe: { name, at } });
        return line;
      },
      done: (isKept) => {
        if (!isKept) view.change({ keyframe: { name, at: from2 } });
        return isKept;
      }
    });
  }
  /** A keyframe on the way of the value, where the lane was double clicked. */
  #addKeyframe(name, time) {
    const { session, selected, show: show2, view } = this.#editor;
    const param = selected && sceneById(show2.state, selected.clip.scene)?.params.find((each) => each.name === name);
    if (!selected || !param || !session.timeline || !session.isEditable) return;
    const { clip } = selected;
    const at = Math.min(clip.length, Math.max(0, time - clip.start));
    const value = valueOf2(session.timeline, clip, param, at);
    session.change((before) => withChangedClip(before, clip.id, (now) => withKeyframe(now, name, at, value)));
    view.change({ keyframe: { name, at } });
  }
  /** The timeline is what `how` makes of it; the edge that attracts what is dragged. */
  #drag(gesture, how) {
    let line = null;
    gesture.update((before) => {
      const dragged3 = how(before);
      line = dragged3.line;
      return dragged3.timeline;
    });
    return line;
  }
  /** Follows the pointer; the gesture begins once it is a drag, and is one step to undo. */
  #follow(down, drag) {
    let gesture = null;
    let isRefused = false;
    const move2 = (event) => {
      if (isRefused) return;
      if (!gesture) {
        gesture = this.#editor.session.begin();
        if (!gesture) return void (isRefused = true);
        this.#pane.isDragging = true;
        drag.begin?.();
      }
      this.#pane.scrollAtEdge(event);
      this.#pane.showLine(drag.move(event, gesture));
    };
    const done = ({ isDrag, isKept }) => {
      this.#pane.isDragging = false;
      this.#pane.showLine(null);
      if (!isDrag) return drag.click?.();
      gesture?.end(drag.done?.(isKept) ?? isKept);
    };
    followPointer(down, this.#pane.element, { move: move2, done });
  }
};

// src/extensions/timeline/tracks/track-pane.ts
var EDGE3 = 28;
var EDGE_STEP = 14;
var TrackPane = class {
  heads = html2`<div class="tracks__heads"></div>`;
  content = html2`<div class="tracks__content"></div>`;
  scroller = html2`<div class="tracks__scroller">${this.content}</div>`;
  element = html2`<div class="tracks">${this.heads}${this.scroller}</div>`;
  playhead = html2`<div class="tracks__playhead"></div>`;
  #line = html2`<div class="tracks__snap" hidden></div>`;
  #editor;
  /** Something is dragged: the rows stay where they are, and the tracks do not follow the playhead. */
  isDragging = false;
  constructor(editor) {
    this.#editor = editor;
  }
  get pixelsPerSecond() {
    return this.#editor.view.now.pixelsPerSecond;
  }
  /** What lies over the rows. */
  get overlays() {
    return [this.#line, this.playhead];
  }
  px(seconds2) {
    return `${(seconds2 * this.pixelsPerSecond).toFixed(1)}px`;
  }
  timeAt(event) {
    return (event.clientX - this.content.getBoundingClientRect().left) / this.pixelsPerSecond;
  }
  /** The moment and the track under the pointer (beside the tracks: none). */
  pointAt(event) {
    return { time: this.timeAt(event), target: this.isOver(event) ? this.#targetAt(event.clientY) : void 0 };
  }
  /** Whether the pointer is between the left and the right edge of what is seen. */
  isOver({ clientX }) {
    const { left, right } = this.scroller.getBoundingClientRect();
    return clientX >= left && clientX <= right;
  }
  /** The edge at `time` that attracts what is dragged (null: none). */
  showLine(time) {
    this.#line.hidden = time === null;
    if (time !== null) this.#line.style.transform = `translateX(${this.px(time)})`;
  }
  /** With the pointer at an edge the tracks scroll along. */
  scrollAtEdge({ clientX }) {
    const { left, right } = this.scroller.getBoundingClientRect();
    if (clientX > right - EDGE3) this.scroller.scrollLeft += EDGE_STEP;
    else if (clientX > left && clientX < left + EDGE3) this.scroller.scrollLeft -= EDGE_STEP;
  }
  #targetAt(y) {
    const lanes = [...this.content.querySelectorAll("[data-lane]")];
    const lane = lanes.find((each) => {
      const { top, bottom } = each.getBoundingClientRect();
      return y >= top && y < bottom;
    });
    return lane && this.#editor.targets[Number(lane.dataset.lane)];
  }
};

// src/extensions/timeline/tracks/zoom-gestures.ts
function followZoomGestures(box, ruler2, zoomed) {
  followWheel(box, ruler2, zoomed);
  followTouches(box, zoomed);
  followTrackpad(box, zoomed);
}
var inBox = (box, clientX) => clientX - box.getBoundingClientRect().left;
function followWheel(box, ruler2, { scale: scale2, zoomTo }) {
  const onWheel = (event) => {
    const isUpOrDown = Math.abs(event.deltaY) > Math.abs(event.deltaX);
    const isOnRuler = isUpOrDown && !!event.target.closest(ruler2);
    if (!event.ctrlKey && !event.metaKey && !isOnRuler) return;
    event.preventDefault();
    zoomTo(scale2() * Math.exp(-event.deltaY * 0.01), inBox(box, event.clientX));
  };
  box.addEventListener("wheel", onWheel, { passive: false });
}
function followTouches(box, { scale: scale2, zoomTo }) {
  let pinching = null;
  const end = () => {
    pinching?.abort();
    pinching = null;
    box.style.overflowX = "";
  };
  const onStart = ({ touches }) => {
    end();
    if (touches.length !== 2) return;
    pinching = new AbortController();
    const { signal } = pinching;
    const from2 = { apart: Math.max(1, apart(touches)), scale: scale2() };
    const onMove = (event) => {
      if (event.touches.length !== 2) return;
      if (event.cancelable) event.preventDefault();
      const [a, b] = event.touches;
      zoomTo(from2.scale * apart(event.touches) / from2.apart, inBox(box, (a.clientX + b.clientX) / 2));
    };
    box.style.overflowX = "hidden";
    for (const { target } of touches) {
      target.addEventListener("touchmove", onMove, { passive: false, signal });
      target.addEventListener("touchend", end, { signal });
      target.addEventListener("touchcancel", end, { signal });
    }
  };
  box.addEventListener("touchstart", onStart, { passive: true });
}
function followTrackpad(box, { scale: scale2, zoomTo }) {
  let from2 = 1;
  const hasTouches = "ontouchstart" in window;
  const onGesture = (event) => {
    event.preventDefault();
    if (hasTouches) return;
    const { type, scale: factor, clientX } = event;
    if (type === "gesturestart") from2 = scale2();
    else zoomTo(from2 * factor, inBox(box, clientX));
  };
  box.addEventListener("gesturestart", onGesture);
  box.addEventListener("gesturechange", onGesture);
}
function apart([a, b]) {
  return Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY);
}

// src/extensions/timeline/tracks/tracks-view.ts
var LARGEST_SCALE = 400;
var TracksView = class {
  #editor;
  #window;
  #adding;
  #pane;
  #lanes;
  #waves = new Waves();
  #from = new BuiltFrom();
  #smart;
  /** The track with the lanes under it (it stays while a clip is dragged to another one). */
  #laneTarget = null;
  constructor(adding) {
    const { editor, window: window3 } = adding;
    this.#adding = adding;
    this.#editor = editor;
    this.#window = window3;
    this.#pane = new TrackPane(editor);
    this.#smart = new SmartEditMarker(editor);
    this.#lanes = new ValueLanes(editor, this.#pane);
    new TrackGestures({ adding, pane: this.#pane, lanes: this.#lanes });
    followZoomGestures(this.#pane.scroller, ".tracks__ruler", {
      scale: () => this.#pane.pixelsPerSecond,
      zoomTo: (scale2, x) => this.#zoomTo(scale2, x)
    });
  }
  get element() {
    return this.#pane.element;
  }
  /** The second under the pointer, if it is on the songs' track. */
  songTimeAt(event) {
    const isOnSongs = !!event.target.closest("[data-songs]");
    return isOnSongs && this.#editor.canEditSongs ? this.#pane.pointAt(event).time : null;
  }
  draw() {
    const { show: show2, session, view, targets, selected, songFiles } = this.#editor;
    if (!this.#pane.isDragging) this.#laneTarget = view.now.showsLanes && selected ? selected.target : null;
    const seconds2 = this.#seconds();
    const scenes = JSON.stringify(show2.state.show.scenes.map(({ id, thumbnail: thumbnail2, params }) => [id, thumbnail2, nameOf(show2.state, id), params.length]));
    if (this.#from.isOutdated(session.timeline, view.now, this.#laneTarget, JSON.stringify(targets), session.isEditable, scenes, JSON.stringify(songFiles), JSON.stringify(this.#adding.waiting.here), this.#adding.upload.isRunning, this.#peaks().join(), seconds2)) this.#build(targets, seconds2);
    this.movePlayhead();
  }
  /** The playhead where the timeline is, and the Smart Indicator; while it plays the tracks scroll along. */
  movePlayhead() {
    const { playhead, session } = this.#editor;
    const x = playhead * this.#pane.pixelsPerSecond;
    this.#pane.playhead.style.transform = `translateX(${x.toFixed(1)}px)`;
    this.#smart.place(this.#pane.content, (seconds2) => this.#pane.px(seconds2));
    this.#lanes.sync();
    if (!session.state?.playing || this.#pane.isDragging) return;
    const { scrollLeft, clientWidth } = this.#pane.scroller;
    if (x < scrollLeft || x > scrollLeft + clientWidth * 0.85) this.#pane.scroller.scrollLeft = x - clientWidth * 0.15;
  }
  /** The selected clip or song fills the view (a little room on both sides): for its keyframes. */
  fitSelected() {
    const { selected, selectedSong } = this.#editor;
    const range = selected ? { start: selected.clip.start, length: selected.clip.length } : selectedSong ? { start: selectedSong.start, length: selectedSong.length } : null;
    if (!range || range.length <= 0) return;
    const { scroller } = this.#pane;
    const room = range.length * 0.08;
    const smallest = (scroller.clientWidth || 900) / this.#lengthOfAll();
    const scale2 = (scroller.clientWidth || 900) / (range.length + 2 * room);
    this.#editor.view.change({ pixelsPerSecond: Math.min(LARGEST_SCALE, Math.max(smallest, scale2)) });
    scroller.scrollLeft = (range.start - room) * this.#pane.pixelsPerSecond;
  }
  /** The scale times `factor` (0: all of it in view); the middle stays. */
  zoom(factor) {
    this.#zoomTo(this.#pane.pixelsPerSecond * factor, this.#pane.scroller.clientWidth / 2);
  }
  /** The moment at `x` (px in the window of the tracks) stays there. */
  #zoomTo(scale2, x) {
    const { scroller, pixelsPerSecond } = this.#pane;
    const at = (scroller.scrollLeft + x) / pixelsPerSecond;
    const smallest = (scroller.clientWidth || 900) / this.#lengthOfAll();
    this.#editor.view.change({ pixelsPerSecond: Math.min(LARGEST_SCALE, Math.max(smallest, scale2)) });
    scroller.scrollLeft = at * this.#pane.pixelsPerSecond - x;
  }
  #build(targets, seconds2) {
    const { heads, content } = this.#pane;
    const lanesAt = this.#laneTarget ? targets.findIndex((target) => sameTarget(target, this.#laneTarget)) : -1;
    const lanes = lanesAt < 0 ? { heads: [], lanes: [] } : this.#lanes.build();
    heads.replaceChildren(this.#corner(), this.#songsHead(), ...targets.flatMap((target, k) => [this.#head(target), ...k === lanesAt ? lanes.heads : []]));
    content.style.width = this.#pane.px(seconds2);
    const rows = targets.flatMap((target, k) => [this.#lane(target, k), ...k === lanesAt ? lanes.lanes : []]);
    showRows(content, [ruler(seconds2, this.#pane.pixelsPerSecond), this.#songsLane(), ...rows, ...this.#pane.overlays, ...this.#smart.elements]);
  }
  /** Over the tracks' names: what is added, at the playhead (a scene on the selected clip's track, else the first). */
  #corner() {
    const { session, selected, targets, playhead, canEditSongs } = this.#editor;
    const { isRunning: isRunning3 } = this.#adding.upload;
    const target = selected?.target ?? targets[0];
    const scene = html2`<button class="tracks__add" title="Scene at playhead" disabled=${!session.isEditable || !target}
      onclick=${() => target && addScene(this.#editor, this.#window, { anchor: scene, target, time: playhead })}>+ Scene</button>`;
    const song = html2`<button class="tracks__add" title="Song at playhead" disabled=${!canEditSongs || isRunning3}
      onclick=${() => addSong(this.#adding, { anchor: song, time: playhead })}>${isRunning3 ? "…" : "+ Song"}</button>`;
    return html2`<div class="tracks__ruler tracks__corner">${scene}${song}</div>`;
  }
  #songsHead() {
    const { view } = this.#editor;
    const { locksSongs } = view.now;
    const label3 = locksSongs ? "Unlock songs" : "Lock songs";
    const lock = html2`<button class=${classes("tracks__lock", locksSongs && "tracks__lock--on")} title=${label3} aria-label=${label3} onclick=${() => view.lockSongs(!locksSongs)}>${padlock(locksSongs)}</button>`;
    return html2`<div class="tracks__head tracks__head--songs"><span class="tracks__name">Songs</span>${lock}</div>`;
  }
  #songsLane() {
    const { session, view, songFiles, peaks } = this.#editor;
    const { pixelsPerSecond } = this.#pane;
    const songs = session.timeline?.songs ?? [];
    this.#waves.keepOnly(songs);
    const boxes = songs.map((song) => {
      const file = songFiles.find((each) => each.file === song.file);
      const wave2 = this.#waves.of({ song, peaks: file ? peaks.of(view.now.scene, file) : null, pixelsPerSecond });
      return songBox(song, { isLocked: !this.#editor.canEditSongs, isSelected: song.id === view.now.song, file, wave: wave2, pixelsPerSecond, px: (seconds2) => this.#pane.px(seconds2) });
    });
    const waiting = this.#adding.waiting.here.map(({ files: files2, time }) => html2`<div class="song-waiting" style=${`left: ${this.#pane.px(time)}`}>${fileName(files2[0])} is read…</div>`);
    return html2`<div class="tracks__lane tracks__lane--songs" data-songs>${boxes}${waiting}</div>`;
  }
  /** Of which sound files the waveforms are here. */
  #peaks() {
    const { view, songFiles, peaks } = this.#editor;
    return songFiles.filter((file) => peaks.of(view.now.scene ?? "", file)).map(({ file }) => file);
  }
  #head(target) {
    return html2`<div class=${classes("tracks__head", target.dsk !== void 0 && "tracks__head--key")}><span class="tracks__name" title=${targetName(target)}>${targetName(target)}</span></div>`;
  }
  #lane(target, k) {
    const { show: show2, session, view } = this.#editor;
    const look2 = { isLocked: !session.isEditable, px: (seconds2) => this.#pane.px(seconds2) };
    const clips = session.timeline ? clipsOn(session.timeline, target) : [];
    return html2`<div class=${classes("tracks__lane", target.dsk !== void 0 && "tracks__lane--key")} data-lane=${k}>
      ${clips.map((clip) => clipBox(show2.state, clip, { ...look2, isSelected: clip.id === view.now.clip }))}
      ${clips.filter((clip) => clip.dissolve).map((clip) => dissolveBox(clip, { ...look2, isSelected: clip.id === view.now.dissolve }))}
    </div>`;
  }
  /** How long the tracks are drawn: there is always room after the last clip, after the playhead, and to the edge of the window. */
  #seconds() {
    const seen = this.#pane.scroller.clientWidth / this.#pane.pixelsPerSecond;
    const played = Math.ceil((this.#editor.playhead + 20) / 60) * 60;
    return Math.max(this.#lengthOfAll(), played, seen);
  }
  #lengthOfAll() {
    const { timeline: timeline2 } = this.#editor.session;
    return Math.max(60, timeline2 ? endOfAll(timeline2) + 30 : 0);
  }
};
function padlock(isClosed) {
  const bow = isClosed ? "M5 7V5a3 3 0 0 1 6 0v2" : "M5 7V4a3 3 0 0 1 5.8-1";
  return svg2`<svg class="tracks__padlock" viewBox="0 0 16 16" aria-hidden="true"><path d=${bow} fill="none" stroke="currentColor" stroke-width="1.6"></path><rect x="3" y="7" width="10" height="7" fill="currentColor"></rect></svg>`;
}

// src/extensions/timeline/screen/timeline-list.ts
var MADE_WITHIN_MS = 3e3;
var TimelineList = class {
  element = html2`<div class="timeline-list"></div>`;
  #editor;
  #window;
  #from = new BuiltFrom();
  /** Just made here: opened once the show has it. */
  #awaited = null;
  constructor(editor, window3) {
    this.#editor = editor;
    this.#window = window3;
  }
  /** Opens the one that was open last on this device, else the first there is; one just made here at once. */
  choose() {
    const { show: show2, view } = this.#editor;
    const { timelines } = show2.state;
    const made = this.#madeScene();
    if (made) {
      this.#awaited = null;
      view.open(made, true);
    } else if (!timelines.some(({ scene }) => scene === view.now.scene)) view.open(timelines[0]?.scene ?? null, false);
  }
  draw() {
    const { show: show2, view } = this.#editor;
    const { timelines } = show2.state;
    if (!this.#from.isOutdated(view.now.scene, JSON.stringify(timelines.map(({ scene, onAir }) => [scene, onAir, nameOf(show2.state, scene)])))) return;
    const tabs = timelines.map(({ scene, onAir }) => {
      const look2 = classes("timeline-list__tab", scene === view.now.scene && "timeline-list__tab--open", onAir && "timeline-list__tab--live");
      return html2`<button class=${look2} onclick=${() => view.open(scene, true)}>${nameOf(show2.state, scene)}</button>`;
    });
    const create = html2`<button class="timeline-list__new opens" onclick=${(event) => this.#openPanel(event.currentTarget)}>New timeline</button>`;
    const explanation = html2`<p class="timeline-list__explanation">A timeline plays scenes at set times, on one ME or on several together. It is a scene itself: cue and take it like any other.</p>`;
    morphChildren(this.element, [...tabs, create, ...tabs.length ? [] : [explanation]]);
  }
  /** The scene of the timeline just made, once the show has it. */
  #madeScene() {
    const awaited = this.#awaited;
    if (!awaited) return void 0;
    const { show: show2, timelines } = this.#editor.show.state;
    const made = show2.scenes.find(({ kind, name, group }) => kind === "timeline" && name === awaited.name && show2.groups[group]?.name === awaited.group);
    return timelines.find(({ scene }) => scene === made?.id)?.scene;
  }
  /** The panel for a new one: its name, and its group (first the one of the timeline that is open). */
  #openPanel(anchor) {
    const { groups, scenes } = this.#editor.show.state.show;
    const usual = scenes.find(({ id }) => id === this.#editor.view.now.scene)?.group ?? 0;
    const create = () => {
      if (!name.value.trim()) return name.focus();
      this.#window.closeFlyout();
      this.#create({ group: group.value, name: name.value.trim() });
    };
    const createOnEnter = (event) => {
      if (event.key === "Enter") create();
    };
    const name = html2`<input class="field name-field new-timeline__name" type="text" maxlength="60" placeholder="name" enterkeyhint="done" onkeydown=${createOnEnter}>`;
    const group = html2`<select class="new-timeline__groups">${groups.map((each, k) => html2`<option value=${each.name} selected=${k === usual}>${each.name}</option>`)}</select>`;
    const panel = html2`<div><h4>New timeline</h4><div class="new-timeline">
      ${name}<label class="new-timeline__group">in the group ${group}</label><button class="new-timeline__create" onclick=${create}>Create</button>
    </div></div>`;
    if (this.#window.openFlyout(anchor, panel)) name.focus();
  }
  #create(wanted) {
    const { show: show2 } = this.#editor;
    this.#awaited = wanted;
    show2.send({ do: "newTimeline", ...wanted });
    setTimeout(() => {
      if (this.#awaited !== wanted) return;
      this.#awaited = null;
      this.#window.showMessage(show2.state.log.findLast((line) => line.includes("new timeline")) ?? `${wanted.name}: not made`);
    }, MADE_WITHIN_MS);
  }
};

// src/extensions/timeline/transport/transport.ts
var HOLD_MS3 = 800;
function transport(player, scene) {
  const play = html2`<button class="transport__button transport__button--play" aria-label="Play or stop" title="play / stop (Space)"></button>`;
  onPress(play, () => player.playOrStop(scene));
  const fade = html2`<button class="transport__button" title="the music fades out, then it stops" onclick=${() => player.fadeOut(scene)}>fade out</button>`;
  const rewind = html2`<button class="transport__button" title="to the start (Home)" onclick=${() => player.seek(scene, 0)}>⇤</button>`;
  const position = html2`<b class="transport__position"></b>`;
  const lock = lockButton(player, scene);
  const sync = () => {
    const state = player.stateOf(scene);
    if (!state) return;
    play.classList.toggle("transport__button--playing", state.playing);
    fade.disabled = !state.playing;
    fade.classList.toggle("transport__button--fading", state.fadingOut);
    position.textContent = timeText(player.positionOf(scene));
    lock.hidden = !state.onAir;
    lock.classList.toggle("transport__button--unlocked", !state.locked);
    lock.textContent = state.locked ? "ON AIR, locked: hold to edit" : "ON AIR: edits show at once. Lock";
  };
  sync();
  return { element: html2`<div class="transport">${play}${fade}${rewind}${position}${lock}</div>`, sync };
}
function lockButton(player, scene) {
  let holding;
  const letGo = () => {
    clearTimeout(holding);
    button3.classList.remove("transport__button--holding");
  };
  const open2 = () => {
    letGo();
    player.lock(scene, false);
  };
  const press = () => {
    if (!player.stateOf(scene)?.locked) return player.lock(scene, true);
    button3.classList.add("transport__button--holding");
    holding = setTimeout(open2, HOLD_MS3);
  };
  const noMenu = (event) => event.preventDefault();
  const button3 = html2`<button class="transport__button transport__button--lock" onpointerdown=${press} onpointerup=${letGo} onpointerleave=${letGo} onpointercancel=${letGo} oncontextmenu=${noMenu}></button>`;
  return button3;
}

// src/extensions/timeline/screen/toolbar.ts
var EASES = [
  ["soft", "Soft", "from this keyframe to the next: slowly off, slowly there"],
  ["line", "Line", "from this keyframe to the next: evenly"],
  ["hold", "Hold", "stays as it is, and jumps at the next keyframe"],
  ["smooth", "Smooth", "a curve through the keyframes around"]
];
var Toolbar = class {
  #editor;
  #transport = html2`<div></div>`;
  #buttons;
  #eases;
  #easeGroup;
  #marks = html2`<span class="timeline-bar__marks"></span>`;
  element;
  #playing = null;
  constructor(editor, zoom) {
    this.#editor = editor;
    const made = this.#buttons = buttons(editor, zoom);
    this.#eases = new Map(EASES.map(([ease, label3, hint]) => [ease, button2(label3, hint, () => editor.ease(ease))]));
    this.#easeGroup = html2`<div class="timeline-bar__eases">${[...this.#eases.values()]}</div>`;
    this.element = html2`<div class="timeline-bar">
      ${this.#transport}${this.#marks}
      <span class="timeline-bar__gap"></span>
      ${this.#easeGroup}${made.camera}${made.values}${made.snap}${made.split}${made.remove}${made.undo}${made.redo}
      ${button2("Zoom −", "Longer stretch", () => zoom.by(1 / 1.5))}${button2("Zoom +", "Shorter stretch", () => zoom.by(1.5))}${button2("Fit", "All of it", () => zoom.by(0))}${made.fitSelected}
    </div>`;
  }
  draw() {
    const { session, view } = this.#editor;
    const { scene, snaps, showsLanes } = view.now;
    this.element.hidden = !scene;
    if (!scene) return;
    this.#followScene(scene);
    this.syncTime();
    const made = this.#buttons;
    const canEdit = this.#editor.selectedSong ? this.#editor.canEditSongs : session.isEditable;
    made.snap.classList.toggle("timeline-bar__button--on", snaps);
    made.values.classList.toggle("timeline-bar__button--on", showsLanes);
    made.split.disabled = !canEdit;
    made.remove.disabled = !canEdit || !(this.#editor.selected || this.#editor.selectedSong || this.#editor.transitions.selected);
    made.undo.disabled = !session.canUndo;
    made.fitSelected.disabled = !(this.#editor.selected || this.#editor.selectedSong);
    made.redo.disabled = !session.canRedo;
    made.camera.hidden = !this.#editor.cameraKeys.clip;
    for (const each of made.camera.querySelectorAll("button")) each.disabled = !session.isEditable && each.dataset.edits === "true";
    this.#drawEases();
    this.#marks.textContent = marksText(view.now, (scene2) => nameOf(this.#editor.show.state, scene2));
  }
  /** The position, between two states too. */
  syncTime() {
    this.#playing?.sync();
  }
  #followScene(scene) {
    if (this.#playing?.scene === scene) return;
    const { element, sync } = transport(this.#editor.player, scene);
    this.#playing = { scene, sync };
    this.#transport.replaceChildren(element);
  }
  /** The way from the selected keyframe to the next one: shown while there is one. A value that only jumps has no other way. */
  #drawEases() {
    const { selectedKeyframe: keyframe, selected, session, show: show2, view } = this.#editor;
    this.#easeGroup.hidden = !keyframe;
    if (!keyframe || !selected) return;
    const param = sceneById(show2.state, selected.clip.scene)?.params.find(({ name }) => name === view.now.keyframe?.name);
    const onlyJumps = !param || jumps(param);
    for (const [ease, each] of this.#eases) {
      each.disabled = onlyJumps || !session.isEditable;
      each.classList.toggle("timeline-bar__button--on", ease === (onlyJumps ? "hold" : keyframe.ease));
    }
  }
};
function marksText({ marks, source }, nameOf3) {
  const parts = [marks.in !== null && `In ${timeText(marks.in)}`, marks.out !== null && `Out ${timeText(marks.out)}`];
  if (source) parts.unshift(`Source ${nameOf3(source.scene)}${source.preset ? ` · ${source.preset}` : ""}`);
  return parts.filter(Boolean).join(" · ");
}
function buttons(editor, zoom) {
  return {
    values: button2("Values", "the selected clip's keyframes, as lanes under its track (V)", () => editor.toggleLanes()),
    snap: button2("Snap", "edges attract (N)", () => editor.toggleSnaps()),
    split: button2("Split", "the clip or song in two at the playhead (S)", () => editor.split()),
    remove: button2("Delete", "the selected keyframe, else the selected clip, song or dissolve (Delete)", () => editor.remove()),
    undo: button2("Undo", "Cmd Z", () => editor.session.undo()),
    redo: button2("Redo", "Shift Cmd Z", () => editor.session.redo()),
    fitSelected: button2("Fit clip", "Selected clip (Z)", () => zoom.fitSelected()),
    camera: cameraButtons(editor)
  };
}
function cameraButtons(editor) {
  const keys4 = editor.cameraKeys;
  const key = button2("Key camera", "Camera key here (K)", () => keys4.key());
  const remove = button2("Unkey", "Delete camera key (⇧K)", () => keys4.remove());
  key.dataset.edits = remove.dataset.edits = "true";
  return html2`<div class="timeline-bar__camera">${button2("◆◀", "Camera key before ([)", () => keys4.go(-1))}${key}${button2("▶◆", "Next camera key (])", () => keys4.go(1))}${remove}</div>`;
}
function button2(label3, hint, act) {
  return html2`<button class="timeline-bar__button" title=${hint} onclick=${act}>${label3}</button>`;
}

// src/extensions/timeline/screen/values-panel.ts
var KEPT5 = "cn-timeline-values";
var USUAL = 280;
var LOWEST2 = 90;
var ValuesPanel = class {
  element;
  divider;
  #height = heightFrom(kept(KEPT5));
  constructor(...strips) {
    this.element = html2`<div class="timelines__values">${strips}</div>`;
    this.divider = divider({
      begin: () => {
        const from2 = this.element.offsetHeight;
        return (down) => this.#set(from2 + down);
      },
      reset: () => this.#set(USUAL)
    });
    this.#show();
  }
  #set(height) {
    this.#height = height < LOWEST2 ? 0 : height;
    this.#show();
    keep(KEPT5, String(this.#height && this.element.offsetHeight));
  }
  #show() {
    this.element.style.height = `${this.#height}px`;
  }
};
function heightFrom(text) {
  const height = Number(text ?? USUAL);
  return Number.isFinite(height) && height >= 0 ? height : USUAL;
}

// src/extensions/timeline/screen/timelines-screen.ts
var TimelinesScreen = class {
  #editor;
  #list;
  #toolbar;
  #error = html2`<div class="timelines__error"></div>`;
  #songStrip;
  #strip;
  #tape;
  #values;
  #tracks;
  #upload;
  #linked;
  #waiting;
  element;
  /** Drawn right now; asked for again meanwhile (drawing opens a timeline, or ends what is in hand). */
  #isDrawing = false;
  #isAskedAgain = false;
  constructor(editor, window3, { controls, server }) {
    this.#editor = editor;
    const say = (message) => window3.showMessage(message);
    this.#waiting = new WaitingSongs(editor, say);
    this.#upload = new UploadSong(editor, { say, changed: () => this.draw(), waiting: this.#waiting });
    this.#linked = new LinkedSongs({ editor, window: window3, waiting: this.#waiting, server });
    this.#tracks = new TracksView({ editor, window: window3, upload: this.#upload, linked: this.#linked, waiting: this.#waiting });
    this.#list = new TimelineList(editor, window3);
    this.#toolbar = new Toolbar(editor, { by: (factor) => this.#tracks.zoom(factor), fitSelected: () => this.#tracks.fitSelected() });
    this.#songStrip = new SongStrip(editor);
    this.#strip = new ClipStrip(editor, controls);
    this.#tape = new SourceTapeView(editor);
    this.#values = new ValuesPanel(this.#strip.element, this.#songStrip.element, this.#tape.element);
    controls.onDidRegister(() => this.#strip.forget());
    this.element = html2`<div class="timelines">
      <div class="timelines__head">${this.#list.element}${this.#toolbar.element}</div>${this.#error}${this.#values.element}${this.#values.divider}${this.#tracks.element}${this.#upload.element}
    </div>`;
    takeDroppedFiles(this.element, {
      upload: this.#upload,
      timeAt: (event) => this.#tracks.songTimeAt(event) ?? (editor.canEditSongs ? editor.playhead : null),
      isOpen: () => editor.view.now.scene !== null,
      say
    });
  }
  /** The selected clip or song fills the view. */
  fitSelected() {
    this.#tracks.fitSelected();
  }
  /** All of it in view. */
  fitAll() {
    this.#tracks.zoom(0);
  }
  draw() {
    this.#isAskedAgain = this.#isDrawing;
    if (this.#isDrawing) return;
    this.#isDrawing = true;
    try {
      this.#drawAll();
    } finally {
      this.#isDrawing = false;
    }
    if (this.#isAskedAgain) this.draw();
  }
  #drawAll() {
    const { session, view } = this.#editor;
    this.#list.choose();
    session.follow(view.now.scene);
    this.#waiting.placeReady();
    this.#linked.follow();
    const isOpen = view.now.scene !== null;
    for (const element of [this.#values.element, this.#values.divider, this.#tracks.element]) element.hidden = !isOpen;
    this.#list.draw();
    this.#toolbar.draw();
    const error = session.state?.error;
    this.#error.textContent = error ? `Its file cannot be read, so it cannot be changed here: ${error}` : "";
    if (isOpen) for (const part of [this.#strip, this.#songStrip, this.#tracks, this.#tape]) part.draw();
    if (isOpen && view.now.source) for (const strip of [this.#strip, this.#songStrip]) strip.element.hidden = true;
  }
  /** The time goes on between two states. */
  tick() {
    if (!this.#editor.session.state?.playing) return;
    this.#toolbar.syncTime();
    this.#tracks.movePlayhead();
  }
};

// src/extensions/timeline/transport/strip-transport.ts
var StripTransport = class {
  #editor;
  #shown = null;
  constructor(editor) {
    this.#editor = editor;
  }
  /** What the strip shows of `scene`; null: it is no timeline. */
  of({ id, kind }) {
    if (kind !== "timeline") return null;
    const made = transport(this.#editor.player, id);
    this.#shown = { scene: id, sync: made.sync };
    return made;
  }
  /** The time goes on between two states. */
  tick() {
    const { show: show2, player } = this.#editor;
    const shown3 = this.#shown;
    if (shown3 && show2.state.show.selected === shown3.scene && player.stateOf(shown3.scene)?.playing) shown3.sync();
  }
};

// src/extensions/timeline/timeline.ts
var SCREEN3 = "timelines";
var timeline = {
  id: "timeline",
  activate(context) {
    const { show: show2, window: window3, controls, subscriptions } = context;
    const editor = new Editor(show2, {
      fetchContent: (scene) => getJson(`/api/timeline?scene=${encodeURIComponent(scene)}`),
      fetchPeaks,
      nextFrame: (run) => requestAnimationFrame(run),
      say: (message) => window3.showMessage(message),
      ask: (interruption) => confirmInterruption(document.body, interruption)
    });
    const screen = new TimelinesScreen(editor, window3, {
      controls,
      server: folderServer
    });
    const strip = new StripTransport(editor);
    const edited = new EditedTimeline(editor);
    const draw = () => {
      const isShown = window3.screen === SCREEN3;
      if (isShown) screen.draw();
      edited.follow(isShown ? editor.view.now.scene : null);
    };
    subscriptions.push(
      edited,
      window3.registerScreen({ id: SCREEN3, title: "Timelines", hint: "scenes at set times: made and played here", order: 20, element: screen.element }),
      controls.registerSceneExtra((scene) => strip.of(scene)),
      show2.onDidChange(["show", "controls", "live", "timelines", "sound"], draw),
      editor.onDidChange(draw),
      window3.onDidChangeScreen(draw),
      everyFrame(() => window3.screen === SCREEN3 ? screen.tick() : strip.tick()),
      ...keys2(context, editor, screen),
      ...cutActions(context.actions, editor, { isShown: () => window3.screen === SCREEN3, fitAll: () => screen.fitAll() })
    );
    addEventListener("resize", draw);
    subscriptions.push(new Disposable(() => removeEventListener("resize", draw)));
    draw();
  }
};
function keys2({ window: window3, actions }, editor, screen) {
  const when = () => window3.screen === SCREEN3 && editor.view.now.scene !== null;
  const all = [
    ["play", [{ key: " " }], () => editor.playOrStop()],
    ["snap", [{ key: "n" }], () => editor.toggleSnaps()],
    ["values", [{ key: "v" }], () => editor.toggleLanes()],
    ["fitSelected", [{ key: "z" }], () => screen.fitSelected()],
    ["split", [{ key: "s" }], () => editor.split()],
    ["delete", [{ key: "delete" }, { key: "backspace" }], () => editor.remove()],
    ["start", [{ key: "home" }], () => editor.seek(0)],
    ["secondBefore", [{ key: "arrowleft", repeats: true }], () => editor.step(-1)],
    ["nextSecond", [{ key: "arrowright", repeats: true }], () => editor.step(1)],
    ["deselect", [{ key: "escape" }], () => editor.deselect()],
    ["undo", [{ key: "mod+z", shift: false, repeats: true }], () => editor.session.undo()],
    ["redo", [{ key: "mod+z", shift: true, repeats: true }], () => editor.session.redo()],
    ["dissolve", [{ key: "t" }], () => editor.transitions.dissolve()],
    ["cut", [], () => editor.transitions.cut()],
    ["smoothCut", [], () => editor.transitions.smoothCut()],
    ["keyCamera", [{ key: "k", shift: false }], () => editor.cameraKeys.key()],
    ["removeCameraKey", [{ key: "k", shift: true }], () => editor.cameraKeys.remove()],
    ["cameraKeyBefore", [{ key: "[" }], () => editor.cameraKeys.go(-1)],
    ["nextCameraKey", [{ key: "]" }], () => editor.cameraKeys.go(1)]
  ];
  const length = [{ key: ",", by: -1 }, { key: ".", by: 1 }].map(({ key, by }) => actions.registerKey({ key, action: "timeline.transitionLength", args: [by], when }));
  return [
    ...all.flatMap(([name, bindings, act]) => {
      const action = `timeline.${name}`;
      return [actions.register(action, act), ...bindings.map((binding) => actions.registerKey({ repeats: false, ...binding, action, when }))];
    }),
    // (by steps: quarter beats when snapping, else frames; the Speed Editor's jog gives several at once)
    actions.register("timeline.transitionLength", (by) => editor.transitions.changeLength(by)),
    ...length
  ];
}
function everyFrame(run) {
  let frame = 0;
  const tick = () => {
    run();
    frame = requestAnimationFrame(tick);
  };
  tick();
  return new Disposable(() => cancelAnimationFrame(frame));
}

// src/extensions/transition/transition.ts
var transition = {
  id: "transition",
  activate({ show: show2, window: window3, actions, subscriptions }) {
    const cut = html2`<button class="side-button take-button">CUT</button>`;
    onPress(cut, () => actions.run("transition.cut"));
    const auto = autoButton(show2, () => actions.run("transition.auto"));
    const keepColors = keepColorsButton(show2);
    const menuRate = html2`<span></span>`;
    const rate = stepper(html2`<span>AUTO ${menuRate}</span>`, { less: () => actions.run("transition.rateDown"), more: () => actions.run("transition.rateUp") });
    const draw = () => {
      auto.draw();
      keepColors.draw();
      menuRate.textContent = rateText(show2);
    };
    subscriptions.push(
      window3.addTo("side", keepColors.element, 40),
      window3.addTo("side", cut, 70),
      window3.addTo("side", auto.element, 80),
      window3.addTo("menu", rate, 20),
      show2.onDidChange(["show", "live"], draw),
      actions.register("transition.cut", () => show2.sendToMe({ do: "cut" })),
      actions.register("transition.auto", () => show2.sendToMe({ do: "auto" })),
      actions.register("transition.rateUp", () => show2.sendToMe({ do: "rateUp" })),
      actions.register("transition.rateDown", () => show2.sendToMe({ do: "rateDown" })),
      ...keys3({ window: window3, actions })
    );
    draw();
  }
};
function keys3({ window: window3, actions }) {
  const when = () => window3.takesShowKeys;
  const byKey = { " ": "transition.auto", c: "transition.cut", "+": "transition.rateUp", "=": "transition.rateUp", "-": "transition.rateDown" };
  return Object.entries(byKey).map(([key, action]) => actions.registerKey({ key, action, when }));
}
function autoButton(show2, act) {
  const rate = html2`<small class="side-button__note"></small>`;
  const progress2 = html2`<span class="take-button__progress"></span>`;
  const element = html2`<button class="side-button take-button">AUTO${rate}${progress2}</button>`;
  onPress(element, act);
  const draw = () => {
    const { transitionPosition } = show2.activeMe;
    rate.textContent = rateText(show2);
    element.classList.toggle("take-button--mixing", transitionPosition != null);
    progress2.style.width = `${(transitionPosition ?? 0) * 100}%`;
  };
  return { element, draw };
}
function keepColorsButton(show2) {
  const waits = html2`<small class="side-button__note"></small>`;
  const toggle2 = () => show2.sendToMe({ do: "keepColors", on: show2.activeMe.keepsColors === "off" });
  const hint = "every background takes the colours of the one on air, also after the next CUT or AUTO; a colour changed meanwhile changes all of them";
  const element = html2`<button class="side-button" title=${hint} onclick=${toggle2}>KEEP COLOURS${waits}</button>`;
  const draw = () => {
    const { keepsColors } = show2.activeMe;
    element.classList.toggle("side-button--on", keepsColors !== "off");
    waits.textContent = keepsColors === "waiting" ? "waits for colours" : "";
  };
  return { element, draw };
}
function rateText(show2) {
  return `${show2.activeMe.transitionRate.toFixed(2)} s`;
}

// src/extensions.ts
var extensions = [
  grid,
  sceneStrip,
  animations,
  pinning,
  colors,
  images,
  mes,
  musicPlayer,
  beat,
  transition,
  automix,
  brightness,
  alarms,
  showMenu,
  help,
  apc,
  health,
  awake,
  arrange,
  timeline,
  speedEditor,
  routing,
  showSetup,
  renders,
  soundOutputs,
  delayMeasure,
  setupMode
];

// src/hosts/actions/actions.ts
var Actions = class {
  #handlers = /* @__PURE__ */ new Map();
  #keys = /* @__PURE__ */ new Set();
  constructor() {
    document.addEventListener("keydown", (event) => this.#onKey(event));
  }
  /** `<extension>.<name>`; registered twice is an error. */
  register(id, handler) {
    if (this.#handlers.has(id)) throw new Error(`the action ${id} is there already`);
    this.#handlers.set(id, handler);
    return new Disposable(() => this.#handlers.delete(id));
  }
  /** Whether there is an action `id` (one of an extension that is not there, or not yet). */
  has(id) {
    return this.#handlers.has(id);
  }
  run(id, ...args) {
    const handler = this.#handlers.get(id);
    if (!handler) throw new Error(`there is no action ${id}`);
    handler(...args);
  }
  /** Of several for a key, the first whose `when` holds runs. Keys typed into a field are never meant. */
  registerKey(binding) {
    this.#keys.add(binding);
    return new Disposable(() => this.#keys.delete(binding));
  }
  #onKey(event) {
    if (isField2(event.target)) return;
    const key = (event.ctrlKey || event.metaKey ? "mod+" : "") + event.key.toLowerCase();
    const binding = [...this.#keys].find((each) => each.key === key && (each.shift ?? event.shiftKey) === event.shiftKey && (each.when?.() ?? true));
    if (!binding) return;
    event.preventDefault();
    if (event.repeat && binding.repeats === false) return;
    this.run(binding.action, ...binding.args ?? []);
  }
};
function isField2(target) {
  return target instanceof HTMLElement && ["INPUT", "SELECT", "TEXTAREA"].includes(target.tagName);
}

// src/hosts/controls/control-box.ts
function valueText() {
  return html2`<span class="control__value"></span>`;
}
function controlBox(param, input, { value, extras, more }) {
  return html2`<div class=${classes("control", more)} data-param=${param.name}>
    <div class="control__head"><b class="control__name">${param.label}</b>${value ?? null}${extras}</div>
    ${input}
  </div>`;
}

// src/hosts/controls/color-control.ts
function colorControl(param, target, { extras, openPicker }) {
  const text = valueText();
  const head2 = html2`<button class="control__color opens" title="any colour, and the scene's colours together" onclick=${() => openPicker(head2)}>
    <b class="control__name">${param.label}</b>${text}
  </button>`;
  const { hue } = target;
  const fader2 = hue ? new Fader({ min: 0, max: 1, value: 0, look: "hue", onValue: (position) => hue.turn(param, position), onHold: (held) => target.hold?.(param, held) }) : null;
  const element = html2`<div class="control control--vertical" data-param=${param.name}>${head2}${extras}${fader2?.element ?? null}${fader2?.number ?? null}</div>`;
  const sync = () => {
    const color = target.valueOf(param);
    if (!Array.isArray(color)) return;
    text.textContent = head2.style.background = toHex(color);
    head2.classList.toggle("control__color--light", isLight(color));
    fader2?.setDisabled(target.isMoved(param));
    const position = hue?.of(param);
    if (fader2 && !fader2.held && position !== void 0) fader2.show(position);
  };
  return { element, param, fader: fader2, sync };
}

// src/hosts/controls/button-controls.ts
function switchControl(param, target, extras) {
  let shown3 = false;
  const show2 = (on) => {
    shown3 = on;
    button3.classList.toggle("toggle--on", on);
    button3.setAttribute("aria-pressed", String(on));
    button3.textContent = on ? "on" : "off";
  };
  const flip = () => {
    if (target.isMoved(param)) return;
    show2(!shown3);
    target.set(param, shown3);
  };
  const button3 = html2`<button class="toggle control__button" onclick=${flip}></button>`;
  return { element: controlBox(param, button3, { extras }), param, fader: null, sync: () => show2(!!target.valueOf(param)) };
}
function choiceControl(param, target, extras) {
  const buttons2 = param.values.map((value, k) => {
    const choose = () => {
      if (target.isMoved(param)) return;
      show2(value);
      target.set(param, value);
    };
    return html2`<button class="segmented__button" onclick=${choose}>${param.labels[k] ?? String(value)}</button>`;
  });
  const show2 = (chosen) => buttons2.forEach((button3, k) => button3.classList.toggle("segmented__button--chosen", param.values[k] === chosen));
  const element = controlBox(param, html2`<div class="segmented">${buttons2}</div>`, { extras, more: "control--wide" });
  return { element, param, fader: null, sync: () => show2(target.valueOf(param)) };
}
function eventControl(param, target, extras) {
  const button3 = html2`<button class="control__button" onclick=${() => target.set(param, true)}>fire</button>`;
  return { element: controlBox(param, button3, { extras }), param, fader: null, sync: () => {
  } };
}

// src/hosts/controls/fader-control.ts
function faderControl(param, target, extras) {
  const text = valueText();
  const write2 = (value) => text.textContent = param.name === INTENSITY ? percent(value) : formatValue(value);
  const onValue = (value) => {
    write2(value);
    target.set(param, value);
  };
  const fader2 = new Fader({ min: param.min, max: param.max, value: Number(param.default), onValue, onHold: (held) => target.hold?.(param, held) });
  const element = html2`<div class="control control--vertical" data-param=${param.name}>
    <b class="control__name" title=${param.label}>${param.label}</b>${text}${extras}${fader2.element}${fader2.number}
  </div>`;
  const sync = () => {
    fader2.setDisabled(target.isMoved(param));
    const value = target.valueOf(param);
    if (fader2.held || typeof value !== "number") return;
    fader2.show(value);
    write2(value);
  };
  return { element, param, fader: fader2, sync };
}

// src/hosts/controls/field-controls.ts
function numberControl(param, target, extras) {
  const text = valueText();
  text.classList.add("control__value--at-end");
  const typed = () => {
    const value = parseFloat(input.value);
    if (!Number.isFinite(value)) return;
    text.textContent = formatValue(value);
    target.set(param, value);
  };
  const input = html2`<input class="field" type="number" step="any" oninput=${typed} ${whileHeld(param, target)}>`;
  const sync = () => {
    input.disabled = target.isMoved(param);
    const value = target.valueOf(param);
    if (isTypedIn(input) || typeof value !== "number") return;
    input.value = String(value);
    text.textContent = formatValue(value);
  };
  return { element: controlBox(param, input, { value: text, extras }), param, fader: null, sync };
}
function textControl(param, target, extras) {
  const send = () => target.set(param, input.value);
  const typed = () => {
    if (!target.waitsForEnter?.()) send();
  };
  const input = html2`<input class="field" type="text" oninput=${typed} onchange=${send} ${whileHeld(param, target)}>`;
  const sync = () => {
    const value = target.valueOf(param);
    input.disabled = target.isMoved(param);
    if (!isTypedIn(input)) input.value = String(value ?? "");
  };
  return { element: controlBox(param, input, { extras, more: "control--wide" }), param, fader: null, sync };
}
function whileHeld(param, target) {
  return { onfocus: () => target.hold?.(param, true), onblur: () => target.hold?.(param, false) };
}
function isTypedIn(input) {
  return document.activeElement === input;
}

// src/hosts/controls/point-control.ts
function pointControl(param, target, extras) {
  const text = valueText();
  const { pad: pad2, show: show2 } = padOf(target.size);
  const { min, max } = rangeOf2(param, target.size);
  let held = false;
  const write2 = (point) => {
    show2(clamp01((point[0] - min[0]) / (max[0] - min[0])), clamp01((point[1] - min[1]) / (max[1] - min[1])));
    text.textContent = point.map(formatValue).join(", ");
  };
  const set = (point) => {
    write2(point);
    target.set(param, point);
  };
  const moveTo = (event) => {
    const at = pad2.getBoundingClientRect();
    const x = clamp01((event.clientX - at.left) / at.width);
    const y = clamp01(1 - (event.clientY - at.top) / at.height);
    set([min[0] + x * (max[0] - min[0]), min[1] + y * (max[1] - min[1])]);
  };
  const hold = (on) => {
    held = on;
    target.hold?.(param, on);
  };
  pad2.onpointerdown = (event) => {
    if (target.isMoved(param)) return;
    pad2.setPointerCapture(event.pointerId);
    hold(true);
    moveTo(event);
  };
  pad2.onpointermove = (event) => {
    if (held) moveTo(event);
  };
  pad2.onpointerup = pad2.onpointercancel = () => {
    if (held) hold(false);
  };
  pad2.ondblclick = () => {
    if (!target.isMoved(param)) set([...param.default]);
  };
  const sync = () => {
    const value = target.valueOf(param);
    if (!held && Array.isArray(value)) write2([Number(value[0]) || 0, Number(value[1]) || 0]);
  };
  return { element: controlBox(param, pad2, { value: text, extras, more: "control--wide" }), param, fader: null, sync };
}
function padOf(size) {
  const horizontal = html2`<i class="pad__line pad__line--horizontal"></i>`;
  const vertical = html2`<i class="pad__line pad__line--vertical"></i>`;
  const dot2 = html2`<i class="pad__dot"></i>`;
  const pad2 = html2`<div class="pad" style=${{ aspectRatio: `${size[0]} / ${size[1]}` }}>${horizontal}${vertical}${dot2}</div>`;
  const show2 = (x, y) => {
    dot2.style.left = vertical.style.left = `${x * 100}%`;
    dot2.style.top = horizontal.style.top = `${(1 - y) * 100}%`;
  };
  return { pad: pad2, show: show2 };
}
function rangeOf2(param, size) {
  const { min, max } = param;
  if (min && max && max[0] > min[0] && max[1] > min[1]) return { min, max };
  const defaults = Array.isArray(param.default) ? param.default : [];
  const inPixels = defaults.some((value) => Math.abs(Number(value)) > 1);
  return { min: [0, 0], max: inPixels ? [size[0], size[1]] : [1, 1] };
}

// src/hosts/camera-gestures/camera-gestures.ts
var WHEEL_PX = 100;
function cameraGestures(surface, hand) {
  const pointers = /* @__PURE__ */ new Map();
  const listening = new AbortController();
  const { signal } = listening;
  const size = () => surface.getBoundingClientRect().height || 1;
  const middle = () => {
    const all = [...pointers.values()];
    const x = all.reduce((sum, p) => sum + p.x, 0) / all.length;
    const y = all.reduce((sum, p) => sum + p.y, 0) / all.length;
    const spread = all.length > 1 ? Math.hypot(all[0].x - all[1].x, all[0].y - all[1].y) : 0;
    return { x, y, spread };
  };
  surface.addEventListener("pointerdown", (event) => {
    if (!pointers.size) hand.begin();
    surface.setPointerCapture(event.pointerId);
    pointers.set(event.pointerId, { x: event.clientX, y: event.clientY });
    event.preventDefault();
  }, { signal });
  surface.addEventListener("pointermove", (event) => {
    const was = pointers.get(event.pointerId);
    if (!was) return;
    const before = middle();
    pointers.set(event.pointerId, { x: event.clientX, y: event.clientY });
    const after = middle();
    const h = size();
    if (pointers.size === 1) hand.drag({ dx: (event.clientX - was.x) / h, dy: -(event.clientY - was.y) / h, shift: event.shiftKey, alt: event.altKey });
    else hand.twoFingers({ dx: (after.x - before.x) / h, dy: -(after.y - before.y) / h, spread: before.spread > 0 ? after.spread / before.spread : 1 });
  }, { signal });
  const up = (event) => {
    if (!pointers.delete(event.pointerId)) return;
    if (!pointers.size) hand.end();
  };
  surface.addEventListener("pointerup", up, { signal });
  surface.addEventListener("pointercancel", up, { signal });
  surface.addEventListener("wheel", (event) => {
    event.preventDefault();
    hand.begin();
    hand.wheel(event.deltaY / WHEEL_PX * (event.ctrlKey ? 4 : 1));
    hand.end();
  }, { signal, passive: false });
  surface.style.touchAction = "none";
  return new Disposable(() => listening.abort());
}

// src/hosts/controls/camera-pad.ts
var SEEN = 3;
var RAY = 0.35;
function cameraPad(params, target) {
  const pad2 = new CameraPad(params, target);
  return { element: pad2.element, param: params[0], fader: null, sync: () => pad2.sync() };
}
var CameraPad = class {
  element;
  #params;
  #target;
  #surface = html2`<div class="camera-pad__surface"></div>`;
  #steering = html2`<div class="camera-pad__steering"></div>`;
  #roll;
  #fov;
  #text = html2`<span class="camera-pad__where"></span>`;
  #steeringNow = "orbit";
  /** The camera while a hand moves it: the values in the show may lag behind. */
  #held = null;
  constructor(params, target) {
    this.#params = params;
    this.#target = target;
    this.#roll = this.#slider(6, (roll2) => this.#setNow({ ...this.#camera(), roll: roll2 }));
    this.#fov = this.#slider(7, (fov) => this.#setNow({ ...this.#camera(), fov }));
    const sliders = html2`<div class="camera-pad__sliders">
      <label class="camera-pad__slider">roll${this.#roll}</label><label class="camera-pad__slider">fov${this.#fov}</label>
    </div>`;
    const body = html2`<div class="camera-pad">${this.#steering}${this.#surface}${sliders}${this.#text}</div>`;
    this.element = controlBox({ ...params[0], label: "camera" }, body, { extras: [], more: "control--wide control--camera" });
    this.#surface.ondblclick = () => this.#set(cameraOf((name) => Number(this.#param(name).default)));
    cameraGestures(this.#surface, {
      begin: () => this.#begin(),
      drag: (move2) => this.#move((camera) => dragged(camera, this.#steeringNow, move2)),
      twoFingers: (move2) => this.#move((camera) => twoFingered(camera, this.#steeringNow, move2)),
      wheel: (steps2) => this.#move((camera) => wheeled(camera, this.#steeringNow, steps2)),
      end: () => this.#end()
    });
    this.#drawSteering();
  }
  sync() {
    this.element.classList.toggle("control--moved", this.#isMoved());
    if (this.#held) return;
    this.#draw(this.#camera());
  }
  #slider(index, onValue) {
    const param = this.#params[index];
    const range = param.kind === "float" ? param : { min: null, max: null };
    const slider = numberInput(range, Number(param.default), onValue);
    slider.onpointerdown = () => this.#begin();
    slider.onpointerup = slider.onpointercancel = () => this.#end();
    return slider;
  }
  #drawSteering() {
    const choose = (steering) => {
      this.#steeringNow = steering;
      this.#drawSteering();
    };
    this.#steering.replaceChildren(segmented([["orbit", "Orbit", "turn round the target"], ["fly", "Fly", "look and move"]], this.#steeringNow, choose));
  }
  #camera() {
    return this.#held ?? cameraOf((name) => Number(this.#target.valueOf(this.#param(name))));
  }
  #param(name) {
    return this.#params[CAMERA_NAMES.indexOf(name)];
  }
  #isMoved() {
    return this.#params.some((param) => this.#target.isMoved(param));
  }
  #begin() {
    if (this.#isMoved() || this.#held) return;
    this.#held = this.#camera();
    this.#target.hold?.(this.#params[0], true);
  }
  #move(how) {
    if (!this.#held) return;
    this.#setNow(how(this.#held));
  }
  /** While in hand: the camera from now on. */
  #setNow(camera) {
    if (!this.#held) return;
    this.#held = this.#within(camera);
    this.#set(this.#held);
  }
  #end() {
    if (!this.#held) return;
    this.#held = null;
    this.#target.hold?.(this.#params[0], false);
    this.sync();
  }
  #set(camera) {
    if (this.#isMoved()) return;
    this.#draw(camera);
    const values = cameraValues(camera).map(([name, value]) => [this.#param(name), value]);
    if (this.#target.setGroup) return this.#target.setGroup(values);
    for (const [param, value] of values) this.#target.set(param, value);
  }
  /** Each value within its control's range. */
  #within(camera) {
    const clamped = cameraValues(camera).map(([name, value]) => {
      const param = this.#param(name);
      const [min, max] = param.kind === "float" ? [param.min ?? -Infinity, param.max ?? Infinity] : [-Infinity, Infinity];
      return [name, Math.min(max, Math.max(min, value))];
    });
    const byName = new Map(clamped);
    return cameraOf((name) => byName.get(name) ?? 0);
  }
  #draw(camera) {
    this.#text.textContent = `${camera.pos.map(formatValue).join(" ")} → ${camera.target.map(formatValue).join(" ")}`;
    for (const [slider, value] of [[this.#roll, camera.roll], [this.#fov, camera.fov]]) {
      if (document.activeElement !== slider) slider.value = String(value);
      fillTrack(slider);
    }
    this.#surface.replaceChildren(sketch(camera));
  }
};
function sketch(camera) {
  const reach = Math.max(SEEN, ...[...camera.pos, ...camera.target].map(Math.abs)) * 1.15;
  const at = ([x, , z]) => [x, z].map((v) => v.toFixed(3)).join(",");
  const view = viewOf(camera);
  const distance2 = Math.hypot(...camera.target.map((v, k) => v - camera.pos[k]));
  const wing = (side) => {
    const ray = view.fwd.map((v, k) => camera.pos[k] + (v + side * view.right[k] * view.tan) * distance2 * (1 + RAY));
    return at(ray);
  };
  const lines2 = Array.from({ length: Math.floor(reach) * 2 + 1 }, (_, k) => k - Math.floor(reach));
  return svg2`<svg class="camera-pad__sketch" viewBox="${-reach} ${-reach} ${2 * reach} ${2 * reach}" preserveAspectRatio="xMidYMid meet">
    ${lines2.map((v) => svg2`<path class=${v === 0 ? "camera-pad__axis" : "camera-pad__grid"} d="M${v},${-reach}V${reach}M${-reach},${v}H${reach}"/>`)}
    <polygon class="camera-pad__seen" points="${at(camera.pos)} ${wing(-1)} ${wing(1)}"/>
    <path class="camera-pad__ray" d="M${at(camera.pos)}L${at(camera.target)}"/>
    <circle class="camera-pad__target" cx=${camera.target[0]} cy=${camera.target[2]} r=${reach * 0.03}/>
    <circle class="camera-pad__camera" cx=${camera.pos[0]} cy=${camera.pos[2]} r=${reach * 0.045}/>
  </svg>`;
}

// src/hosts/controls/controls.ts
var Controls = class {
  #kinds = /* @__PURE__ */ new Map();
  #controlExtras = /* @__PURE__ */ new Set();
  #sceneExtras = /* @__PURE__ */ new Set();
  #menus = /* @__PURE__ */ new Set();
  #registered = new EventEmitter();
  #openPicker = () => {
  };
  constructor() {
    this.registerKind("float", (param, target, extras) => isRanged(param) ? faderControl(param, target, extras) : numberControl(param, target, extras));
    this.registerKind("color", (param, target, extras) => colorControl(param, target, { extras, openPicker: (anchor) => this.#openPicker(param, target, anchor) }));
    this.registerKind("bool", switchControl);
    this.registerKind("choice", choiceControl);
    this.registerKind("point", pointControl);
    this.registerKind("text", textControl);
    this.registerKind("event", eventControl);
  }
  /** After an extension added something: controls made before do not have it. */
  onDidRegister = this.#registered.event;
  /** Controls of `kind` are made by `factory` (an image needs files, which this host knows nothing of). */
  registerKind(kind, factory) {
    this.#kinds.set(kind, factory);
    this.#registered.fire();
    return new Disposable(() => this.#kinds.delete(kind));
  }
  registerControlExtra(extra) {
    return this.#add(this.#controlExtras, extra);
  }
  registerControlMenu(menu3) {
    return this.#add(this.#menus, menu3);
  }
  /** The entries of the menu the live control of `param` opens, as things are now (none: it opens none). */
  menuOf(scene, param) {
    return [...this.#menus].flatMap((menu3) => menu3(scene, param) ?? []);
  }
  registerSceneExtra(extra) {
    return this.#add(this.#sceneExtras, extra);
  }
  registerColorPicker(open2) {
    this.#openPicker = open2;
    return new Disposable(() => this.#openPicker = () => {
    });
  }
  /** The control of `param` for `target`, by the kind of its value; null: nothing here makes one of that kind. */
  create(param, target, extras = []) {
    return this.#kinds.get(param.kind)?.(param, target, extras) ?? null;
  }
  /** The camera pad of a scene with the laterna camera v1, in place of its eight controls (`names`); null: it has none. */
  createCamera(scene, target) {
    const params = scene.camera ? cameraParams(scene.params) : null;
    return params && { control: cameraPad(params, target), names: new Set(params.map((param) => param.name)) };
  }
  /** What the live control of `param` has besides: its elements are `create`'s `extras`. */
  extrasOfControl(scene, param) {
    return [...this.#controlExtras].flatMap((extra) => extra(scene, param) ?? []);
  }
  /** What `scene` has under its live controls. */
  extrasOfScene(scene) {
    return [...this.#sceneExtras].flatMap((extra) => extra(scene) ?? []);
  }
  #add(extras, extra) {
    extras.add(extra);
    this.#registered.fire();
    return new Disposable(() => extras.delete(extra));
  }
};

// src/hosts/extension-host/extension-host.ts
function activateAll(extensions2, shared) {
  const subscriptions = [];
  for (const extension of extensions2) {
    try {
      extension.activate({ ...shared, subscriptions });
    } catch (error) {
      console.error(`the extension ${extension.id} did not start`, error);
      shared.window.showMessage(`${extension.id} did not start: ${error}`);
    }
  }
  return new Disposable(() => Disposable.from(...subscriptions).dispose());
}

// src/main.ts
var window2 = new AppWindow(document.body, firstScreen());
var show = null;
var connection2 = new Connection({
  onState(parts) {
    if (show) return show.receive(parts);
    if (!isWhole(parts)) return;
    show = new Show(parts, { deliver: (commands) => connection2.send(commands), nextFrame: requestAnimationFrame.bind(globalThis) });
    activateAll(extensions, { show, window: window2, actions: new Actions(), controls: new Controls() });
  },
  onError: (message) => window2.showMessage(message),
  onOnline: (online) => window2.setOnline(online)
});
if (location.search.includes("pin=")) history.replaceState(null, "", location.pathname + location.hash);
connection2.start();
function firstScreen() {
  if (location.pathname === "/setup") return "routing";
  return location.hash.slice(1) || LIVE;
}
