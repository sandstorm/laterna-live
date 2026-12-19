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
function hypertext(render2, postprocess) {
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
    const root = render2(string);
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

// src/ui/common.ts
function byId(id) {
  const element = document.getElementById(id);
  if (!element) throw new Error(`the page has no #${id}`);
  return element;
}
function withoutLineBreak(s) {
  if (/^\s*$/.test(s)) return s.includes("\n") ? "" : s;
  return s.replace(/>\n\s*/g, ">").replace(/\n\s*</g, "<").replace(/\n\s*/g, " ");
}
var compactedStrings = /* @__PURE__ */ new WeakMap();
function compact(strings) {
  let compacted = compactedStrings.get(strings);
  if (!compacted) {
    const raw = strings.raw.map(withoutLineBreak);
    compacted = Object.assign([...raw], { raw });
    compactedStrings.set(strings, compacted);
  }
  return compacted;
}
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
var HANDLERS = ["onclick", "onpointerdown", "onpointerup", "onpointercancel", "onpointerleave", "onchange", "oninput", "onkeydown", "oncontextmenu"];
var HANDLERS_ATTRIBUTE = "data-handlers";
function labelHandlers(roots) {
  const byLabel = /* @__PURE__ */ new Map();
  const label = (element) => {
    const handlers = {};
    for (const name of HANDLERS) if (element[name]) handlers[name] = element[name];
    if (Object.keys(handlers).length === 0) return;
    const n = String(byLabel.size);
    byLabel.set(n, handlers);
    element.setAttribute(HANDLERS_ATTRIBUTE, n);
  };
  for (const root of roots) {
    if (root instanceof HTMLElement) label(root);
    if (root instanceof Element || root instanceof DocumentFragment) root.querySelectorAll("*").forEach(label);
  }
  return byLabel;
}
function morphChildren(live, next) {
  const roots = Array.isArray(next) ? next : next instanceof DocumentFragment ? [...next.childNodes] : [next];
  const byLabel = labelHandlers(roots);
  Idiomorph.morph(live, roots, {
    morphStyle: "innerHTML",
    ignoreActiveValue: true,
    callbacks: {
      // an element that stays loses its handlers: those it should have now come with the attribute
      beforeNodeMorphed: (old) => {
        if (old instanceof HTMLElement) for (const name of HANDLERS) old[name] = null;
        return true;
      }
    }
  });
  for (const element of live.querySelectorAll(`[${HANDLERS_ATTRIBUTE}]`)) {
    Object.assign(element, byLabel.get(element.getAttribute(HANDLERS_ATTRIBUTE)));
    element.removeAttribute(HANDLERS_ATTRIBUTE);
  }
}
function post(url, body) {
  return fetch(url, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });
}
async function postJson(url, body) {
  const response = await post(url, body);
  return await response.json();
}
async function getJson(url) {
  const response = await fetch(url, { cache: "no-store" });
  return await response.json();
}

// src/ui/setup/model.ts
function feedsOf(keys) {
  const keyPicture = (k) => k % 2 ? "k2" : "k1";
  const keyFeeds = Array.from({ length: keys }, (_, k) => ({
    id: `key${k + 1}`,
    label: `KEY ${k + 1}`,
    desc: `key ${k + 1} alone, on transparent`,
    pic: [keyPicture(k)]
  }));
  return [
    { id: "program", label: "PROGRAM", desc: "everything on air", pic: ["bg", "k1", "k2"] },
    { id: "clean", label: "CLEAN", desc: "without the keys", pic: ["bg"] },
    ...keyFeeds,
    { id: "keys", label: "KEYS", desc: keys === 2 ? "both keys, on transparent" : "all keys, on transparent", pic: ["k1", "k2"] }
  ];
}
var FEEDS = feedsOf(8);
function feedLabel(feed) {
  return FEEDS.find((f) => f.id === feed)?.label ?? feed;
}
var SIGNALS = {
  fill: "Fill (picture)",
  key: "Key (alpha as grey)",
  fillkey: "Fill + Key (2 connectors)",
  internal: "Card keys it over its input"
};
function copyRoutes(routes) {
  return routes.map((r) => ({ ...r }));
}
function outputKey(r) {
  if (r.window) return "window:" + r.me;
  if (r.decklink !== void 0) return "decklink:" + r.decklink.split(":")[0];
  if (r.syphon !== void 0) return "syphon:" + r.syphon;
  return "png:" + r.png;
}
function sameRoute(a, b) {
  return JSON.stringify(a) === JSON.stringify(b);
}
function parseDeckLink(spec) {
  const [dev, ...rest] = spec.split(":");
  const parsed = { dev, mode: "1080p50", signal: "fill", psf: false };
  for (const part of rest) {
    if (SIGNALS[part]) parsed.signal = part;
    else if (part === "psf") parsed.psf = true;
    else if (part) parsed.mode = part;
  }
  return parsed;
}
function deckLinkSpec(d) {
  return [d.dev, d.mode, d.signal].join(":") + (d.psf ? ":psf" : "");
}
function modeFps(mode) {
  const m = mode.match(/^\d+([ip])([\d.]+)$/);
  if (!m) return null;
  const fieldsPerFrame = m[1] === "i" ? 2 : 1;
  return Number(m[2]) / fieldsPerFrame;
}
function framesPerSecond(rate) {
  if (typeof rate === "number") return rate;
  const [frames, seconds] = rate.split("/").map(Number);
  return Math.round(frames / (seconds || 1) * 100) / 100;
}

