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
  return !!(parts.show && parts.controls && parts.live && parts.timelines && parts.log);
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

// src/core/arrangement/arrangement.ts
function rowsOf(me) {
  return [...me.dsks.map((_, k) => `dsk${k + 1}`), "pgm", "pvw"];
}
function isDskRow(row) {
  return row.startsWith("dsk");
}
function dskIndex(row) {
  return Number(row.slice(3)) - 1;
}
function rowLabel(row) {
  return isDskRow(row) ? `DSK ${row.slice(3)}` : row.toUpperCase();
}
function isVisible(arrangement, me, row, scene) {
  const settingRow = row === "pgm" ? "pvw" : row;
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
function numberedScenes(state, me, bank) {
  const { arrangement, scenes } = state.show;
  return bank.filter((i) => i !== null && isVisible(arrangement, me, "pvw", scenes[i]));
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
function ownBanks(state, me) {
  const indexOf = new Map(state.show.scenes.map((scene, i) => [scene.id, i]));
  const slots = state.show.arrangement.banks[me.name]?.slots;
  return slots?.map((bank) => bank.map((id) => id === null ? null : indexOf.get(id) ?? null));
}
function banksByGroup(state, me, cols) {
  const { arrangement, scenes, groups } = state.show;
  const hasButton = (i) => rowsOf(me).some((row) => isVisible(arrangement, me, row, scenes[i]));
  const placed = groups.flatMap((_, group) => columnsInOrder(state, group)).filter(hasButton);
  return Array.from({ length: BANKS }, (_, k) => placed.slice(k * cols, (k + 1) * cols));
}
var bankOfMe = (name) => ({
  key: `bank ${name}`,
  of: (state) => state.live.mes.find((me) => me.name === name)?.bank ?? 0,
  with: (state, bank) => {
    const mes = state.live.mes.map((me) => me.name === name ? { ...me, bank } : me);
    return { ...state, live: { ...state.live, mes } };
  }
});

// src/core/scenes/scenes.ts
function sceneById(state, id) {
  return state.show.scenes.find((scene) => scene.id === id);
}
function nameOf(state, id) {
  const scene = sceneById(state, id);
  return scene?.look.name || scene?.name || id;
}
function selectScene(show2, id) {
  show2.change(SELECTED, id, { do: "select", scene: id });
}
var SELECTED = {
  key: "selected",
  of: (state) => state.show.selected,
  with: (state, selected) => ({ ...state, show: { ...state.show, selected } })
};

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
var html = Object.assign(hypertext(renderHtml, (fragment) => {
  if (fragment.firstChild === null)
    return null;
  if (fragment.firstChild === fragment.lastChild)
    return fragment.removeChild(fragment.firstChild);
  const span = document.createElement("span");
  span.appendChild(fragment);
  return span;
}), { fragment: hypertext(renderHtml, (fragment) => fragment) });
var svg = Object.assign(hypertext(renderSvg, (g) => {
  if (g.firstChild === null)
    return null;
  if (g.firstChild === g.lastChild)
    return g.removeChild(g.firstChild);
  return g;
}), { fragment: hypertext(renderSvg, (g) => {
  const fragment = document.createDocumentFragment();
  while (g.firstChild)
    fragment.appendChild(g.firstChild);
  return fragment;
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

// src/hosts/window/flyouts.ts
var MARGIN = 8;
var GAP = 6;
var Flyouts = class {
  #open = null;
  constructor() {
    document.addEventListener("pointerdown", (event) => this.#onPress(event.target), true);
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
    const open = this.#open;
    if (!open) return;
    this.#open = null;
    open.anchor.classList.remove("opens--open");
    open.flyout.element.remove();
    open.closed.fire();
  }
  #onPress(target) {
    if (!this.#open) return;
    const { flyout, anchor } = this.#open;
    if (!flyout.element.contains(target) && !anchor.contains(target)) this.close();
  }
};
function place(element, at) {
  const { offsetWidth: width, offsetHeight: height } = element;
  const left = at.left < innerWidth / 2 ? at.left : at.right - width;
  element.style.left = `${Math.max(MARGIN, Math.min(innerWidth - width - MARGIN, left))}px`;
  const below = at.bottom + GAP;
  const above = at.top - GAP - height;
  const lowest = innerHeight - MARGIN - height;
  element.style.top = `${below <= lowest ? below : above >= MARGIN ? above : Math.max(MARGIN, lowest)}px`;
}

// src/core/values/values.ts
function clamp01(x) {
  return Math.min(1, Math.max(0, x));
}
function toHex(color) {
  const channel = (k) => Math.round(clamp01(color?.[k] ?? 0) * 255).toString(16).padStart(2, "0");
  return `#${channel(0)}${channel(1)}${channel(2)}`;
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

// src/hosts/window/live-screen.ts
var LOWEST = 0.45;
var HIGHEST = 2.5;
var LOWEST_FADER = 64;
var DESK_FRAME = 24;
var KEPT = "cn-rows";
var LiveScreen = class {
  grid = html2`<div class="live__grid"></div>`;
  side = html2`<div class="live__side"></div>`;
  desk = html2`<div class="live__desk"></div>`;
  #divider = html2`<div class="live__divider" title="drag: the grid higher or lower (double click: as it was)"><span class="live__divider-grip"></span></div>`;
  element = html2`<div class="live"><div class="live__deck">${this.grid}${this.side}</div>${this.#divider}${this.desk}</div>`;
  /** as chosen by hand (kept on this device) */
  #wanted = clampRows(Number(kept(KEPT)) || 1);
  #shown = 0;
  constructor() {
    this.#show(this.#wanted);
    this.#followDivider();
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
    return Math.max(1, labels2.reduce((sum, label) => sum + label.offsetHeight, 0) / this.#shown);
  }
  /** As high as the rows may be so that the desk has room for its head (`data-desk-head`) and a row of faders. */
  #highest() {
    if (matchMedia("(max-height: 560px)").matches) return HIGHEST;
    return clampRows(this.#shown + (this.desk.clientHeight - this.#deskNeeds()) / this.#stretchable());
  }
  #deskNeeds() {
    const item = [...this.desk.children].find((child) => !child.hidden);
    const fader = item?.querySelector(".fader");
    const box = fader?.parentElement;
    if (!fader || !box) return 0;
    const head = item.querySelector("[data-desk-head]")?.offsetHeight ?? 0;
    return head + box.offsetHeight - fader.offsetHeight + LOWEST_FADER + DESK_FRAME;
  }
  #followDivider() {
    const bar = this.#divider;
    let from = null;
    bar.onpointerdown = (event) => {
      bar.setPointerCapture(event.pointerId);
      from = { y: event.clientY, rows: this.#shown, perRow: this.#stretchable() };
      bar.classList.add("live__divider--held");
    };
    bar.onpointermove = (event) => {
      if (from) this.#want(from.rows + (event.clientY - from.y) / from.perRow);
    };
    bar.onpointerup = bar.onpointercancel = () => {
      from = null;
      bar.classList.remove("live__divider--held");
    };
    bar.ondblclick = () => this.#want(1);
  }
};
function clampRows(rows) {
  return LOWEST + clamp01((rows - LOWEST) / (HIGHEST - LOWEST)) * (HIGHEST - LOWEST);
}

// src/hosts/window/logo.ts
var LOGO = () => svg2`<svg class="topbar__logo" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><rect x="3" y="1.2" width="3" height="3"/><rect x="3" y="4.85" width="3" height="3"/><rect x="3" y="8.5" width="3" height="3"/><rect x="3" y="12.15" width="3" height="3"/><rect x="3" y="15.8" width="3" height="3"/><rect x="3" y="19.45" width="3" height="3"/><rect x="6.65" y="19.45" width="3" height="3"/><rect x="10.3" y="19.45" width="3" height="3"/><rect x="13.95" y="19.45" width="3" height="3"/><rect x="6.65" y="15.8" width="3" height="3" opacity="0.8"/><rect x="10.3" y="15.8" width="3" height="3" opacity="0.35"/><rect x="10.3" y="12.15" width="3" height="3" opacity="0.6"/><rect x="13.95" y="12.15" width="3" height="3" opacity="0.4"/><rect x="13.95" y="8.5" width="3" height="3" opacity="0.3"/><rect x="17.6" y="8.5" width="3" height="3" opacity="0.22"/><rect x="17.6" y="4.85" width="3" height="3" opacity="0.14"/></svg>`;

// src/hosts/window/window.ts
var LIVE = "live";
var MESSAGE_MS = 1e4;
var AppWindow = class {
  #flyouts = new Flyouts();
  #live = new LiveScreen();
  #screens = /* @__PURE__ */ new Map();
  #screenChanged = new EventEmitter();
  #menu = html2`<div class="menu"></div>`;
  #tabs = html2`<div class="topbar__tabs"></div>`;
  #topbar;
  #body = html2`<main class="window__screens"></main>`;
  #message = html2`<div class="window__message" role="status"></div>`;
  #offline = html2`<div class="window__offline" hidden>switcher not reachable</div>`;
  #screen;
  #messageEnds;
  /** `screen`: the one shown first. */
  constructor(root, screen) {
    this.#screen = screen;
    const sign = html2`<button class="topbar__sign opens" aria-label="menu" title="editor, times, windows, log" onclick=${() => this.openFlyout(sign, this.#menu)}>${LOGO()}</button>`;
    this.#topbar = html2`<header class="topbar">${sign}${this.#tabs}</header>`;
    root.replaceChildren(this.#topbar, this.#body, this.#message, this.#offline);
    this.registerScreen({ id: LIVE, title: "Live", order: 0, element: this.#live.element });
    document.addEventListener("focusout", () => scrollTo(0, 0));
  }
  get screen() {
    return this.#screen;
  }
  /** After another screen is shown. */
  onDidChangeScreen = this.#screenChanged.event;
  registerScreen(screen) {
    const tab = html2`<button class="topbar__tab" title=${screen.hint ?? null} onclick=${() => this.showScreen(screen.id)}>${screen.title}</button>`;
    this.#screens.set(screen.id, { screen, tab });
    insertInOrder(this.#tabs, tab, screen.order);
    this.#body.append(screen.element);
    this.#drawScreens();
    return new Disposable(() => {
      this.#screens.delete(screen.id);
      tab.remove();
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
  /** Puts `element` into `area`, the lower `order` first. */
  addTo(area, element, order) {
    insertInOrder(this.#areaElement(area), element, order);
    return new Disposable(() => element.remove());
  }
  /**
   * Opens `content` over the page beside `anchor`, instead of what was open; null when it was open there already: the
   * same button closes it again.
   */
  openFlyout(anchor, content) {
    return this.#flyouts.open(anchor, content);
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
    return area === "menu" ? this.#menu : this.#live[area];
  }
  #drawScreens() {
    for (const [id, { screen, tab }] of this.#screens) {
      const shown = id === this.#screen;
      screen.element.hidden = !shown;
      tab.classList.toggle("topbar__tab--shown", shown);
      tab.setAttribute("aria-pressed", String(shown));
    }
  }
};
function insertInOrder(parent, element, order) {
  element.dataset.order = String(order);
  const next = [...parent.children].find((child) => Number(child.dataset.order ?? -Infinity) > order);
  parent.insertBefore(element, next ?? null);
}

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
  constructor(element, head, show2) {
    this.#element = element;
    this.#head = head;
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
    const place2 = `${name} ${this.#stride()}`;
    if (place2 !== this.#placed) {
      this.#placed = place2;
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
    this.#head.querySelectorAll(".bank-button").forEach((button, k) => button.classList.toggle("bank-button--shown", k === bank));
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

// src/extensions/grid/scene-button.ts
function sceneButton(show2, place2) {
  const { scene, row } = place2;
  const name = nameOf(show2.state, scene.id);
  const picture = row === "pvw" ? scene.thumbnail : null;
  const press = () => {
    if (isDskRow(row)) show2.send(armed(show2, dskIndex(row), scene.id));
    else show2.sendToMe({ do: row === "pgm" ? "program" : "cue", scene: scene.id });
    selectPressed(show2, scene.id);
  };
  const look = isDskRow(row) ? "key" : row;
  return html2`<button class=${classes("scene-button", `scene-button--${look}`, picture && "scene-button--picture")} style=${picture ? `background-image: url("${picture}");` : null}
      title=${name} data-id=${scene.id} data-row=${row} onclick=${press}>
    ${topLine(place2)}
    ${row !== "pgm" ? html2`<span class="scene-button__name">${name}</span>` : null}
    ${isDskRow(row) ? halves(show2, scene, dskIndex(row)) : null}
  </button>`;
}
function selButton(show2, scene) {
  const select = () => selectScene(show2, show2.state.show.selected === scene.id ? null : scene.id);
  return html2`<button class="sel-button" title=${nameOf(show2.state, scene.id)} data-id=${scene.id} onclick=${select}>
    SEL<span class="sel-button__cost"></span><i class="sel-button__share"></i>
  </button>`;
}
function topLine({ scene, row, number }) {
  const { frameRateCap: cap, renderScale: scale } = scene.look;
  const key = isDskRow(row) || number < 1 || number > 9 ? null : row === "pgm" ? `⌃${number}` : `${number}`;
  return html2`<span class="scene-button__top">
    ${key}
    ${scene.note ? html2`<i class="scene-button__note" title=${scene.note}></i>` : null}
    ${cap ? html2`<span class="scene-button__badge">${cap.fps}/s${cap.blend ? " ⇢" : ""}</span>` : null}
    ${scale ? html2`<span class="scene-button__badge">${scale.div === 2 ? "½" : "¼"}</span>` : null}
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
var COLUMN = 78;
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
    const count = columnCount(state, activeMe);
    document.documentElement.style.setProperty("--columns", String(count));
    const columns = { gridTemplateColumns: `repeat(${count}, minmax(0, 1fr))`, minWidth: `${count * COLUMN - 6}px` };
    const heights = ["42px", ...lines(activeMe).map((line) => line === null ? GAP_ROW : isDskRow(line) ? DSK_ROW : SCENE_ROW)].join(" ");
    this.#labels.style.gridTemplateRows = `34px 5px ${heights}`;
    morphChildren(this.#labels, labels(activeMe));
    Object.assign(this.#head.style, columns);
    morphChildren(this.#head, [...this.#bankButtons(activeMe, banks, count), html2`<div class="grid__rule grid__rule--all"></div>`]);
    morphChildren(this.#pages, banks.map((bank) => html2`<div class="grid__columns grid__page" style=${{ ...columns, gridTemplateRows: heights }}>${this.#cells(activeMe, bank)}</div>`));
  }
  /** As many bank buttons as there are columns. */
  #bankButtons(me, banks, count) {
    return Array.from({ length: count }, (_, k) => {
      if (k >= BANKS) return html2`<div></div>`;
      const name = bankName(this.#show.state, me, k, banks[k]);
      return html2`<button class=${classes("bank-button", !name && "bank-button--empty")} title=${name} onclick=${() => showBank(this.#show, k)}>
        ${k + 1}${name ? html2`<small class="bank-button__name">${name}</small>` : null}
      </button>`;
    });
  }
  /** A bank's cells: SEL, DSK 1..n, a gap, PGM, PVW. */
  #cells(me, bank) {
    const { arrangement, scenes } = this.#show.state.show;
    const numbered = numberedScenes(this.#show.state, me, bank);
    const cells = bank.map((i) => i === null ? html2`<div></div>` : selButton(this.#show, scenes[i]));
    for (const row of lines(me)) {
      for (const i of bank) {
        if (row === null) cells.push(html2`<div></div>`);
        else if (i === null || !isVisible(arrangement, me, row, scenes[i])) cells.push(html2`<div class="grid__cell"><div class="grid__empty"></div></div>`);
        else cells.push(html2`<div class="grid__cell">${sceneButton(this.#show, { scene: scenes[i], row, number: numbered.indexOf(i) + 1 })}</div>`);
      }
    }
    return cells;
  }
};
function lines(me) {
  return rowsOf(me).flatMap((row) => row === "pgm" && me.dsks.length ? [null, row] : [row]);
}
function labels(me) {
  const rows = lines(me).map((row) => row === null ? html2`<div></div>` : html2`<div class="grid__label" data-stretches>${rowLabel(row)}</div>`);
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
  for (const button of grid2.querySelectorAll(".sel-button")) showSel(button, show2, me);
  for (const button of grid2.querySelectorAll(".scene-button")) {
    const { id, row } = button.dataset;
    if (row === "pgm") button.classList.toggle("scene-button--on", id === me.program?.scene);
    else if (row === "pvw") {
      button.classList.toggle("scene-button--on", id === me.preview?.scene);
      button.classList.toggle("scene-button--mixing", me.transitionPosition != null);
    } else showDsk(button, me, dskIndex(row));
  }
}
function showSel(button, { state }, me) {
  const id = button.dataset.id;
  button.classList.toggle("sel-button--on", id === state.show.selected);
  const cost = costOn(me, state.live.scenes[id]?.cost, sceneById(state, id)?.look.frameRateCap);
  showCost(button, cost ?? { share: 0, short: "", inWords: "" });
}
function showCost(button, { share, short, inWords }) {
  const text = button.querySelector(".sel-button__cost");
  const bar = button.querySelector(".sel-button__share");
  text.textContent = short;
  text.title = inWords;
  bar.style.setProperty("--share", String(Math.min(1, share)));
  bar.classList.toggle("sel-button__share--warm", share > 0.4 && share <= 0.75);
  bar.classList.toggle("sel-button__share--hot", share > 0.75);
}
function showDsk(button, me, index) {
  const dsk = me.dsks[index];
  const current = dsk?.source === button.dataset.id && (dsk.tie || dsk.onAir || dsk.level > 0);
  const onAir = current && dsk.level > 0;
  button.classList.toggle("scene-button--on", current);
  button.classList.toggle("scene-button--air", onAir);
  button.classList.toggle("scene-button--armed", current && dsk.tie);
  if (current) writeHalves(button, { armed: dsk.tie, onAir });
}
function writeHalves(button, { armed: armed2, onAir }) {
  const [secondary, primary] = button.querySelectorAll(".scene-button__half");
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
  activate({ show: show2, window: window2, actions, subscriptions }) {
    const view = new GridView(show2);
    let builtFrom = "";
    const draw = () => {
      const from = whatItIsBuiltFrom(show2);
      if (from !== builtFrom) {
        builtFrom = from;
        view.build();
        window2.fitRows();
      }
      showTally(view.element, show2);
      view.banks.follow();
    };
    subscriptions.push(
      window2.addTo("grid", view.element, 0),
      show2.onDidChange(["show", "live"], draw),
      window2.onDidChangeScreen(draw),
      actions.register("grid.cueNumber", (n) => cueNumber(show2, n, "cue")),
      actions.register("grid.takeNumber", (n) => cueNumber(show2, n, "program")),
      actions.register("grid.nextBank", (by) => showBank(show2, show2.activeMe.bank + by)),
      ...keys({ window: window2, actions })
    );
    draw();
  }
};
function keys({ window: window2, actions }) {
  const when = () => window2.screen === LIVE || window2.screen === "edit";
  const numbers = Array.from({ length: 9 }, (_, i) => i + 1);
  return [
    ...numbers.map((n) => actions.registerKey({ key: `${n}`, action: "grid.cueNumber", args: [n], when })),
    ...numbers.map((n) => actions.registerKey({ key: `mod+${n}`, action: "grid.takeNumber", args: [n], when })),
    actions.registerKey({ key: "pagedown", action: "grid.nextBank", args: [1], when }),
    actions.registerKey({ key: "pageup", action: "grid.nextBank", args: [-1], when })
  ];
}
function cueNumber(show2, n, how) {
  const { state, activeMe } = show2;
  const index = numberedScenes(state, activeMe, banksOf(state, activeMe)[activeMe.bank])[n - 1];
  if (index === void 0) return;
  const scene = state.show.scenes[index].id;
  show2.sendToMe({ do: how, scene });
  if (state.show.selected !== scene) selectScene(show2, scene);
}
function whatItIsBuiltFrom({ state, activeMe }) {
  const scenes = state.show.scenes.map((scene) => [scene.id, scene.name, scene.thumbnail, scene.note, scene.look, scene.group]);
  return sortedJson([state.show.activeMe, activeMe.dsks.length, state.show.arrangement, state.show.groups, scenes]);
}

// src/extensions.ts
var extensions = [grid];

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
    if (isField(event.target)) return;
    const key = (event.ctrlKey || event.metaKey ? "mod+" : "") + event.key.toLowerCase();
    const binding = [...this.#keys].find((each) => each.key === key && (each.when?.() ?? true));
    if (!binding) return;
    event.preventDefault();
    this.run(binding.action, ...binding.args ?? []);
  }
};
function isField(target) {
  return target instanceof HTMLElement && ["INPUT", "SELECT", "TEXTAREA"].includes(target.tagName);
}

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
async function reloadIfServed() {
  const response = await fetch("/", { cache: "no-store" }).catch(() => null);
  if (response?.ok) location.reload();
}

// src/core/params/params.ts
var INTENSITY = "@audio";
function isRanged(param) {
  return param.kind === "float" && param.min !== null && param.max !== null && param.max > param.min;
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
  const head = html2`<button class="control__color opens" title="any colour, and the scene's colours together" onclick=${() => openPicker(head)}>
    <b class="control__name">${param.label}</b>${text}
  </button>`;
  const { hue } = target;
  const fader = hue ? new Fader({ min: 0, max: 1, value: 0, look: "hue", onValue: (position) => hue.turn(param, position), onHold: (held) => target.hold?.(param, held) }) : null;
  const element = html2`<div class="control control--vertical" data-param=${param.name}>${head}${extras}${fader?.element ?? null}${fader?.number ?? null}</div>`;
  const sync = () => {
    const color = target.valueOf(param);
    if (!Array.isArray(color)) return;
    text.textContent = head.style.background = toHex(color);
    head.classList.toggle("control__color--light", isLight(color));
    fader?.setDisabled(target.isMoved(param));
    const position = hue?.of(param);
    if (fader && !fader.held && position !== void 0) fader.show(position);
  };
  return { element, param, fader, sync };
}

// src/hosts/controls/button-controls.ts
function switchControl(param, target, extras) {
  const show2 = (on) => {
    button.classList.toggle("toggle--on", on);
    button.setAttribute("aria-pressed", String(on));
    button.textContent = on ? "on" : "off";
  };
  const flip = () => {
    const on = !target.valueOf(param);
    show2(on);
    target.set(param, on);
  };
  const button = html2`<button class="toggle control__button" onclick=${flip}></button>`;
  return { element: controlBox(param, button, { extras }), param, fader: null, sync: () => show2(!!target.valueOf(param)) };
}
function choiceControl(param, target, extras) {
  const buttons = param.values.map((value, k) => {
    const choose = () => {
      show2(value);
      target.set(param, value);
    };
    return html2`<button class="segmented__button" onclick=${choose}>${param.labels[k] ?? String(value)}</button>`;
  });
  const show2 = (chosen) => buttons.forEach((button, k) => button.classList.toggle("segmented__button--chosen", param.values[k] === chosen));
  const element = controlBox(param, html2`<div class="segmented">${buttons}</div>`, { extras, more: "control--wide" });
  return { element, param, fader: null, sync: () => show2(target.valueOf(param)) };
}
function eventControl(param, target, extras) {
  const button = html2`<button class="control__button" onclick=${() => target.set(param, true)}>fire</button>`;
  return { element: controlBox(param, button, { extras }), param, fader: null, sync: () => {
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
  const fader = new Fader({ min: param.min, max: param.max, value: Number(param.default), onValue, onHold: (held) => target.hold?.(param, held) });
  const element = html2`<div class="control control--vertical" data-param=${param.name}>
    <b class="control__name" title=${param.label}>${param.label}</b>${text}${extras}${fader.element}${fader.number}
  </div>`;
  const sync = () => {
    fader.setDisabled(target.isMoved(param));
    const value = target.valueOf(param);
    if (fader.held || typeof value !== "number") return;
    fader.show(value);
    write2(value);
  };
  return { element, param, fader, sync };
}

// src/hosts/controls/field-controls.ts
function numberControl(param, target, extras) {
  const text = valueText();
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
  const { pad, show: show2 } = padOf(target.size);
  const { min, max } = rangeOf(param, target.size);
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
    const at = pad.getBoundingClientRect();
    const x = clamp01((event.clientX - at.left) / at.width);
    const y = clamp01(1 - (event.clientY - at.top) / at.height);
    set([min[0] + x * (max[0] - min[0]), min[1] + y * (max[1] - min[1])]);
  };
  const hold = (on) => {
    held = on;
    target.hold?.(param, on);
  };
  pad.onpointerdown = (event) => {
    if (target.isMoved(param)) return;
    pad.setPointerCapture(event.pointerId);
    hold(true);
    moveTo(event);
  };
  pad.onpointermove = (event) => {
    if (held) moveTo(event);
  };
  pad.onpointerup = pad.onpointercancel = () => {
    if (held) hold(false);
  };
  pad.ondblclick = () => set([...param.default]);
  const sync = () => {
    const value = target.valueOf(param);
    if (!held && Array.isArray(value)) write2([Number(value[0]) || 0, Number(value[1]) || 0]);
  };
  return { element: controlBox(param, pad, { value: text, extras, more: "control--wide" }), param, fader: null, sync };
}
function padOf(size) {
  const horizontal = html2`<i class="pad__line pad__line--horizontal"></i>`;
  const vertical = html2`<i class="pad__line pad__line--vertical"></i>`;
  const dot = html2`<i class="pad__dot"></i>`;
  const pad = html2`<div class="pad" style=${{ aspectRatio: `${size[0]} / ${size[1]}` }}>${horizontal}${vertical}${dot}</div>`;
  const show2 = (x, y) => {
    dot.style.left = vertical.style.left = `${x * 100}%`;
    dot.style.top = horizontal.style.top = `${(1 - y) * 100}%`;
  };
  return { pad, show: show2 };
}
function rangeOf(param, size) {
  const { min, max } = param;
  if (min && max && max[0] > min[0] && max[1] > min[1]) return { min, max };
  const defaults = Array.isArray(param.default) ? param.default : [];
  const inPixels = defaults.some((value) => Math.abs(Number(value)) > 1);
  return { min: [0, 0], max: inPixels ? [size[0], size[1]] : [1, 1] };
}

// src/hosts/controls/controls.ts
var Controls = class {
  #kinds = /* @__PURE__ */ new Map();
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
  /** Controls of `kind` are made by `factory` (an image needs files, which this host knows nothing of). */
  registerKind(kind, factory) {
    this.#kinds.set(kind, factory);
    return new Disposable(() => this.#kinds.delete(kind));
  }
  registerColorPicker(open) {
    this.#openPicker = open;
    return new Disposable(() => this.#openPicker = () => {
    });
  }
  /** The control of `param` for `target`, by the kind of its value; null: nothing here makes one of that kind. */
  create(param, target, extras = []) {
    return this.#kinds.get(param.kind)?.(param, target, extras) ?? null;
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
var window = new AppWindow(document.body, firstScreen());
var show = null;
var connection = new Connection({
  onState(parts) {
    if (show) return show.receive(parts);
    if (!isWhole(parts)) return;
    show = new Show(parts, { deliver: (commands) => connection.send(commands), nextFrame: requestAnimationFrame.bind(globalThis) });
    activateAll(extensions, { show, window, actions: new Actions(), controls: new Controls() });
  },
  onError: (message) => window.showMessage(message),
  onOnline: (online) => window.setOnline(online)
});
if (location.search.includes("pin=")) history.replaceState(null, "", location.pathname + location.hash);
connection.start();
function firstScreen() {
  if (location.pathname === "/setup") return "routing";
  return location.hash.slice(1) || LIVE;
}