// src/ui/setup/words.ts
function deviceName(id) {
  return info().devices.find((d) => d.id === id)?.name ?? `device ${id} (not found now)`;
}
function displayName(display) {
  if (display === null || display === void 0) return "a window on the main display";
  return info().displays?.[display] ?? `display ${display} (not connected now)`;
}
function title(r) {
  if (r.window) return ["HDMI", `HDMI ${r.me}`, displayName(r.display)];
  if (r.decklink !== void 0) {
    const dev = parseDeckLink(r.decklink).dev;
    return ["SDI", `DeckLink ${dev}`, deviceName(dev)];
  }
  if (r.syphon !== void 0) return ["SY", `Syphon “${r.syphon}”`, "for other apps on this Mac"];
  return ["PNG", "PNG frames", r.png ?? ""];
}
function changes() {
  const { applied, draft } = setup;
  const out = [];
  if (setup.fps.draft !== setup.fps.applied) out.push({ text: `show: ${setup.fps.applied} → ${setup.fps.draft} fps`, warn: false });
  const name = (r) => title(r)[1];
  const shows = (r) => {
    const where = r.window ? ` on ${displayName(r.display)}` : "";
    return `${r.me} ${feedLabel(r.feed)}${where}${r.ftb ? "" : " (no FTB)"}`;
  };
  const signal = (spec) => {
    const d = parseDeckLink(spec ?? "");
    return d.signal ? `${d.signal} ${d.mode}` : "";
  };
  for (const r of draft) {
    const was = applied.find((a) => outputKey(a) === outputKey(r));
    if (!was) out.push({ text: `${name(r)}: new, shows ${shows(r)}`, warn: false });
    else if (was.on !== r.on) out.push({ text: `${name(r)}: ${r.on ? `on, shows ${shows(r)}` : "off"}`, warn: !r.on });
    else if (!sameRoute(was, r)) {
      const signalChange = r.decklink !== void 0 && was.decklink !== r.decklink ? ` (${signal(was.decklink)} → ${signal(r.decklink)})` : "";
      out.push({ text: `${name(r)}: ${shows(was)} → ${shows(r)}${signalChange}`, warn: false });
    }
  }
  for (const a of applied) {
    if (!draft.some((r) => outputKey(r) === outputKey(a))) out.push({ text: `${name(a)}: removed (stops sending)`, warn: false });
  }
  const deckLinksOf = (routes, me) => routes.filter((r) => r.me === me && r.on && r.decklink !== void 0).map((r) => r.decklink).sort().join("|");
  for (const m of info().mes) {
    const before = deckLinksOf(applied, m.name);
    if (before !== deckLinksOf(draft, m.name) && before !== "") {
      out.push({ text: `the DeckLink outputs of ${m.name} restart: black for about a second`, warn: true });
    }
  }
  return out;
}

// src/ui/setup/identify.ts
var allOutputs = false;
var held = null;
var askAgain;
function testingAll() {
  return allOutputs;
}
function ask() {
  const shown2 = setup.draft.filter((r) => r.on && (allOutputs || outputKey(r) === held));
  const outputs = shown2.map((r) => {
    const [, name, sub] = title(r);
    const connection = r.decklink !== void 0 ? `${sub} ${r.decklink.split(":").slice(1).join(" ")}` : sub;
    return { output: r, lines: [name, connection], flash: outputKey(r) === held };
  });
  post("/api/identify", { outputs }).catch(() => {
  });
}
function identify(all, hold) {
  allOutputs = all;
  held = hold;
  clearInterval(askAgain);
  if (all || hold !== null) askAgain = setInterval(ask, 600);
  ask();
  byId("testall").classList.toggle("on", all);
}
byId("testall").onclick = () => identify(!allOutputs, null);
for (const name of ["pointerup", "pointercancel", "blur"]) {
  window.addEventListener(name, () => {
    if (held !== null) identify(allOutputs, null);
  });
}

// src/ui/setup/me.ts
var SIZES = [
  [1920, 1080],
  [3840, 2160],
  [1280, 720],
  [1080, 1920]
];
function currentMes() {
  return info().mes.map((me) => {
    const configured = info().show?.mes.find((c) => c.name === me.name);
    return { was: me.name, name: me.name, width: me.size[0], height: me.size[1], keys: configured?.keys ?? null, fps: configured?.fps ?? null };
  });
}
function numberOf(input) {
  return input.value === "" ? null : Number(input.value);
}
function typedFps(input, before) {
  const typed = numberOf(input);
  return before !== null && typed === framesPerSecond(before) ? before : typed;
}
function openMeSettings(me) {
  if (setup.sending) return;
  const dialog2 = byId("me");
  const mes = currentMes();
  const index = me ? info().mes.indexOf(me) : -1;
  const now = me ? mes[index] : { was: null, name: `ME ${mes.length + 1}`, width: 1920, height: 1080, keys: null, fps: null };
  const removable = me !== null && mes.length > 1;
  function setSize(width, height) {
    inputs.width.value = String(width);
    inputs.height.value = String(height);
  }
  function save(ev) {
    ev.preventDefault();
    const edited = {
      was: now.was,
      name: inputs.name.value.trim(),
      width: numberOf(inputs.width),
      height: numberOf(inputs.height),
      keys: numberOf(inputs.keys),
      fps: typedFps(inputs.fps, now.fps)
    };
    sendMes(dialog2, error, me ? mes.map((m, k) => k === index ? edited : m) : [...mes, edited]);
  }
  function remove(ev) {
    const button = ev.currentTarget;
    if (button.textContent === "remove ME") button.textContent = `really remove ${me.name} and its outputs?`;
    else sendMes(dialog2, error, mes.filter((_, k) => k !== index));
  }
  const error = html2`<div class="err"></div>`;
  const form = html2`<form onsubmit=${save}>
    <h3>${me ? `Settings of ${me.name}` : "New ME"}</h3>
    <label>Name<input name="name" maxlength="24" value=${now.name}></label>
    <label>Width<input name="width" type="number" inputmode="decimal" value=${now.width ?? ""}></label>
    <label>Height<input name="height" type="number" inputmode="decimal" value=${now.height ?? ""}></label>
    <div class="sizes">${SIZES.map(([width, height]) => html2`<button type="button" onclick=${() => setSize(width, height)}>${width}×${height}</button>`)}</div>
    <label>Keys<input name="keys" type="number" inputmode="decimal" value=${now.keys ?? 2}></label>
    <label>Frames per second<input name="fps" type="number" inputmode="decimal" placeholder=${`show: ${setup.fps.applied}`} value=${now.fps === null ? "" : framesPerSecond(now.fps)}></label>
    <p>An ME whose settings change starts again: its outputs are black for a moment. Adding or removing an ME restarts
      the switcher: every output is black for some seconds. Program and preview come back, keys start off.</p>
    ${error}
    <div class="btns">
      ${removable ? html2`<button type="button" class="rmme" onclick=${remove}>remove ME</button>` : null}
      <button type="button" onclick=${() => dialog2.close()}>cancel</button>
      <button type="submit" class="go">save</button>
    </div>
  </form>`;
  const inputs = form.elements;
  dialog2.replaceChildren(form);
  dialog2.showModal();
}
async function sendMes(dialog2, error, mes) {
  const buttons = dialog2.querySelectorAll("button");
  const failed = (text) => {
    error.textContent = text;
    for (const button of buttons) button.disabled = false;
  };
  error.textContent = "";
  for (const button of buttons) button.disabled = true;
  try {
    const reply = await postJson("/api/mes", { mes });
    if (!reply.ok) return failed(reply.error ?? "");
    dialog2.close();
    waitForStart();
  } catch {
    failed("switcher not reachable");
  }
}
function waitForStart() {
  const run = info().run;
  const since = Date.now();
  const look = async () => {
    try {
      const now = await getJson("/api/outputs");
      if (now.run !== run) {
        setStatus("started again");
        load();
        return;
      }
    } catch {
    }
    byId("msg").textContent = Date.now() - since < 6e4 ? "the switcher starts again…" : "the switcher does not come back: look at the computer";
    setTimeout(look, 700);
  };
  look();
}

// src/ui/setup/decklink.ts
function connectors(spec) {
  switch (spec.signal) {
    case "fillkey":
      return html2`<div class="conn"><span class="fill">SDI A: FILL</span><span class="key">SDI B: KEY</span></div>`;
    case "key":
      return html2`<div class="conn"><span class="key">SDI: KEY (alpha)</span></div>`;
    case "internal":
      return html2`<div class="conn"><span class="fill">SDI: KEYED OVER INPUT</span></div>`;
    default:
      return html2`<div class="conn"><span class="fill">SDI: FILL</span></div>`;
  }
}
function deckLinkNotes(r, spec) {
  const notes = [];
  const keySignal = spec.signal === "fillkey" || spec.signal === "key" || spec.signal === "internal";
  if (keySignal && (r.feed === "program" || r.feed === "clean")) {
    notes.push(html2`<div class="note">a key signal carries the feed's alpha: with program / clean that is solid where the background is</div>`);
  }
  if (spec.signal === "fill" && (/^key\d+$/.test(r.feed) || r.feed === "keys")) {
    notes.push(html2`<div class="note">a key feed as fill only: the keys show on black (use Fill + Key for a keyer)</div>`);
  }
  const rate = modeFps(spec.mode);
  const showRate = ownFps(r.me) ?? setup.fps.draft;
  if (rate !== null && rate !== showRate) notes.push(html2`<div class="note">runs at ${rate} fps, and ${r.me} with it; the show is at ${showRate}</div>`);
  const me = info().mes.find((m) => m.name === r.me);
  if (me && !spec.mode.startsWith(String(me.size[1]))) {
    notes.push(html2`<div class="err">the mode may not fit: ${r.me} is ${me.size[0]}×${me.size[1]}</div>`);
  }
  return notes;
}
function deckLinkMenus(i, spec) {
  const device = info().devices.find((d) => d.id === spec.dev);
  const modes = device?.modes?.length ? device.modes : [spec.mode];
  const setMode = (ev) => edit(() => setup.draft[i].decklink = deckLinkSpec({ ...spec, mode: ev.target.value }));
  const setSignal = (ev) => edit(() => setup.draft[i].decklink = deckLinkSpec({ ...spec, signal: ev.target.value }));
  return [
    html2`<select onchange=${setMode}>${modes.map((m) => html2`<option value=${m} selected=${m === spec.mode}>${m}</option>`)}</select>`,
    html2`<select onchange=${setSignal}>
      ${Object.entries(SIGNALS).map(([signal, label]) => html2`<option value=${signal} selected=${signal === spec.signal}>${label}</option>`)}
    </select>`
  ];
}

// src/ui/setup/trim.ts
var trimDragged = null;
var trimSentAt = 0;
var trimTimer;
async function sendTrim() {
  trimSentAt = Date.now();
  try {
    const answer = await postJson("/api/outputs", { routes: setup.applied.map((a) => ({ ...a })), trim: true });
    byId("msg").textContent = answer.ok ? "" : "brightness not applied: " + answer.error;
  } catch {
    byId("msg").textContent = "switcher not reachable";
  }
}
function setTrim(output, i, trim) {
  if (trimDragged !== outputKey(output)) {
    trimDragged = outputKey(output);
    setup.undo.push({ routes: copyRoutes(setup.applied), what: `${title(output)[1]}: brightness` });
    byId("undo").disabled = false;
  }
  setup.draft[i].trim = trim;
  const applied = setup.applied.find((x) => outputKey(x) === outputKey(output));
  if (applied) applied.trim = trim;
  clearTimeout(trimTimer);
  const wait = 150 - (Date.now() - trimSentAt);
  if (wait <= 0) sendTrim();
  else trimTimer = setTimeout(sendTrim, wait);
}
function brightnessControl(output, i) {
  const trim = output.trim ?? 1;
  const shown2 = (brightness) => `${Math.round(brightness * 100)}%`;
  const drag = (ev) => {
    const slider = ev.currentTarget;
    const brightness = Number(slider.value);
    slider.nextElementSibling.textContent = shown2(brightness);
    slider.parentElement.classList.toggle("low", brightness < 0.995);
    setTrim(output, i, brightness);
  };
  const release = () => {
    clearTimeout(trimTimer);
    trimDragged = null;
    sendTrim();
  };
  return html2`<label class=${classes("trim", trim < 0.995 && "low")}>brightness<input type="range" min="0" max="1" step="0.01"
    value=${trim} oninput=${drag} onchange=${release}><b>${shown2(trim)}</b></label>`;
}

// src/ui/setup/cards.ts
var notOnTheCard = (ev) => ev.stopPropagation();
function edit(change) {
  change();
  render();
}
async function retryNow(button) {
  button.disabled = true;
  byId("msg").textContent = "trying…";
  try {
    const answer = await postJson("/api/outputs", { retry: true });
    if (!answer.ok) byId("msg").textContent = "not tried: " + answer.error;
    setTimeout(() => {
      button.disabled = false;
      refreshDown();
    }, 1500);
  } catch {
    button.disabled = false;
    byId("msg").textContent = "switcher not reachable";
  }
}
function displayMenu(r, i) {
  const displays = info().displays ?? [];
  const free = (k) => !setup.draft.some((x) => x !== r && x.window && x.on && x.display === k);
  const unknown = r.display === null || r.display === void 0 || !displays[r.display];
  const setDisplay = (ev) => {
    const value = ev.target.value;
    edit(() => {
      if (value !== "") setup.draft[i].display = Number(value);
    });
  };
  return html2`<select onchange=${setDisplay}>
    ${unknown ? html2`<option value="" selected>${displayName(r.display)}</option>` : null}
    ${displays.map((name, k) => free(k) ? html2`<option value=${k} selected=${r.display === k}>${name}</option>` : null)}
  </select>`;
}
function outputCard(output, i) {
  const [icon, name, sub] = title(output);
  const selected = setup.selected === i;
  const was = setup.applied.find((a) => outputKey(a) === outputKey(output));
  const changed = !was || !sameRoute(was, output);
  const down = downOf(output);
  const spec = output.decklink !== void 0 ? parseDeckLink(output.decklink) : null;
  const switchable = !output.window || info().windows;
  const settings = [...spec ? deckLinkMenus(i, spec) : [], ...output.window && info().displays?.length ? [displayMenu(output, i)] : []];
  function toggleRouting() {
    edit(() => selectOutput(selected ? null : i));
  }
  function routeButton(ev) {
    ev.stopPropagation();
    toggleRouting();
  }
  function remove(ev) {
    ev.stopPropagation();
    edit(() => {
      setup.draft.splice(i, 1);
      selectOutput(null);
    });
  }
  function switchOnOff(ev) {
    ev.stopPropagation();
    edit(() => {
      setup.draft[i].on = !output.on;
      selectOutput(null);
    });
  }
  function holdIdentify(ev) {
    ev.preventDefault();
    identify(testingAll(), outputKey(output));
  }
  function setFtb(ev) {
    edit(() => setup.draft[i].ftb = ev.target.checked);
  }
  function retry(ev) {
    ev.stopPropagation();
    retryNow(ev.currentTarget);
  }
  return html2`<div class=${classes("out", selected && "sel", !output.on && "off", changed && "changed", down && "down")}
      style=${{ "--mec": meColor(output.me) }} data-i=${i} onclick=${toggleRouting}>
    <div class="row">
      <div class="icon">${icon}</div>
      <div class="title">${name}<small>${sub}</small></div>
      <span class="src"><span class="dot"></span>${output.me} · ${feedLabel(output.feed)}${output.ftb ? "" : " · no FTB"}</span>
      <button class="route" onclick=${routeButton}>${selected ? "tap a feed…" : "route"}</button>
      <button class="id" title="hold: this output flashes a test image with its name, connection, size and frame rate"
        disabled=${!output.on || !!down} onpointerdown=${holdIdentify} onclick=${notOnTheCard} oncontextmenu=${(ev) => ev.preventDefault()}>IDENTIFY</button>
      <button class="rm" onclick=${remove}>✕ remove</button>
      ${switchable ? html2`<button class=${classes("sw", output.on && "on")} title=${output.on ? "switch it off; its settings stay" : "switch it on"} onclick=${switchOnOff}>${output.on ? "ON" : "OFF"}</button>` : null}
    </div>
    ${down ? html2`<div class="downbox">
          <span>OUTPUT DOWN: ${down} · tried again every few seconds</span>
          <button title="an ME's DeckLink outputs restart together: black for about a second" onclick=${retry}>try now</button>
        </div>` : null}
    ${settings.length ? html2`<div class="ctl" onclick=${notOnTheCard}>${settings}</div>` : null}
    <div class="ctl both" onclick=${notOnTheCard}>
      <label><input type="checkbox" checked=${output.ftb} onchange=${setFtb}>fades with FTB</label>
      ${brightnessControl(output, i)}
    </div>
    ${spec ? connectors(spec) : null}
    ${spec ? deckLinkNotes(output, spec) : null}
  </div>`;
}
function feedButton(me, feed) {
  const used = setup.draft.some((r) => r.on && r.me === me.name && r.feed === feed.id);
  const routeHere = () => {
    if (setup.selected === null) {
      byId("msg").textContent = "first tap an output (or its “route” button), then the feed";
      return;
    }
    const r = setup.draft[setup.selected];
    const hasWindowAlready = setup.draft.some((x) => x.window && x.me === me.name);
    if (r.window && r.me !== me.name && hasWindowAlready) {
      byId("msg").textContent = `${me.name} has an HDMI output already (one per ME)`;
      return;
    }
    edit(() => {
      r.me = me.name;
      r.feed = feed.id;
      selectOutput(null);
    });
  };
  return html2`<button class=${classes("feed", used && "used", setup.selected !== null && "target")} data-me=${me.name} data-feed=${feed.id} onclick=${routeHere}>
    <div><b>${feed.label}</b><br><small>${feed.desc}</small></div>
    <div class=${classes("pic", !feed.pic.includes("bg") && "checker")}>${feed.pic.map((layer) => html2`<i class=${layer}></i>`)}</div>
  </button>`;
}
function meCard(me) {
  return html2`<div class="me" style=${{ "--mec": meColor(me.name) }}>
    <div class="head">
      <div><span class="name">${me.name}</span><span class="meta">${me.size[0]}×${me.size[1]}</span></div>
      ${info().show ? html2`<button onclick=${() => openMeSettings(me)}>settings</button>` : null}
    </div>
    <div class="feeds">${feedsOf(me.keys ?? 2).map((feed) => feedButton(me, feed))}</div>
  </div>`;
}

// src/ui/setup/wizard.ts
var simulate = new URLSearchParams(location.search).has("simulate");
var lookAgain;
var shown = "";
var dialog = () => byId("setup");
async function askWizard(request) {
  try {
    const state = request ? await postJson("/api/setup", request) : await getJson("/api/setup");
    renderWizard(state);
    return state;
  } catch {
    byId("msg").textContent = "switcher not reachable";
    return void 0;
  }
}
function openWizard() {
  const cards = setup.applied.filter((r) => r.decklink !== void 0);
  const offAir = cards.length > 0 && !simulate;
  const offAirList = cards.map((r) => `${title(r)[1]} (${r.me})`).join(", ");
  shown = "";
  async function start() {
    const state = await askWizard({ start: true, simulate });
    if (state && !state.error) showWizard();
  }
  dialog().replaceChildren(fragment`
    <h3>DeckLink setup</h3>
    <p>Every connector of the card shows a test picture with its name. You say what each monitor shows, then choose the format and what should come out.</p>
    ${simulate ? html2`<p class="warn">A simulated card: nothing of the show changes.</p>` : null}
    ${offAir ? html2`<p class="warn">Off air until it ends: ${offAirList}. If you cancel, they come back as they are now.</p>` : null}
    <div class="btns">
      <button onclick=${() => dialog().close()}>cancel</button>
      <button class="go" onclick=${start}>${offAir ? "take them off air and start" : "start"}</button>
    </div>`);
  dialog().showModal();
}
function showWizard() {
  if (!dialog().open) dialog().showModal();
  if (!lookAgain) lookAgain = setInterval(() => askWizard(), 500);
  askWizard();
}
function closeWizard() {
  clearInterval(lookAgain);
  lookAgain = void 0;
  shown = "";
  dialog().close();
  load();
}
dialog().addEventListener("cancel", (ev) => {
  if (lookAgain) ev.preventDefault();
});
function cancelWizard(ev) {
  ev.currentTarget.disabled = true;
  askWizard({ cancel: true });
}
function cardPicture(picture) {
  const plug = (label, below, cls) => html2`<div class=${cls}><i class="plug" style="display: block;"></i><b>${label}</b><span>${below}</span></div>`;
  return html2`<div class="card">
    ${picture.labels.map((label, k) => plug(label, picture.below[k] || "", picture.current === k ? "now" : null))}
    ${picture.clock ? plug("clock", "", "clock") : null}
  </div>`;
}
function renderWizard(state) {
  if (!dialog().open) return;
  if (state.error) {
    dialog().append(html2`<p class="warn">${state.error}</p>`);
    return;
  }
  const key = JSON.stringify([state.running, state.question ? state.n : null, state.ended]);
  if (key === shown) return;
  shown = key;
  const question = state.question;
  const answer = (given) => {
    for (const button of dialog().querySelectorAll("button")) button.disabled = true;
    askWizard({ n: state.n, answer: given });
  };
  if (!state.running) renderEnd(!!state.ended?.ok, state.ended?.text ?? "");
  else if (!question)
    dialog().replaceChildren(fragment`<h3>One moment…</h3><div class="btns"><button onclick=${cancelWizard}>cancel</button></div>`);
  else if ("result" in question) renderResult(question.result, answer);
  else renderQuestion(question, answer);
}
function renderEnd(ok, text) {
  dialog().replaceChildren(fragment`
    <h3>${ok ? "Done" : "DeckLink setup ended"}</h3>
    <p class=${ok ? null : "warn"}>${text}</p>
    <div class="btns"><button onclick=${closeWizard}>close</button></div>`);
}
function renderQuestion(question, answer) {
  const choice = (item, k) => {
    const why = item.disabled ?? (item.hint || null);
    return html2`<button class=${k === question.initial ? "likely" : null} disabled=${!!item.disabled} onclick=${() => answer({ pick: k })}>
      ${item.label}${why ? html2`<small>${why}</small>` : null}
    </button>`;
  };
  dialog().replaceChildren(fragment`
    <div class="step">${question.step}</div>
    ${question.text.filter(Boolean).map((text) => html2`<p>${text}</p>`)}
    ${question.notes.map((text) => html2`<p class="warn">${text}</p>`)}
    ${question.pic ? cardPicture(question.pic) : null}
    <h3>${question.prompt}</h3>
    <div class="choices">${question.items.map(choice)}</div>
    <div class="btns">
      ${question.arrows ? html2`<button onclick=${() => answer({ go: "left" })}>← connector</button>` : null}
      ${question.arrows ? html2`<button onclick=${() => answer({ go: "right" })}>connector →</button>` : null}
      <button onclick=${cancelWizard}>cancel</button>
    </div>`);
  const choices = dialog().querySelector(".choices");
  const likely = choices.children[question.initial];
  if (likely) choices.scrollTop = likely.offsetTop - choices.offsetTop - 60;
}
function renderResult(result, answer) {
  let me = info().mes[0];
  let feed = result.goal === "fill" ? "program" : "keys";
  function chooseMe(ev) {
    me = info().mes.find((m) => m.name === ev.target.value);
    draw();
  }
  function chooseFeed(ev) {
    feed = ev.target.value;
  }
  function finish() {
    answer({ me: me.name, feed });
  }
  function draw() {
    const feeds = feedsOf(me.keys ?? 2);
    if (!feeds.some((f) => f.id === feed)) feed = feeds[0].id;
    const fits = new RegExp(`^${me.size[1]}[pi]`).test(result.mode);
    morphChildren(dialog(), fragment`
      <div class="step">Your cables</div>
      <h3>${result.mode}</h3>
      ${cardPicture(result.cables)}
      ${result.lines.map((line) => html2`<p>${line}</p>`)}
      ${result.checked ? null : html2`<p class="warn">The connectors are the expected ones, not checked with the test picture.</p>`}
      ${result.goal !== "fill" ? html2`<p>Set the keyer or mixer to premultiplied (“shaped”) fill.</p>` : null}
      <div class="where">The new outputs show
        <select onchange=${chooseMe}>${info().mes.map((m) => html2`<option value=${m.name} selected=${m === me}>${m.name}</option>`)}</select>
        <select onchange=${chooseFeed}>${feeds.map((f) => html2`<option value=${f.id} selected=${f.id === feed}>${f.label}: ${f.desc}</option>`)}</select>
      </div>
      <p class="warn">${fits ? "" : `${me.name} is ${me.size[0]}×${me.size[1]}: ${result.mode} may not fit`}</p>
      ${result.replaces.length && !result.simulated ? html2`<p class="warn">Goes from the show: ${result.replaces.join(", ")}</p>` : null}
      <div class="btns">
        <button onclick=${cancelWizard}>cancel</button>
        <button class="go" onclick=${finish}>${result.simulated ? "finish" : "put on air"}</button>
      </div>`);
  }
  draw();
}

// src/ui/setup/add.ts
function newOutput(sink, me) {
  edit(() => {
    setup.draft.push({ ...sink, me, feed: "program", ftb: true, on: true });
    selectOutput(setup.draft.length - 1);
  });
}
function freeSyphonName() {
  let name = "Laterna";
  for (let k = 2; setup.draft.some((r) => r.syphon === name); k++) name = `Laterna ${k}`;
  return name;
}
function addButtons() {
  const firstMe = info().mes[0]?.name;
  const usedDevices = new Set(setup.draft.filter((r) => r.decklink !== void 0).map((r) => parseDeckLink(r.decklink).dev));
  const addDeckLink = (d) => {
    const mode = d.modes.find((m) => m === "1080p50") ?? d.modes[0] ?? "1080p50";
    newOutput({ decklink: `${d.id}:${mode}:fill` }, firstMe);
  };
  const buttons = info().devices.filter((d) => !usedDevices.has(d.id)).map((d) => html2`<button onclick=${() => addDeckLink(d)}>+ DeckLink ${d.id}: ${d.name}</button>`);
  const meWithoutWindow = info().mes.find((m) => !setup.draft.some((r) => r.window && r.me === m.name))?.name;
  if (info().windows && meWithoutWindow !== void 0) {
    (info().displays ?? []).forEach((name, k) => {
      if (setup.draft.some((r) => r.window && r.on && r.display === k)) return;
      buttons.push(html2`<button onclick=${() => newOutput({ window: true, display: k }, meWithoutWindow)}>+ HDMI: ${name}</button>`);
    });
  }
  if (info().syphon) buttons.push(html2`<button onclick=${() => newOutput({ syphon: freeSyphonName() }, firstMe)}>+ Syphon</button>`);
  if (info().setup) {
    buttons.push(html2`<button title="step by step: which connector is which, format, fill + key" onclick=${openWizard}>DeckLink setup…</button>`);
  }
  if (!info().devices.length) buttons.push(html2`<span class="note">no DeckLink devices found (driver installed? card connected?)</span>`);
  return buttons;
}

// src/ui/setup/board.ts
var FRAME_RATES = [23.98, 24, 25, 29.97, 30, 50, 59.94, 60];
function frameRateOptions() {
  const now = setup.fps.draft;
  const rates = FRAME_RATES.includes(now) ? [...FRAME_RATES] : [...FRAME_RATES, now];
  rates.sort((a, b) => a - b);
  return rates.map((f) => html2`<option value=${f} selected=${f === now}>${f} fps</option>`);
}
function wire(feed, output, route, old, board) {
  const from = feed.getBoundingClientRect();
  const to = output.getBoundingClientRect();
  const color = old ? "#777" : getComputedStyle(output).getPropertyValue("--mec");
  const x1 = from.right - board.left;
  const y1 = from.top + from.height / 2 - board.top;
  const x2 = to.left - board.left;
  const y2 = to.top + 24 - board.top;
  const dx = Math.max(40, (x2 - x1) / 2);
  const selected = setup.selected === Number(output.dataset.i);
  const width = old ? "2" : selected ? "4" : "2.5";
  const dashes = old ? "3 5" : route.ftb ? null : "6 5";
  const curve = svg2`<path d=${`M${x1},${y1} C${x1 + dx},${y1} ${x2 - dx},${y2} ${x2},${y2}`} fill="none" stroke=${color}
    stroke-width=${width} opacity=${old ? "0.6" : null} stroke-dasharray=${dashes} />`;
  const dot = svg2`<circle cx=${x2} cy=${y2} r="4" fill=${color} />`;
  return [curve, dot];
}
function drawWires() {
  const board = byId("board").getBoundingClientRect();
  const wires = [];
  for (const output of document.querySelectorAll(".out")) {
    const route = setup.draft[Number(output.dataset.i)];
    const was = oldWire(route);
    if (was) wires.unshift([output, was, true]);
    if (route.on) wires.push([output, route, false]);
  }
  const drawn = [];
  for (const [output, route, old] of wires) {
    const feed = document.querySelector(`.feed[data-me="${CSS.escape(route.me)}"][data-feed="${route.feed}"]`);
    if (feed) drawn.push(...wire(feed, output, route, old, board));
  }
  byId("wires").replaceChildren(...drawn);
}
function message() {
  const said = takeStatus();
  if (setup.selected !== null) return `now tap the feed for ${title(setup.draft[setup.selected])[1]}`;
  if (said) return said;
  const last = setup.undo.at(-1);
  if (last) return last.what;
  if (info().saves) return "every change is live at once and saved in show.json";
  return "every change is live at once (no show.json: until the switcher quits)";
}
function render() {
  if (!setup.info) return;
  morphChildren(byId("fps"), frameRateOptions());
  const addMe = info().show ? html2`<button id="addme" onclick=${() => openMeSettings(null)}>+ ME</button>` : null;
  morphChildren(byId("mes"), [...info().mes.map(meCard), ...addMe ? [addMe] : []]);
  morphChildren(byId("outs"), outputOrder().map((i) => outputCard(setup.draft[i], i)));
  morphChildren(byId("add"), addButtons());
  if (!setup.sending && changes().length) send();
  const undo = byId("undo");
  undo.disabled = setup.undo.length === 0;
  undo.textContent = setup.undo.length > 1 ? `undo (${setup.undo.length})` : "undo";
  byId("msg").textContent = message();
  requestAnimationFrame(drawWires);
}
function outputOrder() {
  const draft = setup.draft;
  const windowFirst = (a, b) => (draft[b].window ? 1 : 0) - (draft[a].window ? 1 : 0) || a - b;
  return draft.map((_, i) => i).sort(windowFirst);
}

// src/ui/setup/state.ts
var setup = {
  /** what the switcher said last (GET /api/outputs); null until it answered */
  info: null,
  /** the routing in effect */
  applied: [],
  /** the routing as edited (it goes to the show at once) */
  draft: [],
  /** the show's frame rate, applied and edited */
  fps: { applied: 0, draft: 0 },
  /** the output being routed (an index into draft): the next feed tapped goes to it */
  selected: null,
  /** the routings before the last changes, the last one last */
  undo: [],
  /** a change is on its way to the show */
  sending: false
};
var undoing = null;
var sends = 0;
var status = "";
function info() {
  if (!setup.info) throw new Error("the outputs are not loaded yet");
  return setup.info;
}
function selectOutput(index) {
  setup.selected = index;
}
function setStatus(text) {
  status = text;
}
function takeStatus() {
  const said = status;
  status = "";
  return said;
}
function meColor(name) {
  const index = Math.max(0, info().mes.findIndex((m) => m.name === name));
  return `var(--me${index % 4})`;
}
function windowRoute(me) {
  const window2 = info().windows?.[me];
  return { window: true, me, feed: "program", ftb: true, on: window2?.open ?? false, display: window2?.display ?? null };
}
function withWindows(routes) {
  const windows = info().windows ?? {};
  const routed = routes.map((r) => {
    if (!r.window) return { ...r, on: r.on !== false };
    return { ...r, on: !!windows[r.me]?.open, display: windows[r.me]?.display ?? null };
  });
  for (const m of info().mes) {
    const hasRoute = routed.some((r) => r.window && r.me === m.name);
    if (windows[m.name]?.has && !hasRoute) routed.push(windowRoute(m.name));
  }
  return routed;
}
function downOf(r) {
  return (info().down ?? []).find((d) => outputKey(d.output) === outputKey(r))?.error;
}
async function refreshDown(force = false) {
  if (!setup.info || setup.sending) return;
  const sendsBefore = sends;
  let now;
  try {
    now = await getJson("/api/outputs");
  } catch {
    return;
  }
  if (setup.sending || sends !== sendsBefore) return;
  const known = info();
  const downChanged = JSON.stringify(now.down) !== JSON.stringify(known.down);
  known.down = now.down;
  known.windows = now.windows;
  known.displays = now.displays;
  if (takeWindowsOpenedAtTheComputer(now)) force = true;
  if (now.setup?.running && !byId("setup").open) showWizard();
  if (downChanged || force) render();
}
function takeWindowsOpenedAtTheComputer(now) {
  let changed = false;
  for (const m of info().mes) {
    const opened = now.windows?.[m.name]?.open && !setup.applied.some((r) => r.window && r.me === m.name);
    if (!opened) continue;
    setup.applied.push(windowRoute(m.name));
    if (!setup.draft.some((r) => r.window && r.me === m.name)) setup.draft.push(windowRoute(m.name));
    changed = true;
  }
  for (const applied of setup.applied.filter((r) => r.window)) {
    const isOpen = now.windows?.[applied.me]?.open ?? false;
    if (applied.on === isOpen) continue;
    const edited = setup.draft.find((r) => outputKey(r) === outputKey(applied));
    if (edited && edited.on === applied.on) edited.on = isOpen;
    applied.on = isOpen;
    changed = true;
  }
  return changed;
}
async function load() {
  let loaded;
  try {
    loaded = await getJson("/api/outputs");
  } catch {
    byId("msg").textContent = "switcher not reachable";
    return;
  }
  setup.info = loaded;
  setup.applied = withWindows(loaded.routes);
  setup.draft = copyRoutes(setup.applied);
  setup.fps = { applied: loaded.fps, draft: loaded.fps };
  setup.undo = [];
  setup.selected = null;
  render();
  if (loaded.setup?.running) showWizard();
}
function setFps(fps2) {
  setup.fps.draft = fps2;
  for (const r of setup.draft) {
    if (r.decklink === void 0 || ownFps(r.me)) continue;
    const spec = parseDeckLink(r.decklink);
    const size = spec.mode.match(/^(\d+p)[\d.]+$/)?.[1];
    const modes = info().devices.find((d) => d.id === spec.dev)?.modes;
    const mode = size && modes?.find((m) => m === size + fps2);
    if (mode) r.decklink = deckLinkSpec({ ...spec, mode });
  }
  setup.selected = null;
  render();
}
function ownFps(me) {
  const fps2 = info().show?.mes.find((m) => m.name === me)?.fps;
  return fps2 === null || fps2 === void 0 ? null : framesPerSecond(fps2);
}
function oldWire(r) {
  const was = setup.undo.at(-1)?.routes.find((a) => outputKey(a) === outputKey(r));
  const elsewhere = was && (!r.on || was.me !== r.me || was.feed !== r.feed);
  return was?.on && elsewhere ? was : null;
}
function undoLast() {
  const step = setup.undo.pop();
  if (!step) return;
  setup.draft = copyRoutes(step.routes);
  if (step.fps !== void 0) setup.fps.draft = step.fps;
  setup.selected = null;
  undoing = step.what;
  render();
}
async function send() {
  const before = setup.applied;
  const fpsBefore = setup.fps.applied;
  const routes = copyRoutes(setup.draft);
  const fps2 = setup.fps.draft;
  const what = changes().map((c) => c.text).join(" · ");
  const undone = undoing;
  undoing = null;
  setup.sending = true;
  try {
    const answer = await postJson("/api/outputs", { routes, ...fps2 !== fpsBefore ? { fps: fps2 } : {} });
    if (!answer.ok && !answer.partly) throw answer.error;
    setup.applied = routes;
    setup.fps.applied = fps2;
    if (undone === null) {
      setup.undo.push({ routes: before, fps: fpsBefore, what });
      setup.undo.splice(0, setup.undo.length - 50);
    }
    status = (undone !== null ? "undone: " + undone : what) + (answer.ok ? "" : " · in part: " + answer.error);
  } catch (error) {
    setup.draft = copyRoutes(before);
    setup.fps.draft = fpsBefore;
    setup.selected = null;
    status = "not changed: " + (typeof error === "string" ? error : "switcher not reachable");
  }
  setup.sending = false;
  sends++;
  render();
}

// src/ui/setup/main.ts
var fps = byId("fps");
fps.onchange = () => setFps(Number(fps.value));
byId("undo").onclick = undoLast;
setInterval(() => refreshDown(), 2e3);
window.addEventListener("resize", () => requestAnimationFrame(drawWires));
load();
