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
function hypertext(render2, postprocess) {
  return ({ raw: strings }, ...values) => {
    let state2 = STATE_DATA;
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
        switch (state2) {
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
            state2 = STATE_BEFORE_ATTRIBUTE_NAME;
            break;
          }
          case STATE_BEFORE_ATTRIBUTE_VALUE: {
            state2 = STATE_ATTRIBUTE_VALUE_UNQUOTED;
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
            throw new Error(`cannot interpolate in state ${state2}`);
        }
      }
      for (let i = 0, n = input.length; i < n; ++i) {
        const code = input.charCodeAt(i);
        switch (state2) {
          case STATE_DATA: {
            if (code === CODE_LT) {
              state2 = STATE_TAG_OPEN;
            }
            break;
          }
          case STATE_TAG_OPEN: {
            if (code === CODE_BANG) {
              state2 = STATE_MARKUP_DECLARATION_OPEN;
            } else if (code === CODE_SLASH) {
              state2 = STATE_END_TAG_OPEN;
            } else if (isAsciiAlphaCode(code)) {
              tagNameStart = i, tagName = void 0;
              state2 = STATE_TAG_NAME, --i;
            } else if (code === CODE_QUESTION) {
              state2 = STATE_BOGUS_COMMENT, --i;
            } else {
              state2 = STATE_DATA, --i;
            }
            break;
          }
          case STATE_END_TAG_OPEN: {
            if (isAsciiAlphaCode(code)) {
              state2 = STATE_TAG_NAME, --i;
            } else if (code === CODE_GT) {
              state2 = STATE_DATA;
            } else {
              state2 = STATE_BOGUS_COMMENT, --i;
            }
            break;
          }
          case STATE_TAG_NAME: {
            if (isSpaceCode(code)) {
              state2 = STATE_BEFORE_ATTRIBUTE_NAME;
              tagName = lower(input, tagNameStart, i);
            } else if (code === CODE_SLASH) {
              state2 = STATE_SELF_CLOSING_START_TAG;
            } else if (code === CODE_GT) {
              tagName = lower(input, tagNameStart, i);
              state2 = isRawText(tagName) ? STATE_RAWTEXT : STATE_DATA;
            }
            break;
          }
          case STATE_BEFORE_ATTRIBUTE_NAME: {
            if (isSpaceCode(code)) {
            } else if (code === CODE_SLASH || code === CODE_GT) {
              state2 = STATE_AFTER_ATTRIBUTE_NAME, --i;
            } else if (code === CODE_EQ) {
              state2 = STATE_ATTRIBUTE_NAME;
              attributeNameStart = i + 1, attributeNameEnd = void 0;
            } else {
              state2 = STATE_ATTRIBUTE_NAME, --i;
              attributeNameStart = i + 1, attributeNameEnd = void 0;
            }
            break;
          }
          case STATE_ATTRIBUTE_NAME: {
            if (isSpaceCode(code) || code === CODE_SLASH || code === CODE_GT) {
              state2 = STATE_AFTER_ATTRIBUTE_NAME, --i;
              attributeNameEnd = i;
            } else if (code === CODE_EQ) {
              state2 = STATE_BEFORE_ATTRIBUTE_VALUE;
              attributeNameEnd = i;
            }
            break;
          }
          case STATE_AFTER_ATTRIBUTE_NAME: {
            if (isSpaceCode(code)) {
            } else if (code === CODE_SLASH) {
              state2 = STATE_SELF_CLOSING_START_TAG;
            } else if (code === CODE_EQ) {
              state2 = STATE_BEFORE_ATTRIBUTE_VALUE;
            } else if (code === CODE_GT) {
              state2 = isRawText(tagName) ? STATE_RAWTEXT : STATE_DATA;
            } else {
              state2 = STATE_ATTRIBUTE_NAME, --i;
              attributeNameStart = i + 1, attributeNameEnd = void 0;
            }
            break;
          }
          case STATE_BEFORE_ATTRIBUTE_VALUE: {
            if (isSpaceCode(code)) {
            } else if (code === CODE_DQUOTE) {
              state2 = STATE_ATTRIBUTE_VALUE_DOUBLE_QUOTED;
            } else if (code === CODE_SQUOTE) {
              state2 = STATE_ATTRIBUTE_VALUE_SINGLE_QUOTED;
            } else if (code === CODE_GT) {
              state2 = isRawText(tagName) ? STATE_RAWTEXT : STATE_DATA;
            } else {
              state2 = STATE_ATTRIBUTE_VALUE_UNQUOTED, --i;
            }
            break;
          }
          case STATE_ATTRIBUTE_VALUE_DOUBLE_QUOTED: {
            if (code === CODE_DQUOTE) {
              state2 = STATE_AFTER_ATTRIBUTE_VALUE_QUOTED;
            }
            break;
          }
          case STATE_ATTRIBUTE_VALUE_SINGLE_QUOTED: {
            if (code === CODE_SQUOTE) {
              state2 = STATE_AFTER_ATTRIBUTE_VALUE_QUOTED;
            }
            break;
          }
          case STATE_ATTRIBUTE_VALUE_UNQUOTED: {
            if (isSpaceCode(code)) {
              state2 = STATE_BEFORE_ATTRIBUTE_NAME;
            } else if (code === CODE_GT) {
              state2 = isRawText(tagName) ? STATE_RAWTEXT : STATE_DATA;
            }
            break;
          }
          case STATE_AFTER_ATTRIBUTE_VALUE_QUOTED: {
            if (isSpaceCode(code)) {
              state2 = STATE_BEFORE_ATTRIBUTE_NAME;
            } else if (code === CODE_SLASH) {
              state2 = STATE_SELF_CLOSING_START_TAG;
            } else if (code === CODE_GT) {
              state2 = isRawText(tagName) ? STATE_RAWTEXT : STATE_DATA;
            } else {
              state2 = STATE_BEFORE_ATTRIBUTE_NAME, --i;
            }
            break;
          }
          case STATE_SELF_CLOSING_START_TAG: {
            if (code === CODE_GT) {
              state2 = STATE_DATA;
            } else {
              state2 = STATE_BEFORE_ATTRIBUTE_NAME, --i;
            }
            break;
          }
          case STATE_BOGUS_COMMENT: {
            if (code === CODE_GT) {
              state2 = STATE_DATA;
            }
            break;
          }
          case STATE_COMMENT_START: {
            if (code === CODE_DASH) {
              state2 = STATE_COMMENT_START_DASH;
            } else if (code === CODE_GT) {
              state2 = STATE_DATA;
            } else {
              state2 = STATE_COMMENT, --i;
            }
            break;
          }
          case STATE_COMMENT_START_DASH: {
            if (code === CODE_DASH) {
              state2 = STATE_COMMENT_END;
            } else if (code === CODE_GT) {
              state2 = STATE_DATA;
            } else {
              state2 = STATE_COMMENT, --i;
            }
            break;
          }
          case STATE_COMMENT: {
            if (code === CODE_LT) {
              state2 = STATE_COMMENT_LESS_THAN_SIGN;
            } else if (code === CODE_DASH) {
              state2 = STATE_COMMENT_END_DASH;
            }
            break;
          }
          case STATE_COMMENT_LESS_THAN_SIGN: {
            if (code === CODE_BANG) {
              state2 = STATE_COMMENT_LESS_THAN_SIGN_BANG;
            } else if (code !== CODE_LT) {
              state2 = STATE_COMMENT, --i;
            }
            break;
          }
          case STATE_COMMENT_LESS_THAN_SIGN_BANG: {
            if (code === CODE_DASH) {
              state2 = STATE_COMMENT_LESS_THAN_SIGN_BANG_DASH;
            } else {
              state2 = STATE_COMMENT, --i;
            }
            break;
          }
          case STATE_COMMENT_LESS_THAN_SIGN_BANG_DASH: {
            if (code === CODE_DASH) {
              state2 = STATE_COMMENT_LESS_THAN_SIGN_BANG_DASH_DASH;
            } else {
              state2 = STATE_COMMENT_END, --i;
            }
            break;
          }
          case STATE_COMMENT_LESS_THAN_SIGN_BANG_DASH_DASH: {
            state2 = STATE_COMMENT_END, --i;
            break;
          }
          case STATE_COMMENT_END_DASH: {
            if (code === CODE_DASH) {
              state2 = STATE_COMMENT_END;
            } else {
              state2 = STATE_COMMENT, --i;
            }
            break;
          }
          case STATE_COMMENT_END: {
            if (code === CODE_GT) {
              state2 = STATE_DATA;
            } else if (code === CODE_BANG) {
              state2 = STATE_COMMENT_END_BANG;
            } else if (code !== CODE_DASH) {
              state2 = STATE_COMMENT, --i;
            }
            break;
          }
          case STATE_COMMENT_END_BANG: {
            if (code === CODE_DASH) {
              state2 = STATE_COMMENT_END_DASH;
            } else if (code === CODE_GT) {
              state2 = STATE_DATA;
            } else {
              state2 = STATE_COMMENT, --i;
            }
            break;
          }
          case STATE_MARKUP_DECLARATION_OPEN: {
            if (code === CODE_DASH && input.charCodeAt(i + 1) === CODE_DASH) {
              state2 = STATE_COMMENT_START, ++i;
            } else {
              state2 = STATE_BOGUS_COMMENT, --i;
            }
            break;
          }
          case STATE_RAWTEXT: {
            if (code === CODE_LT) {
              state2 = STATE_RAWTEXT_LESS_THAN_SIGN;
            }
            break;
          }
          case STATE_RAWTEXT_LESS_THAN_SIGN: {
            if (code === CODE_SLASH) {
              state2 = STATE_RAWTEXT_END_TAG_OPEN;
            } else {
              state2 = STATE_RAWTEXT, --i;
            }
            break;
          }
          case STATE_RAWTEXT_END_TAG_OPEN: {
            if (isAsciiAlphaCode(code)) {
              tagNameStart = i;
              state2 = STATE_RAWTEXT_END_TAG_NAME, --i;
            } else {
              state2 = STATE_RAWTEXT, --i;
            }
            break;
          }
          case STATE_RAWTEXT_END_TAG_NAME: {
            if (isSpaceCode(code) && tagName === lower(input, tagNameStart, i)) {
              state2 = STATE_BEFORE_ATTRIBUTE_NAME;
            } else if (code === CODE_SLASH && tagName === lower(input, tagNameStart, i)) {
              state2 = STATE_SELF_CLOSING_START_TAG;
            } else if (code === CODE_GT && tagName === lower(input, tagNameStart, i)) {
              state2 = STATE_DATA;
            } else if (!isAsciiAlphaCode(code)) {
              state2 = STATE_RAWTEXT, --i;
            }
            break;
          }
          default: {
            state2 = void 0;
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
  let state2 = STATE_BEFORE_ATTRIBUTE_NAME;
  for (let i = 0, n = input.length; i < n; ++i) {
    const code = input.charCodeAt(i);
    switch (state2) {
      case STATE_BEFORE_ATTRIBUTE_NAME: {
        if (isSpaceCode(code)) {
        } else if (code === CODE_SLASH || code === CODE_GT) {
          state2 = STATE_AFTER_ATTRIBUTE_NAME, --i;
        } else {
          state2 = STATE_ATTRIBUTE_NAME, --i;
        }
        break;
      }
      case STATE_ATTRIBUTE_NAME: {
        if (isSpaceCode(code) || code === CODE_SLASH || code === CODE_GT) {
          state2 = STATE_AFTER_ATTRIBUTE_NAME, --i;
        } else if (code === CODE_EQ) {
          state2 = STATE_BEFORE_ATTRIBUTE_VALUE;
        }
        break;
      }
      case STATE_AFTER_ATTRIBUTE_NAME: {
        if (isSpaceCode(code)) {
        } else if (code === CODE_SLASH) {
          state2 = STATE_SELF_CLOSING_START_TAG;
        } else if (code === CODE_EQ) {
          state2 = STATE_BEFORE_ATTRIBUTE_VALUE;
        } else if (code === CODE_GT) {
          return false;
        } else {
          state2 = STATE_ATTRIBUTE_NAME, --i;
        }
        break;
      }
      case STATE_BEFORE_ATTRIBUTE_VALUE: {
        if (isSpaceCode(code)) {
        } else if (code === CODE_DQUOTE) {
          state2 = STATE_ATTRIBUTE_VALUE_DOUBLE_QUOTED;
        } else if (code === CODE_SQUOTE) {
          state2 = STATE_ATTRIBUTE_VALUE_SINGLE_QUOTED;
        } else if (code === CODE_GT) {
          return false;
        } else {
          state2 = STATE_ATTRIBUTE_VALUE_UNQUOTED, --i;
        }
        break;
      }
      case STATE_ATTRIBUTE_VALUE_DOUBLE_QUOTED: {
        if (code === CODE_DQUOTE) {
          state2 = STATE_AFTER_ATTRIBUTE_VALUE_QUOTED;
        }
        break;
      }
      case STATE_ATTRIBUTE_VALUE_SINGLE_QUOTED: {
        if (code === CODE_SQUOTE) {
          state2 = STATE_AFTER_ATTRIBUTE_VALUE_QUOTED;
        }
        break;
      }
      case STATE_ATTRIBUTE_VALUE_UNQUOTED: {
        if (isSpaceCode(code)) {
          state2 = STATE_BEFORE_ATTRIBUTE_NAME;
        } else if (code === CODE_GT) {
          return false;
        }
        break;
      }
      case STATE_AFTER_ATTRIBUTE_VALUE_QUOTED: {
        if (isSpaceCode(code)) {
          state2 = STATE_BEFORE_ATTRIBUTE_NAME;
        } else if (code === CODE_SLASH) {
          state2 = STATE_SELF_CLOSING_START_TAG;
        } else if (code === CODE_GT) {
          return false;
        } else {
          state2 = STATE_BEFORE_ATTRIBUTE_NAME, --i;
        }
        break;
      }
    }
  }
  return true;
}
function lower(input, start2, end) {
  return input.slice(start2, end).toLowerCase();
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

// src/ui/operate/link.ts
var page = document.documentElement.dataset;
var BUILD = page.build;
var WS_PORT = page.wsPort;
var state = null;
var draw = () => {
};
function currentState() {
  if (!state) throw new Error("no state from the show yet");
  return state;
}
function start(render2) {
  draw = render2;
  poll();
  connect();
  setInterval(poll, 500);
}
function redraw() {
  if (state) draw(state);
}
function take(s) {
  if (s.build && s.build !== BUILD) {
    location.reload();
    return;
  }
  state = s;
  draw(s);
}
function showOffline(offline) {
  byId("offline").style.display = offline ? "block" : "none";
}
var socket = null;
var socketFailures = 0;
function cookiePin() {
  return document.cookie.match(/(?:^|; )cnpin=([^;]*)/)?.[1] ?? "";
}
function connect() {
  let opening;
  try {
    opening = new WebSocket(`ws://${location.hostname}:${WS_PORT}/?pin=${encodeURIComponent(cookiePin())}`);
  } catch {
    setTimeout(connect, 2e3);
    return;
  }
  opening.onopen = () => {
    socket = opening;
    socketFailures = 0;
    showOffline(false);
  };
  opening.onmessage = (m) => {
    const received = JSON.parse(m.data);
    if ("mes" in received) take(received);
    else if (received.error) byId("hint").textContent = received.error;
  };
  opening.onclose = () => {
    if (socket === opening) socket = null;
    if (++socketFailures >= 3) {
      fetch("/", { cache: "no-store" }).then((r) => {
        if (r.ok) location.reload();
      }).catch(() => {
      });
    }
    setTimeout(connect, 1e3);
  };
}
function socketOpen() {
  return socket !== null && socket.readyState === WebSocket.OPEN;
}
function send(message2, url, body) {
  if (socketOpen()) socket.send(JSON.stringify(message2));
  else
    post(url, body).then(() => poll()).catch(() => {
    });
}
function message(m) {
  send(m, "/api/message", m);
}
function act(action, extra = {}) {
  const body = { action, me: state?.active ?? 0, ...extra };
  send({ act: body }, "/api/act", body);
}
function sendLayout(layout2) {
  send({ layout: layout2 }, "/api/layout", { layout: layout2 });
}
var polling = false;
async function poll() {
  if (polling || socketOpen()) return;
  polling = true;
  try {
    const response = await fetch("/api/state", { cache: "no-store" });
    if (response.status === 403) location.reload();
    const s = await response.json();
    showOffline(false);
    take(s);
  } catch {
    showOffline(true);
  }
  polling = false;
}

// src/ui/operate/view.ts
var arranging = false;
function toggleArrange() {
  arranging = !arranging;
}
var builtFrom = "";
function needsBuild(from) {
  return from !== builtFrom;
}
function built(from) {
  builtFrom = from;
}
function rebuild() {
  builtFrom = "";
}

// src/ui/operate/layout.ts
var pendingLayout = null;
var pendingSince = 0;
function layout() {
  const l = pendingLayout ?? currentState().layout ?? {};
  return {
    order: l.order ?? [],
    restart: l.restart ?? {},
    cap: l.cap ?? {},
    scale: l.scale ?? {},
    vis: l.vis ?? {},
    banks: l.banks ?? {},
    names: l.names ?? {}
  };
}
function nameOf(id) {
  if (!state) return id;
  return layout().names[id] || (state.entries.find((e) => e.id === id)?.name ?? id);
}
var isKeyRow = (row) => row.startsWith("key");
var keyIndex = (row) => Number(row.slice(3)) - 1;
function rowsOf(me) {
  return [...(me.keys ?? []).map((_, k) => "key" + (k + 1)), "pgm", "pvw"];
}
function rowLabel(row) {
  return isKeyRow(row) ? "KEY " + row.slice(3) : row.toUpperCase();
}
function visible(l, me, row, e) {
  const settingRow = row === "pgm" ? "pvw" : row;
  const own = l.vis[me.name]?.[settingRow]?.[e.id];
  const forAll = l.vis["*"]?.[settingRow]?.[e.id];
  return own ?? forAll ?? isKeyRow(settingRow) === (e.role === "key");
}
function restartOf(l, e) {
  return e.id in l.restart ? l.restart[e.id] : e.restart;
}
function columns(group) {
  const entries = currentState().entries;
  const indexOf = new Map(entries.map((e, i) => [e.id, i]));
  const ordered = layout().order.filter((id) => indexOf.has(id)).map((id) => indexOf.get(id));
  entries.forEach((_, i) => {
    if (!ordered.includes(i)) ordered.push(i);
  });
  return ordered.filter((i) => group === void 0 || entries[i].group === group);
}
function layoutText(l) {
  const sorted = (v) => {
    if (!v || typeof v !== "object" || Array.isArray(v)) return v;
    const keys = Object.keys(v).sort();
    return Object.fromEntries(keys.map((k) => [k, sorted(v[k])]));
  };
  const fields = ["order", "restart", "cap", "scale", "vis", "banks", "names"];
  return JSON.stringify(fields.map((k) => sorted(l?.[k] ?? {})));
}
function saveLayout(l) {
  const order = l.order.length ? l.order : columns().map((i) => currentState().entries[i].id);
  const saved = { order, restart: l.restart, cap: l.cap, scale: l.scale, vis: l.vis, banks: l.banks, names: l.names };
  pendingLayout = saved;
  pendingSince = Date.now();
  rebuild();
  redraw();
  sendLayout(saved);
}
function settleLayout(s) {
  if (!pendingLayout) return;
  const confirmed = layoutText(s.layout) === layoutText(pendingLayout);
  if (confirmed || Date.now() - pendingSince > 3e3) pendingLayout = null;
}

// src/ui/operate/banks.ts
var BANKS = 8;
function columnsOf(me) {
  return layout().banks[me.name]?.cols ?? 8;
}
function banksOf(me) {
  const l = layout();
  const entries = currentState().entries;
  const cols = columnsOf(me);
  const own = l.banks[me.name]?.slots;
  let filled;
  if (own) {
    const indexOf = new Map(entries.map((e, i) => [e.id, i]));
    filled = own.map((bank) => bank.map((id) => id === null ? null : indexOf.get(id) ?? null));
  } else {
    const rows = rowsOf(me);
    const groups = currentState().groups ?? [];
    const shown = groups.flatMap((_, g) => columns(g)).filter((i) => rows.some((row) => visible(l, me, row, entries[i])));
    filled = Array.from({ length: BANKS }, (_, k) => shown.slice(k * cols, (k + 1) * cols));
  }
  return Array.from({ length: BANKS }, (_, k) => Array.from({ length: cols }, (_2, c) => filled[k]?.[c] ?? null));
}
function slotIds(me) {
  const entries = currentState().entries;
  return banksOf(me).map((bank) => bank.map((i) => i === null ? null : entries[i].id));
}
var bankChosen = null;
function bankOf(me) {
  const settled = bankChosen && (bankChosen.me !== me.name || me.bank === bankChosen.n || Date.now() - bankChosen.at > 600);
  if (settled) bankChosen = null;
  return bankChosen?.n ?? me.bank ?? 0;
}
function showBank(n) {
  const me = currentState().mes[currentState().active];
  if (n < 0 || n >= BANKS) return;
  bankChosen = { me: me.name, n, at: Date.now() };
  message({ bank: { me: me.name, n } });
  redraw();
}
function groupsOf(bank) {
  const { entries, groups } = currentState();
  const names = bank.filter((i) => i !== null).map((i) => groups?.[entries[i].group]?.name);
  return [...new Set(names)].join(", ");
}
function bankName(me, n, bank) {
  return layout().banks[me.name]?.names?.[n] || groupsOf(bank);
}
function rowButtons(me, e) {
  const rows = ["pvw", ...rowsOf(me).filter(isKeyRow)];
  return rows.map((row) => {
    const on = visible(layout(), me, row, e);
    const label = row === "pvw" ? "PGM / PVW" : rowLabel(row);
    return html2`<button class=${classes("rowb", on && "on")} onclick=${() => setVisible(me, row, e, !on)}>${label}</button>`;
  });
}
function setVisible(me, row, e, on) {
  const l = layout();
  const own = l.banks[me.name];
  const banks = own?.slots ? l.banks : { ...l.banks, [me.name]: { ...own, cols: columnsOf(me), slots: slotIds(me) } };
  const meVisibility = { ...l.vis[me.name] ?? {} };
  for (const r of isKeyRow(row) ? [row] : ["pvw", "pgm"]) meVisibility[r] = { ...meVisibility[r] ?? {}, [e.id]: on };
  saveLayout({ ...l, banks, vis: { ...l.vis, [me.name]: meVisibility } });
}

// src/ui/operate/widgets.ts
function percent(x) {
  return `${Math.round(x * 100)} %`;
}
var clamp01 = (x) => Math.min(1, Math.max(0, x));
function toHex(color) {
  const channel = (k) => Math.round(clamp01(color?.[k] ?? 0) * 255).toString(16).padStart(2, "0");
  return "#" + channel(0) + channel(1) + channel(2);
}
function fromHex(hex, alpha) {
  const channel = (at) => parseInt(hex.slice(at, at + 2), 16) / 255;
  return [channel(1), channel(3), channel(5), alpha ?? 1];
}
function formatValue(v) {
  if (Math.abs(v) >= 100) return v.toFixed(0);
  if (Math.abs(v) >= 10) return v.toFixed(1);
  return v.toFixed(2);
}
function fillTrack(input) {
  if (!(input instanceof HTMLInputElement) || input.type !== "range") return;
  const min = Number(input.min);
  const max = Number(input.max);
  const filled = Math.max(0, Math.min(1, (Number(input.value) - min) / (max - min))) || 0;
  input.style.setProperty("--p", String(filled));
}
document.addEventListener("input", (ev) => fillTrack(ev.target), true);
function numberInput(min, max, value, onValue) {
  const slides = min !== null && max !== null && max > min;
  const input = slides ? html2`<input type="range" min=${min} max=${max} step=${(max - min) / 1e3}>` : html2`<input type="number" step="any">`;
  input.value = String(value);
  fillTrack(input);
  input.oninput = () => {
    const v = parseFloat(input.value);
    if (Number.isFinite(v)) onValue(v);
  };
  return input;
}
function fader(min, max, value, onValue, onHold = () => {
}) {
  const f = html2`<div class="vf" tabindex="0" role="slider"><i class="fill"></i><i class="hw" hidden></i><i class="cap"></i></div>`;
  let position = 0;
  let dragFrom = null;
  const disabled = () => f.classList.contains("off");
  f.show = (v) => {
    position = clamp01((v - min) / (max - min)) || 0;
    f.style.setProperty("--p", String(position));
  };
  const moveTo = (to) => {
    f.show(min + clamp01(to) * (max - min));
    onValue(min + position * (max - min));
  };
  f.onpointerdown = (ev) => {
    if (disabled()) return;
    f.setPointerCapture(ev.pointerId);
    dragFrom = { y: ev.clientY, position };
    onHold(true);
  };
  f.onpointermove = (ev) => {
    if (dragFrom && ev.clientY !== dragFrom.y) moveTo(dragFrom.position + (dragFrom.y - ev.clientY) / (f.clientHeight - 24));
  };
  f.onpointerup = f.onpointercancel = () => {
    if (!dragFrom) return;
    dragFrom = null;
    onHold(false);
  };
  f.onkeydown = (ev) => {
    const step = ev.key === "ArrowUp" ? 0.01 : ev.key === "ArrowDown" ? -0.01 : 0;
    if (!step || disabled()) return;
    ev.preventDefault();
    moveTo(position + step);
  };
  f.show(value);
  return f;
}
function nameField(cls, value, usual, save) {
  const input = html2`<input class=${"nm " + cls} type="text" maxlength="60" placeholder=${usual} enterkeyhint="done">`;
  input.value = value;
  input.onkeydown = (ev) => {
    ev.stopPropagation();
    if (ev.key === "Enter") input.blur();
  };
  input.onchange = () => setTimeout(() => save(input.value.trim()), 250);
  return input;
}

// src/ui/operate/health.ts
var ON_AIR = "#d63a2e";
var PREVIEW = "#3fa34d";
var REST = "#8a8a8a";
var WARN = "#e8c547";
var BAD = "#ff6a60";
var GPU_PARTS = [
  { color: ON_AIR, name: "on air", short: "PGM" },
  { color: PREVIEW, name: "preview", short: "PVW" },
  { color: REST, name: "mixer and the rest", short: "rest" }
];
var loads = /* @__PURE__ */ new Map();
var secondsAgo = (s) => s ? `${s} s ago` : "now";
var thisSecond = () => Math.floor(Date.now() / 1e3);
function lastMinute(me) {
  const now = thisSecond();
  return (loads.get(me.name) ?? []).filter(([s]) => now - s < 60);
}
function recordLoad(me) {
  const now = thisSecond();
  const health = me.health;
  const past = lastMinute(me);
  if (health?.headroom != null && past.at(-1)?.[0] !== now) {
    const gpu = me.gpuParts ?? { air: 0, preview: 0 };
    const rest = Math.max(0, (health.load?.gpu ?? 0) - gpu.air - gpu.preview);
    past.push([now, 1 - health.headroom, gpu.air, gpu.preview, rest]);
  }
  loads.set(me.name, past);
}
function sparkline(title, hint, marks, value, note) {
  return html2`<div class="spark" title=${hint}>
    <span class="cap">${title}</span>
    <svg viewBox="0 0 240 30">${marks}</svg>
    <span class="val">${value}<small>${note}</small></span>
  </div>`;
}
function withTip(mark, tip) {
  mark.append(svg2`<title>${tip}</title>`);
  return mark;
}
function droppedFrames(me, health) {
  const full = Math.max(1, 200 / (health.paceMs || 20));
  const bars = [svg2`<line x1="0" x2="240" y1="29" y2="29" stroke="#3a3a3a" />`];
  health.recent.forEach((dropped, i) => {
    if (!dropped) return;
    const height = Math.max(6, Math.min(1, dropped / full) * 28);
    const color = dropped < full / 2 ? WARN : BAD;
    const bar = svg2`<rect x=${i * 4} width="3" y=${30 - height} height=${height} rx="1" fill=${color} />`;
    bars.push(withTip(bar, `${secondsAgo(59 - i)}: ${dropped} dropped`));
  });
  const uneven = health.unevenHz && !health.recent.slice(-10).some((n) => n);
  const verdict = me.error ? "✕ stopped" : health.smooth ? "✓ smooth" : uneven ? "✕ uneven" : "✕ stutters";
  return sparkline(
    "Dropped frames · last minute",
    "a dropped frame: the display had no new picture, the one before it stayed for one more. Smooth: none in the last 10 seconds",
    bars,
    verdict,
    health.dropped ? `${health.dropped} dropped` : "none dropped"
  );
}
function loadLine(me, health) {
  const now = thisSecond();
  const used = health.headroom != null ? 1 - health.headroom : null;
  const past = lastMinute(me);
  const x = (s) => 238 - (now - s) * 4;
  const y = (u) => 28 - Math.min(1, u) * 26;
  const marks = [svg2`<line x1="0" x2="240" y1="2" y2="2" stroke="#5a5a5a" stroke-dasharray="2 3" />`];
  for (const [s, , ...parts] of past) {
    let top = 28;
    parts.forEach((u, k) => {
      const height = Math.min(u * 26, top - 2);
      if (height <= 0) return;
      top -= height;
      const bar = svg2`<rect x=${x(s) - 2} width="4" y=${top.toFixed(1)} height=${height.toFixed(1)} fill=${GPU_PARTS[k].color} />`;
      marks.push(withTip(bar, `${secondsAgo(now - s)}: ${GPU_PARTS[k].name} ${percent(u)}`));
    });
  }
  let path = "";
  past.forEach(([s, u, ...parts], i) => {
    const gpu = parts.reduce((a, c) => a + c, 0);
    if (u <= gpu + 0.02) return;
    const continues = path && s - past[i - 1][0] < 4;
    path += `${continues ? "L" : "M"}${x(s)} ${y(u).toFixed(1)}`;
  });
  if (path) marks.push(svg2`<path d=${path} fill="none" stroke="#e6e6e6" stroke-width="1.5" stroke-linejoin="round" stroke-linecap="round" />`);
  const lastFive = past.slice(-5);
  const meanOf = (k) => lastFive.reduce((a, v) => a + v[k], 0) / (lastFive.length || 1);
  const mean = meanOf(1);
  const value = used == null ? "–" : (mean >= 0.9 ? "⚠ " : "") + percent(mean);
  let note;
  if (used == null) note = me.pgm ? "measuring" : "nothing on air";
  else if (health.limit !== "GPU") note = `limit: ${health.limit}`;
  else note = GPU_PARTS.map((part, k) => html2`<span><span style=${{ color: part.color }}>■</span>${part.short} ${Math.round(meanOf(k + 2) * 100)} </span>`);
  return sparkline("Load · last minute", loadHint(health), marks, value, note);
}
function loadHint(health) {
  const hint = "how much of a frame's time is used; at the dashed line (100 %) frames drop. Red: the patches on air, green: preview, grey: the mixer and the rest (all GPU); a white line: the CPU, where it is the limit. With little to do the Mac slows its GPU down, so a light patch can show 30 % too";
  const l = health.load;
  if (!l) return hint;
  const gpu = l.gpu != null ? percent(l.gpu) + " (all patches and MEs)" : "not measured";
  const waiting = percent(Math.max(0, l.patch - l.patchWork));
  return hint + `

GPU ${gpu}
patch ${percent(l.patch)} (computing ${percent(l.patchWork)}, waiting ${waiting})
mixer CPU ${percent(l.mixer)}`;
}
function reasons(me, health) {
  const why = [];
  if (health.unevenHz) why.push(`uneven motion: the display refreshes at ${Math.round(health.unevenHz)} Hz, this ME sends ${Math.round(1e3 / health.paceMs)} frames a second`);
  const cap = me.pgm && layout().cap[me.pgm.name];
  if (me.pgm && cap) why.push(`${nameOf(me.pgm.name)} is set to ${cap.fps} renders a second`);
  if (health.cause) why.push(`last drop: ${health.cause}`);
  return why;
}
function healthLine(me, health) {
  const why = reasons(me, health);
  return html2`<div class="health">
    ${droppedFrames(me, health)}
    ${loadLine(me, health)}
    <span class="why" title=${why.join("\n")}>${why.join(" · ") || " "}</span>
  </div>`;
}
function renderHealth(s) {
  const lines = s.mes.flatMap((me) => {
    if (!me.health) return [];
    return [html2`<h4>${me.name} · ${me.size[0]}×${me.size[1]} · ${me.fps.toFixed(0)} fps</h4>`, healthLine(me, me.health)];
  });
  byId("health").replaceChildren(...lines);
}
var frameMs = (c) => Math.max(c.ms, c.gpuMs ?? 0);
var gpuText = (c) => c.gpuMs != null ? c.gpuMs.toFixed(2) + " ms" : "not measured";
function showCost(button, e, periodMs, cap) {
  const c = e?.cost?.live ? e.cost : null;
  const bar = button.querySelector(".cost > span");
  const text = button.querySelector(".ms");
  if (!bar || !text) return;
  const share = c ? frameMs(c) / periodMs : 0;
  bar.style.width = `${Math.min(100, share * 100)}%`;
  bar.parentElement.className = "cost" + (share > 0.75 ? " hot" : share > 0.4 ? " warm" : "");
  if (!c) {
    text.textContent = "";
    text.title = "";
    return;
  }
  const slower = cap || c.fps < 0.9 * (1e3 / periodMs);
  text.textContent = `${frameMs(c).toFixed(1)}${slower ? ` · ${c.fps.toFixed(0)}/s` : ""}`;
  text.title = `per frame ${c.ms.toFixed(2)} ms (max ${c.maxMs.toFixed(1)}; ${c.cpuMs.toFixed(2)} computing, the rest waiting), GPU ${gpuText(c)}, ${c.fps.toFixed(1)} frames/s, waited for the GPU turn ${c.turnMs.toFixed(1)} ms`;
}
function costText(e) {
  const c = e.cost?.live ? e.cost : null;
  if (!c) return "Not running: the cost shows while it runs.";
  return `${c.ms.toFixed(2)} ms per frame (max ${c.maxMs.toFixed(1)}; ${c.cpuMs.toFixed(2)} computing, the rest waiting), GPU ${gpuText(c)}, ${c.fps.toFixed(1)} frames a second`;
}

// src/ui/operate/mes.ts
var retrying = false;
async function retryNow() {
  retrying = true;
  try {
    const answer = await postJson("/api/outputs", { retry: true });
    if (!answer.ok) byId("hint").textContent = "not tried: " + answer.error;
  } catch {
    byId("hint").textContent = "switcher not reachable";
  }
  retrying = false;
}
function alarmLines(s) {
  const lines = s.mes.flatMap((me) => {
    const problems = [...me.error ? ["stopped: " + me.error] : [], ...me.warnings ?? []];
    return problems.map((w) => `${me.name}: ${w}`);
  });
  if (s.setupOffAir) lines.unshift("the DeckLink wizard is running (Setup): the DeckLink outputs are off air until it ends");
  const black = s.mes.find((me) => me.ftbOn || me.ftb > 0);
  if (black) lines.unshift(`${black.name} is faded to black (FTB)`);
  return lines;
}
function alarmButtons(s) {
  const buttons = [];
  const black = s.mes.findIndex((me) => me.ftbOn || me.ftb > 0);
  if (black >= 0) buttons.push(html2`<button onclick=${() => act("ftb", { me: black })}>fade up</button>`);
  const wrongRate = s.mes.findIndex((me) => me.wrongHz);
  if (wrongRate >= 0) {
    const me = s.mes[wrongRate];
    const fps = Number(me.targetFps.toFixed(2));
    const hz = Math.round(me.wrongHz);
    buttons.push(
      html2`<button title="the output display goes black for a moment" onclick=${() => act("displayrate", { me: wrongRate })}>display → ${fps} Hz</button>`,
      html2`<button title=${'until the switcher ends; for good: "fps" in show.json'} onclick=${() => act("showrate", { me: wrongRate })}>show → ${hz} fps</button>`
    );
  }
  const retryIn = s.mes.filter((me) => me.down?.length).map((me) => me.retryIn ?? 0);
  if (retryIn.length) {
    const soonest = Math.min(...retryIn);
    buttons.push(
      html2`<span id="retryin">${soonest > 0 ? `trying again in ${soonest} s` : "trying again now…"}</span>`,
      html2`<button title="an ME's DeckLink outputs restart together: black for about a second" disabled=${retrying} onclick=${retryNow}>try now</button>`
    );
  }
  return buttons;
}
function renderAlarm(s) {
  const lines = alarmLines(s);
  const box = byId("alarm");
  box.hidden = lines.length === 0;
  morphChildren(box, [html2`<div class="what">${lines.map((line) => html2`<div>${line}</div>`)}</div>`, ...alarmButtons(s)]);
}
function onBus(tagClass, tag, bus) {
  return html2`<span class="on"><span class=${"tag " + tagClass}>${tag}</span>${" " + (bus ? nameOf(bus.name) : "black")}</span>`;
}
function meSummary(me, index, active) {
  const mixing = me.mix != null;
  const health = me.health;
  const dropped = health?.dropped ?? 0;
  const load = health?.headroom != null ? percent(1 - health.headroom) : "–";
  const keysOnAir = (me.keys ?? []).map((k, n) => k.level > 0 ? html2`<span class="tag pgm">KEY ${n + 1}</span>` : null);
  return html2`<div class=${classes("me", active && "active")}>
    <button class="mename" onclick=${() => act("me", { me: index })}>
      <span class="name">${me.name}</span>
      ${onBus("pgm", mixing ? `${Math.round(me.mix * 100)}%` : "PGM", me.pgm)}
      ${onBus(mixing ? "pgm" : "pvw", "PVW", me.pvw)}
      ${keysOnAir}
      ${me.automix ? html2`<span class="tag warn">AUTOMIX</span>` : null}
      ${me.loading?.length ? html2`<span class="tag warn">loading</span>` : null}
    </button>
    <button class=${classes("hb", health && !health.smooth ? "bad" : dropped ? "had" : null)}
      title="dropped frames in the last minute (red: it stutters now) · load. Tap: the last minute" onclick=${() => byId("more").click()}>
      <b>${dropped} dropped</b>${" · " + load}
    </button>
  </div>`;
}
function renderMes(s) {
  renderAlarm(s);
  s.mes.forEach(recordLoad);
  morphChildren(byId("mebar"), s.mes.map((me, i) => meSummary(me, i, i === s.active)));
  morphChildren(byId("mes"), s.mes.map((me, i) => html2`<button class=${i === s.active ? "on" : null} title=${me.name} onclick=${() => act("me", { me: i })}>${me.name}</button>`));
  if (!byId("flymore").hidden) renderHealth(s);
}

// src/ui/operate/flyout.ts
var flyoutButton = null;
function openFlyout(panel, anchor) {
  const again = !panel.hidden && flyoutButton === anchor;
  closeFlyout();
  if (again) return false;
  flyoutButton = anchor;
  panel.hidden = false;
  const at = anchor.getBoundingClientRect();
  const width = panel.offsetWidth;
  panel.style.left = Math.max(8, Math.min(innerWidth - width - 8, at.right - width)) + "px";
  placeFlyout(panel, at);
  return true;
}
function placeFlyout(panel, at) {
  const height = panel.offsetHeight;
  const below = at.bottom + 6;
  const above = at.top - 6 - height;
  let top;
  if (below + height <= innerHeight - 8) top = below;
  else if (above >= 8) top = above;
  else top = Math.max(8, innerHeight - 8 - height);
  panel.style.top = top + "px";
}
function closeFlyout() {
  for (const panel of document.querySelectorAll(".fly")) panel.hidden = true;
  flyoutButton = null;
}
document.addEventListener(
  "pointerdown",
  (ev) => {
    const target = ev.target;
    if (flyoutButton && !target.closest(".fly") && !flyoutButton.contains(target)) closeFlyout();
  },
  true
);

// src/ui/operate/follow.ts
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
var BEATS = [
  [0.25, "1/4"],
  [0.5, "1/2"],
  [1, "1"],
  [2, "2"],
  [4, "4"],
  [8, "8"],
  [16, "16"]
];
var BANDS = [
  ["bass", "bass"],
  ["mid", "mid"],
  ["high", "high"],
  ["all", "all"]
];
var pendingFollows = /* @__PURE__ */ new Map();
var sendFrame = 0;
function sendFollow(id, name, anim) {
  pendingFollows.set(id + "\n" + name, { id, name, anim });
  if (sendFrame) return;
  sendFrame = requestAnimationFrame(() => {
    sendFrame = 0;
    for (const follow2 of pendingFollows.values()) message({ anim: follow2 });
    pendingFollows.clear();
  });
}
function labelOf(choices, value) {
  return choices.find(([v]) => v === value)?.[1] ?? String(value);
}
function followText(follow2) {
  if (!follow2) return "♩";
  if (follow2.mode === "beat") {
    const curve = follow2.curve === "randomColor" ? "any colour" : labelOf(CURVES, follow2.curve);
    return `♩ ${curve} · ${labelOf(BEATS, follow2.beats)}`;
  }
  const hits = !follow2.each || follow2.each === "level" ? "" : follow2.each === "switch" ? " · switch" : " · random";
  return `≋ ${follow2.band}${hits}`;
}
function followButton(e, p) {
  const button = html2`<button class="fb" title="fixed, or follow the beat or the sound">${followText(e.anims?.[p.name])}</button>`;
  button.onclick = () => {
    if (openFlyout(byId("flyfollow"), button)) followEditor(e.id, p, button.getBoundingClientRect());
  };
  return button;
}
function startingEnds(id, p) {
  const scene = currentState().entries.find((x) => x.id === id);
  const now = scene?.values?.[p.name] ?? p.default;
  if (p.kind === "color") {
    const color = Array.isArray(now) ? now : [];
    const rgb = [0, 1, 2].map((k) => Number(color[k] ?? 0));
    const alpha = color[3] ?? 1;
    return { from: [rgb[0], rgb[1], rgb[2], alpha], to: [1 - rgb[0], 1 - rgb[1], 1 - rgb[2], alpha] };
  }
  const value = Number(now) || 0;
  const ranged2 = p.kind === "float" ? p : { min: null, max: null };
  const min = ranged2.min ?? Math.min(0, value);
  const max = ranged2.max ?? (Math.max(value * 2, 0) || 1);
  return { from: value, to: max - value >= value - min ? max : min };
}
function followEditor(id, p, at) {
  const panel = byId("flyfollow");
  const isColor = p.kind === "color";
  const before = currentState().entries.find((x) => x.id === id)?.anims?.[p.name];
  let follow2 = before ? { ...before } : null;
  const save = () => sendFollow(id, p.name, follow2 ? { ...follow2 } : null);
  const segment = (choices, value, pick) => html2`<div class="mseg">${choices.map(([v, text]) => {
    const choose = () => {
      pick(v);
      save();
      draw2();
    };
    return html2`<button class=${v === value ? "on" : null} onclick=${choose}>${text}</button>`;
  })}</div>`;
  const title = (text) => html2`<h4>${text}</h4>`;
  const setMode = (mode) => {
    const kept = follow2 ? { from: follow2.from, to: follow2.to, soft: !!follow2.soft } : { ...startingEnds(id, p), soft: false };
    if (mode === "fixed") follow2 = null;
    else if (mode === "beat") follow2 = { mode, curve: isColor ? "randomColor" : "sine", beats: isColor ? 1 : 4, ...kept };
    else follow2 = { mode: "audio", band: "bass", each: isColor ? "randomColor" : "level", ...kept };
  };
  const ends = (f) => {
    const fields = ["from", "to"].flatMap((end) => {
      if (isColor) {
        const color = f[end];
        const setColor = (ev) => {
          f[end] = fromHex(ev.target.value, color[3]);
          save();
        };
        return [html2`<span>${end}</span>`, html2`<input type="color" value=${toHex(color)} oninput=${setColor}>`];
      }
      const label = html2`<span>${end} ${formatValue(f[end])}</span>`;
      const range = p.kind === "float" ? p : { min: null, max: null };
      const slider = numberInput(range.min, range.max, f[end], (v) => {
        label.textContent = `${end} ${formatValue(v)}`;
        f[end] = v;
        save();
      });
      return [label, slider];
    });
    return html2`<div class="ends">${fields}</div>`;
  };
  const draw2 = () => {
    const parts = [
      title(p.label),
      segment([["fixed", "fixed"], ["beat", "♩ beat"], ["audio", "≋ audio"]], follow2?.mode ?? "fixed", setMode)
    ];
    if (follow2) {
      const f = follow2;
      const anyColour = isColor ? [["randomColor", "any colour"]] : [];
      let steps;
      if (f.mode === "beat") {
        steps = f.curve === "random" || f.curve === "randomColor";
        const curves = CURVES.map(([v, t]) => [v, v === "random" && isColor ? "random between" : t]);
        parts.push(title("curve"), segment([...curves, ...anyColour], f.curve, (v) => f.curve = v), title("beats"), segment(BEATS, f.beats, (v) => f.beats = v));
      } else {
        steps = !!f.each && f.each !== "level";
        const hits = [
          ["level", "with the level"],
          ["switch", "hit: switch"],
          ["random", isColor ? "hit: random between" : "hit: random"],
          ...isColor ? [["randomColor", "hit: any colour"]] : []
        ];
        parts.push(title("sound"), segment(BANDS, f.band, (v) => f.band = v), title("it moves"), segment(hits, f.each ?? "level", (v) => f.each = v));
      }
      if (steps) parts.push(title("change"), segment([[false, "hard"], [true, "soft"]], !!f.soft, (v) => f.soft = v));
      const anyColourChosen = (f.mode === "beat" ? f.curve : f.each) === "randomColor";
      if (!anyColourChosen || !steps) parts.push(title("between"), ends(f));
    }
    panel.replaceChildren(...parts);
    placeFlyout(panel, at);
  };
  draw2();
}

// src/ui/operate/pad.ts
function meSize(fallback) {
  return state?.mes?.[state.active]?.size ?? fallback;
}
function pointRange(p) {
  if (Array.isArray(p.min) && Array.isArray(p.max) && p.max[0] > p.min[0] && p.max[1] > p.min[1]) return { min: p.min, max: p.max };
  const defaults = Array.isArray(p.default) ? p.default : [];
  const inPixels = defaults.some((v) => Math.abs(v) > 1);
  return { min: [0, 0], max: inPixels ? meSize([1920, 1080]) : [1, 1] };
}
function pointControl(p, { box, value, send: send2 }) {
  const range = pointRange(p);
  const size = meSize([16, 9]);
  const pad = html2`<div class="pad" style=${{ aspectRatio: `${size[0]} / ${size[1]}` }}><div class="hx"></div><div class="hy"></div><div class="dot"></div></div>`;
  const [horizontal, vertical, dot] = pad.children;
  let point = [0, 0];
  const fraction = (v, k) => (v - range.min[k]) / (range.max[k] - range.min[k]);
  const clamp = (x) => Math.max(0, Math.min(1, x));
  const show = () => {
    const left = clamp(fraction(point[0], 0)) * 100 + "%";
    const top = (1 - clamp(fraction(point[1], 1))) * 100 + "%";
    dot.style.left = vertical.style.left = left;
    dot.style.top = horizontal.style.top = top;
    value.textContent = point.map(formatValue).join(", ");
  };
  const moveTo = (ev) => {
    const r = pad.getBoundingClientRect();
    const fx = clamp((ev.clientX - r.left) / r.width);
    const fy = clamp(1 - (ev.clientY - r.top) / r.height);
    point = [range.min[0] + fx * (range.max[0] - range.min[0]), range.min[1] + fy * (range.max[1] - range.min[1])];
    show();
    send2(point);
  };
  const done = () => doneEditing(p.name);
  pad.addEventListener("pointerdown", (ev) => {
    startEditing(p.name);
    pad.setPointerCapture(ev.pointerId);
    moveTo(ev);
  });
  pad.addEventListener("pointermove", (ev) => {
    if (pad.hasPointerCapture(ev.pointerId)) moveTo(ev);
  });
  pad.addEventListener("pointerup", done);
  pad.addEventListener("pointercancel", done);
  pad.addEventListener("dblclick", () => {
    point = [...p.default];
    show();
    send2(point);
  });
  box.append(pad);
  box.sync = (v) => {
    if (!Array.isArray(v)) return;
    point = [Number(v[0]) || 0, Number(v[1]) || 0];
    show();
  };
}

// src/ui/operate/images.ts
async function upload(file) {
  try {
    const response = await fetch(`/api/upload?name=${encodeURIComponent(file.name)}`, { method: "POST", body: file });
    const answer = await response.json();
    if (answer.ok) return answer.value ?? null;
    byId("hint").textContent = answer.error ?? "";
  } catch (error) {
    byId("hint").textContent = "upload: " + error;
  }
  return null;
}
function imageControl(e, { box, value, send: send2 }) {
  box.classList.add("wide");
  const shortName = (choice2) => choice2.replace(/^show:images\//, "");
  const thumbnail = (choice2) => `/api/image?id=${encodeURIComponent(e.id)}&f=${encodeURIComponent(choice2)}`;
  const buttons = (e.images ?? []).map((choice2) => {
    const choose = () => {
      box.sync(choice2);
      send2(choice2);
    };
    return html2`<button title=${choice2} data-choice=${choice2} onclick=${choose}><img loading="lazy" src=${thumbnail(choice2)}><span>${shortName(choice2)}</span></button>`;
  });
  const picker = html2`<label>＋ upload<input type="file" accept="image/png,image/jpeg,image/webp"></label>`;
  const file = picker.querySelector("input");
  file.onchange = async () => {
    const chosen = file.files?.[0];
    if (!chosen) return;
    picker.firstChild.textContent = "uploading…";
    const uploaded = await upload(chosen);
    if (uploaded !== null) {
      box.sync(uploaded);
      send2(uploaded);
    }
    picker.firstChild.textContent = "＋ upload";
    file.value = "";
  };
  box.append(html2`<div class="imgs">${buttons}${picker}</div>`);
  box.sync = (v) => {
    value.textContent = shortName(String(v ?? ""));
    for (const b of buttons) b.classList.toggle("on", b.dataset.choice === v);
  };
}

// src/ui/operate/controls.ts
var editing = null;
function stopEditing() {
  editing = null;
}
function startEditing(name) {
  editing = name;
}
function doneEditing(name) {
  if (editing === name) editing = null;
}
var AUDIO = "@audio";
function ranged(p) {
  return p.kind === "float" && p.min !== null && p.max !== null && p.max > p.min;
}
function hasFader(p) {
  return ranged(p) || p.kind === "color";
}
var pendingValues = /* @__PURE__ */ new Map();
var sendFrame2 = 0;
function sendSoon(key, m) {
  pendingValues.set(key, m);
  if (sendFrame2) return;
  sendFrame2 = requestAnimationFrame(() => {
    sendFrame2 = 0;
    for (const pending of pendingValues.values()) message(pending);
    pendingValues.clear();
  });
}
function setParam(id, name, value) {
  sendSoon(id + "\n" + name, { param: { id, name, value } });
}
function onAir(id) {
  return (state?.mes ?? []).some((me) => {
    const mixingIn = me.mix != null && me.pvw?.name === id;
    return me.pgm?.name === id || mixingIn || (me.keys ?? []).some((k) => k.src === id && k.level > 0);
  });
}
function holdWhileEditing(input, name) {
  const done = () => doneEditing(name);
  input.addEventListener("pointerdown", () => startEditing(name));
  input.addEventListener("focus", () => startEditing(name));
  input.addEventListener("pointerup", done);
  input.addEventListener("pointercancel", done);
  input.addEventListener("blur", done);
}
function beatButton(e, p, follows) {
  const button = followButton(e, p);
  button.className = classes("fb beatb", follows && "on");
  if (!follows) button.textContent = "♩ beat";
  return button;
}
function faderControl(e, p, { box, value, send: send2 }) {
  const follows = !!e.anims?.[p.name];
  const isIntensity = p.name === AUDIO;
  const show = (v) => value.textContent = isIntensity ? percent(v) : formatValue(v);
  const f = fader(p.min, p.max, p.default, (v) => {
    show(v);
    send2(v);
  }, (held) => editing = held ? p.name : null);
  f.classList.toggle("off", follows);
  box.className = classes("ctrl vert", follows && "follows");
  const over = isIntensity ? html2`<span class="nobeat">intensity</span>` : beatButton(e, p, follows);
  box.replaceChildren(html2`<b title=${p.label}>${p.label}</b>`, value, over, f, html2`<span class="fn"></span>`);
  box.sync = (v) => {
    if (typeof v !== "number") return;
    f.show(v);
    show(v);
  };
}
function numberControl(e, p, { box, value, send: send2 }) {
  const follows = !!e.anims?.[p.name];
  box.querySelector(".cl").append(followButton(e, p));
  box.classList.toggle("follows", follows);
  const input = numberInput(p.min, p.max, p.default, (v) => {
    value.textContent = formatValue(v);
    send2(v);
  });
  holdWhileEditing(input, p.name);
  input.disabled = follows;
  box.append(input);
  box.sync = (v) => {
    if (typeof v !== "number") return;
    input.value = String(v);
    value.textContent = formatValue(v);
  };
}
function switchControl({ box, send: send2 }) {
  const button = html2`<button class="toggle"></button>`;
  button.onclick = () => {
    const on = !button.classList.contains("on");
    box.sync(on);
    send2(on);
  };
  box.append(button);
  box.sync = (v) => {
    button.classList.toggle("on", !!v);
    button.textContent = v ? "on" : "off";
  };
}
function choiceControl(p, { box, send: send2 }) {
  const buttons = p.values.map((v, k) => {
    const choose = () => {
      box.sync(v);
      send2(v);
    };
    return html2`<button onclick=${choose}>${p.labels[k] ?? String(v)}</button>`;
  });
  box.append(html2`<div class="mseg">${buttons}</div>`);
  box.sync = (v) => buttons.forEach((b, k) => b.classList.toggle("on", p.values[k] === v));
}
function colorControl(e, p, { box, value, send: send2 }) {
  const follows = !!e.anims?.[p.name];
  let alpha = 1;
  let dragging2 = false;
  const field = html2`<input type="color" title="any colour">`;
  field.disabled = follows;
  field.oninput = () => {
    value.textContent = field.value;
    send2(fromHex(field.value, alpha));
  };
  holdWhileEditing(field, p.name);
  const sendHue = (pos) => sendSoon(e.id + "\n" + p.name, { hue: { id: e.id, name: p.name, pos } });
  const f = fader(0, 1, 0, sendHue, (held) => dragging2 = held);
  f.classList.add("hue");
  f.classList.toggle("off", follows);
  box.className = classes("ctrl vert", follows && "follows");
  box.replaceChildren(html2`<b title=${p.label}>${p.label}</b>`, value, beatButton(e, p, follows), f, html2`<span class="fn"></span>`, field);
  box.sync = (v, hue) => {
    if (!Array.isArray(v)) return;
    alpha = v[3] ?? 1;
    field.value = toHex(v);
    value.textContent = field.value;
    if (!dragging2 && hue != null) f.show(hue);
  };
}
function textControl(e, p, { box, send: send2 }) {
  const input = html2`<input type="text">`;
  input.oninput = () => {
    if (!onAir(e.id)) send2(input.value);
  };
  input.onchange = () => send2(input.value);
  holdWhileEditing(input, p.name);
  box.append(input);
  box.sync = (v) => {
    input.value = String(v ?? "");
  };
}
function eventControl({ box, send: send2 }) {
  box.append(html2`<button class="fire" onclick=${() => send2(true)}>fire</button>`);
}
function control(e, p) {
  const value = html2`<span></span>`;
  const box = html2`<div class="ctrl"><div class="cl"><b>${p.label}</b>${value}</div></div>`;
  box.sync = () => {
  };
  const parts = { box, value, send: (v) => setParam(e.id, p.name, v) };
  switch (p.kind) {
    case "float":
      value.className = "v";
      if (ranged(p)) faderControl(e, p, parts);
      else numberControl(e, p, parts);
      break;
    case "bool":
      switchControl(parts);
      break;
    case "choice":
      choiceControl(p, parts);
      break;
    case "color":
      value.className = "v";
      colorControl(e, p, parts);
      break;
    case "point":
      pointControl(p, parts);
      break;
    case "image":
      imageControl(e, parts);
      break;
    case "text":
      textControl(e, p, parts);
      break;
    case "event":
      eventControl(parts);
      break;
  }
  return box;
}

// src/ui/operate/settings.ts
var CAPS = [0, 30, 15, 10, 5, 2, 1];
var settingsOpen = false;
function setField(field, id, value) {
  const now = layout();
  const values = { ...now[field] };
  if (value === void 0) delete values[id];
  else values[id] = value;
  saveLayout({ ...now, [field]: values });
}
function rename(e, name) {
  const now = layout();
  const names = { ...now.names };
  if (name && name !== e.name) names[e.id] = name;
  else delete names[e.id];
  saveLayout({ ...now, names });
}
function choice(edit, title, options, current, pick, hint) {
  if (!edit) {
    const label = options.find(([v]) => v === current)?.[1] ?? `${current}`;
    return html2`<span title=${hint ?? null}>${title}<b>${label}</b></span>`;
  }
  const chosen = options.findIndex(([v]) => v === current);
  const menu = html2`<select>${options.map(([, label], k) => html2`<option selected=${k === chosen}>${label}</option>`)}</select>`;
  menu.onchange = () => pick(options[menu.selectedIndex][0]);
  return html2`<label title=${hint ?? null}>${title}${menu}</label>`;
}
function settings(e, edit) {
  const l = layout();
  const restarts = restartOf(l, e);
  const cap = l.cap[e.id];
  const scale = l.scale[e.id];
  const items = [];
  if (!edit) {
    const toggle = () => {
      settingsOpen = !settingsOpen;
      redraw();
    };
    items.push(html2`<button class=${classes("gearb", settingsOpen && "on")} title="change its name, the rows it is on, restart on take, frame rate, resolution" onclick=${toggle}>⚙</button>`);
  }
  if (edit) {
    const me = currentState().mes[currentState().active];
    items.push(html2`<label>name${nameField("pname", l.names[e.id] ?? "", e.name, (name) => rename(e, name))}</label>`);
    items.push(html2`<span>on ${me.name} as${rowButtons(me, e)}</span>`);
  }
  const restartHint = restarts ? "runs on preview; at the take a fresh copy starts from its first frame" : "goes on air as it runs on preview";
  items.push(choice(edit, "on take", [[true, "restart"], [false, "keep running"]], restarts, (v) => setField("restart", e.id, v), restartHint));
  const rates = CAPS.includes(cap?.fps ?? 0) ? CAPS : [...CAPS, cap.fps];
  const rateOptions = rates.map((f) => [f, f ? `${f}/s` : "every frame"]);
  items.push(choice(edit, "frame rate", rateOptions, cap?.fps ?? 0, (fps) => setField("cap", e.id, fps ? { fps, blend: cap?.blend ?? true } : void 0)));
  if (cap) items.push(choice(edit, "between renders", [[true, "crossfade"], [false, "hold"]], cap.blend, (blend) => setField("cap", e.id, { ...cap, blend })));
  const resolutions = [[1, "full"], [2, "half"], [4, "quarter"]];
  const setResolution = (div) => setField("scale", e.id, div > 1 ? { div, dither: scale?.dither ?? false } : void 0);
  items.push(choice(edit, "resolution", resolutions, scale?.div ?? 1, setResolution, "a change reloads the patch"));
  if (scale) {
    const hint = "a fine noise, so soft gradients show no steps";
    items.push(choice(edit, "dither", [[false, "off"], [true, "noise"]], scale.dither, (dither) => setField("scale", e.id, { ...scale, dither }), hint));
  }
  return html2`<div class=${edit ? "sets panel" : "sets"}>${items}</div>`;
}

// src/ui/operate/strip.ts
var PRESET_SLOTS = 14;
var HOLD_MS = 600;
function remembered() {
  try {
    return localStorage.getItem("cn-sel");
  } catch {
    return null;
  }
}
var selected = remembered();
var builtFrom2 = "";
var showsSel;
var selSentAt = 0;
function select(id) {
  showsSel = id;
  selSentAt = Date.now();
  message({ sel: id });
  keepSelected(id);
  redraw();
}
function syncSelected(s) {
  const now = s.sel ?? null;
  if (showsSel === void 0) {
    showsSel = now;
    if (now === null && selected) {
      showsSel = selected;
      message({ sel: selected });
    } else if (now !== selected) keepSelected(now);
    return;
  }
  if (now === showsSel || Date.now() - selSentAt < 500) return;
  showsSel = now;
  keepSelected(now);
}
function keepSelected(id) {
  selected = id;
  try {
    if (id) localStorage.setItem("cn-sel", id);
    else localStorage.removeItem("cn-sel");
  } catch {
  }
  builtFrom2 = "";
}
function presetSlot(e, slot) {
  const button = html2`<button class="slot" title="tap: recall · hold: store">${slot}</button>`;
  let holdTimer = null;
  let stored = false;
  const stopHolding = () => {
    if (holdTimer !== null) clearTimeout(holdTimer);
    holdTimer = null;
    button.classList.remove("holding");
  };
  const store = () => {
    stopHolding();
    stored = true;
    message({ preset: { id: e.id, slot, op: "store" } });
    button.classList.add("flash");
    setTimeout(() => button.classList.remove("flash"), 300);
  };
  button.onpointerdown = (ev) => {
    ev.preventDefault();
    stored = false;
    button.classList.add("holding");
    holdTimer = setTimeout(store, HOLD_MS);
  };
  button.onpointerup = () => {
    const wasHeld = holdTimer !== null;
    stopHolding();
    if (wasHeld && !stored) message({ preset: { id: e.id, slot, op: "recall" } });
  };
  button.onpointerleave = button.onpointercancel = stopHolding;
  button.oncontextmenu = (ev) => ev.preventDefault();
  return button;
}
function stripHead(e) {
  const slots = [];
  for (let k = 1; k <= PRESET_SLOTS; k++) {
    slots.push(presetSlot(e, k));
    if (k === 7) slots.push(html2`<button class="rnd" title="new floats, colours and points within their ranges" onclick=${() => message({ randomize: e.id })}>🎲</button>`);
  }
  slots.push(html2`<button class="reset" title="the patch's own values, nothing follows the beat" onclick=${() => message({ reset: e.id })}>reset</button>`);
  return html2`<div class="shead">
    <div class="sname">
      <div class="sline"><b>${nameOf(e.id)}</b><span class="skind">${e.kind}</span><span class="scost"></span></div>
      ${settings(e, false)}
    </div>
    <div class="slots">${slots}</div>
    ${e.edit ? html2`<a class="sbtn" href=${e.edit} target="_blank">edit ↗</a>` : null}
    <button class="sbtn" onclick=${() => select(null)}>✕</button>
    ${settingsOpen ? settings(e, true) : null}
  </div>`;
}
function noControls(e) {
  if (e.kind !== "cables") return "No controls.";
  if (!e.paramsKnown) return "Its variables show here once it has loaded (cue it).";
  return "No controls: this patch has no variables. Add them in the editor (Ops.Vars.VarSetNumber / Bool / String) and read them where needed.";
}
function buildStrip(box, e) {
  stopEditing();
  const faders = [];
  const others = [];
  for (const p of e.params ?? []) {
    const c = control(e, p);
    c.dataset.name = p.name;
    if (hasFader(p)) faders.push(c);
    else {
      c.classList.add("other", p.kind);
      others.push(c);
    }
  }
  box.replaceChildren(stripHead(e), html2`<div class="faders">${faders}${others}</div>`);
  if (!(e.params ?? []).some((p) => p.name !== AUDIO)) box.append(html2`<p class="dim">${noControls(e)}</p>`);
}
function builtFromOf(s, e) {
  const l = layout();
  const follows = (e.params ?? []).map((p) => followText(e.anims?.[p.name]));
  const scene = [e.id, l.names[e.id], settingsOpen, restartOf(l, e), l.cap[e.id], l.scale[e.id], l.vis, s.active];
  const controls = [e.params, e.paramsKnown, e.images ?? null, s.mes[s.active]?.size ?? ""];
  return JSON.stringify([follows, scene, controls]);
}
function renderStrip(s) {
  const box = byId("strip");
  const e = s.entries.find((x) => x.id === selected);
  for (const b of byId("grid").querySelectorAll(".selb")) b.classList.toggle("on", b.dataset.sel === selected);
  if (!e) {
    box.hidden = true;
    builtFrom2 = "";
    if (!byId("flyfollow").hidden) closeFlyout();
    return;
  }
  box.hidden = false;
  const from = builtFromOf(s, e);
  if (from !== builtFrom2) {
    builtFrom2 = from;
    buildStrip(box, e);
  }
  const cost = box.querySelector(".scost");
  cost.textContent = cost.title = costText(e);
  for (const c of box.querySelectorAll(".ctrl")) {
    const p = (e.params ?? []).find((q) => q.name === c.dataset.name);
    if (!p || c.dataset.name === editing) continue;
    c.sync(e.animValues?.[p.name] ?? e.values?.[p.name] ?? p.default, e.hues?.[p.name]);
  }
  box.querySelectorAll(".slots .slot").forEach((b, k) => b.classList.toggle("full", !!e.presets?.[k]));
}

// src/ui/operate/grid.ts
function follow(id) {
  if (selected !== id) select(id);
}
function buttonTop(e, row, number) {
  const cap = layout().cap[e.id];
  const scale = layout().scale[e.id];
  const shownNumber = number === void 0 ? null : row === "pgm" ? `⌃${number}` : `${number}`;
  return html2`<span class="num">
    ${shownNumber}
    ${e.note ? html2`<span class="note" title=${e.note}></span>` : null}
    ${cap ? html2`<span class="capb">${cap.fps}/s${cap.blend ? " ⇢" : ""}</span>` : null}
    ${scale ? html2`<span class="capb">${scale.div === 2 ? "½" : "¼"}</span>` : null}
  </span>`;
}
function keyHalves(e, row) {
  const key = keyIndex(row);
  const arm = (ev) => {
    ev.stopPropagation();
    act("keyarm", { key, id: e.id });
    follow(e.id);
  };
  const go = (ev) => {
    ev.stopPropagation();
    act("keyauto", { key });
    follow(e.id);
  };
  return html2`<div class="halves"><span class="arm" onclick=${arm}></span><span class="go" onclick=${go}></span></div>`;
}
function sceneButton(e, row, number) {
  const thumb = e.thumb && row === "pvw";
  const press = () => {
    if (isKeyRow(row)) act("keyarm", { key: keyIndex(row), id: e.id });
    else act(row === "pgm" ? "program" : "cue", { id: e.id });
    follow(e.id);
  };
  return html2`<button class=${classes("src", isKeyRow(row) ? "key" : row, thumb && "thumb")} style=${thumb ? `background-image: url("${e.thumb}");` : null}
      title=${nameOf(e.id)} data-id=${e.id} data-row=${row} onclick=${press}>
    ${buttonTop(e, row, number)}
    ${row !== "pgm" ? html2`<span class="label">${nameOf(e.id)}</span>` : null}
    <span class="ms"></span>
    <div class="cost"><span></span></div>
    ${isKeyRow(row) && !arranging ? keyHalves(e, row) : null}
  </button>`;
}
function bankButtons(me, banks, cols) {
  const shown = bankOf(me);
  return Array.from({ length: cols }, (_, k) => {
    if (k >= BANKS) return html2`<div></div>`;
    const name = bankName(me, k, banks[k]);
    return html2`<button class=${classes("bankb", k === shown && "on", !name && "none")} title=${name} onclick=${() => showBank(k)}>
      ${k + 1}${name ? html2`<small>${name}</small>` : null}
    </button>`;
  });
}
function selButtons(bank) {
  const entries = currentState().entries;
  return bank.map((i) => {
    if (i === null) return html2`<div></div>`;
    const id = entries[i].id;
    return html2`<button class="selb" title=${nameOf(id)} data-sel=${id} onclick=${() => select(selected === id ? null : id)}>SEL</button>`;
  });
}
var sceneOrder = [];
function buildGrid(me) {
  const l = layout();
  const entries = currentState().entries;
  const rows = rowsOf(me);
  const banks = banksOf(me);
  const cols = columnsOf(me);
  const bank = banks[bankOf(me)];
  const scrolled = document.querySelector(".gridwrap")?.scrollLeft ?? 0;
  byId("strip").style.setProperty("--cols", String(cols));
  const tracks = ["34px", "5px", "42px"];
  const labels = [html2`<div class="rl">BANK</div>`, html2`<div class="rule"></div>`, html2`<div class="rl sel">SEL</div>`];
  const cells = [...bankButtons(me, banks, cols), html2`<div class="rule all"></div>`, ...selButtons(bank)];
  sceneOrder = bank.filter((i) => i !== null && visible(l, me, "pvw", entries[i]));
  for (const row of rows) {
    if (row === "pgm" && rows[0] !== "pgm") {
      for (let k = 0; k < cols; k++) cells.push(html2`<div class="rowgap"></div>`);
      labels.push(html2`<div class="rowgap"></div>`);
      tracks.push("4px");
    }
    labels.push(html2`<div class="rl">${rowLabel(row)}</div>`);
    tracks.push(isKeyRow(row) ? "48px" : "76px");
    for (const i of bank) {
      if (i === null || !visible(l, me, row, entries[i])) {
        cells.push(html2`<div class="cell"><div class="empty"></div></div>`);
        continue;
      }
      const n = sceneOrder.indexOf(i) + 1;
      const numbered = !isKeyRow(row) && n > 0 && n <= 9;
      cells.push(html2`<div class="cell">${sceneButton(entries[i], row, numbered ? n : void 0)}</div>`);
    }
  }
  const grid = html2`<div class="grid" style=${{ gridTemplateColumns: `repeat(${cols}, minmax(0, 1fr))`, minWidth: `${cols * 78 - 6}px`, gridTemplateRows: tracks.join(" ") }}>
    ${cells}
  </div>`;
  const wrap = html2`<div class="gridwrap">${grid}</div>`;
  byId("labels").style.gridTemplateRows = tracks.join(" ");
  byId("labels").replaceChildren(...labels);
  swipeBetweenBanks(wrap);
  byId("grid").replaceChildren(wrap);
  wrap.scrollLeft = scrolled;
}
function swipeBetweenBanks(wrap) {
  let from = null;
  wrap.addEventListener(
    "touchstart",
    (ev) => {
      const t = ev.touches[0];
      const allFit = wrap.scrollWidth <= wrap.clientWidth + 2;
      from = ev.touches.length === 1 && allFit ? { x: t.clientX, y: t.clientY } : null;
    },
    { passive: true }
  );
  wrap.addEventListener("touchend", (ev) => {
    if (!from) return;
    const t = ev.changedTouches[0];
    const dx = t.clientX - from.x;
    const dy = t.clientY - from.y;
    from = null;
    if (Math.abs(dx) < 80 || Math.abs(dx) < 2 * Math.abs(dy)) return;
    ev.preventDefault();
    const s = currentState();
    showBank(bankOf(s.mes[s.active]) + (dx < 0 ? 1 : -1));
  });
}
function keyTally(button, me, row, id) {
  const key = me.keys[keyIndex(row)];
  const current = key?.src === id && (key.tie || key.on || key.level > 0);
  const onAir2 = current && key.level > 0;
  button.classList.toggle("on", current);
  button.classList.toggle("air", onAir2);
  button.classList.toggle("armed", current && key.tie);
  const halves = button.querySelector(".halves");
  if (!halves || !current) return;
  const [secondary, primary] = halves.children;
  secondary.textContent = key.tie ? "✕ disarm" : "off with take";
  primary.textContent = onAir2 ? "OFF" : "TO PGM";
  secondary.dataset.short = key.tie ? "✕" : "take";
  primary.dataset.short = onAir2 ? "OFF" : "PGM";
}
function tally(s, me) {
  const mixing = me.mix !== null && me.mix !== void 0;
  const byIdOf = new Map(s.entries.map((e) => [e.id, e]));
  const periodMs = me.timing?.periodMs ?? 1e3 / 50;
  const caps = layout().cap;
  for (const button of byId("grid").querySelectorAll(".src")) {
    const row = button.dataset.row;
    const id = button.dataset.id;
    showCost(button, byIdOf.get(id), periodMs, caps[id]);
    if (row === "pgm") button.classList.toggle("on", id === me.pgm?.name);
    else if (row === "pvw") {
      button.classList.toggle("on", id === me.pvw?.name);
      button.classList.toggle("mixing", mixing);
    } else keyTally(button, me, row, id);
  }
}

// src/ui/operate/slots.ts
var COLUMN_COUNTS = [8, 10, 12, 16];
var resetAsked = false;
function saveSlots(me, slots, cols = columnsOf(me)) {
  const l = layout();
  const own = l.banks[me.name];
  const all = slots.map((bank, k) => [...bank, ...(own?.slots?.[k] ?? []).slice(bank.length)]);
  saveLayout({ ...l, banks: { ...l.banks, [me.name]: { cols, slots: all, ...own?.names && { names: own.names } } } });
}
function setColumns(me, cols) {
  saveSlots(me, slotIds(me), cols);
}
function scenesBeyond(me) {
  const entries = currentState().entries;
  const own = layout().banks[me.name]?.slots ?? [];
  return own.flatMap((bank) => bank.slice(columnsOf(me))).filter((id) => id !== null && entries.some((e) => e.id === id)).length;
}
function nameBank(me, n, name) {
  const l = layout();
  const own = l.banks[me.name] ?? { cols: 8 };
  const names = Array.from({ length: BANKS }, (_, k) => k === n ? name : own.names?.[k] ?? "");
  saveLayout({ ...l, banks: { ...l.banks, [me.name]: { ...own, names } } });
}
function placed(old, id, from, to) {
  const slots = old.map((bank2) => [...bank2]);
  if (from) slots[from.bank][from.column] = null;
  if (!to) return slots;
  const bank = slots[to.bank];
  if (bank[to.column] !== null) {
    let gap = from?.bank === to.bank ? from.column : bank.indexOf(null, to.column);
    if (gap < 0) gap = bank.lastIndexOf(null, to.column);
    if (gap < 0) {
      const next = [...slots.slice(to.bank + 1), ...slots.slice(0, to.bank)].find((b) => b.includes(null));
      if (!next) return null;
      gap = bank.length - 1;
      next[next.indexOf(null)] = bank[gap];
    }
    bank.splice(gap, 1);
    bank.splice(to.column, 0, null);
  }
  bank[to.column] = id;
  return slots;
}
function putScene(me, id, from, to) {
  const slots = placed(slotIds(me), id, from, to);
  if (slots) saveSlots(me, slots);
  else redraw();
}
function resetBanks(me) {
  const l = layout();
  const entries = currentState().entries;
  const own = {};
  for (const [row, ids] of Object.entries(l.vis[me.name] ?? {})) own[row] = Object.fromEntries(Object.entries(ids).filter(([, on]) => on));
  const vis = { ...l.vis, [me.name]: own };
  for (const e of entries) {
    if (rowsOf(me).some((row) => visible({ ...l, vis }, me, row, e))) continue;
    for (const row of ["pvw", "pgm"]) (own[row] ??= {})[e.id] = true;
  }
  const { slots: _dropped, ...rest } = l.banks[me.name] ?? {};
  rest.cols = COLUMN_COUNTS.find((n) => n >= columnsOf(me) && n * BANKS >= entries.length) ?? 16;
  saveLayout({ ...l, vis, banks: { ...l.banks, [me.name]: rest } });
}
function pressReset(me) {
  if (resetAsked) {
    resetBanks(me);
    return;
  }
  resetAsked = true;
  buildArrange(me);
  setTimeout(() => {
    resetAsked = false;
    if (!byId("arrange").hidden) buildArrange(me);
  }, 4e3);
}

// src/ui/operate/arrange.ts
var drag = null;
function tools(me) {
  const cols = columnsOf(me);
  const beyond = scenesBeyond(me);
  let note = "";
  if (beyond) note = `${beyond} ${beyond === 1 ? "patch" : "patches"} further right not shown: more columns bring them back`;
  else if (cols > 8) note = "the APC has the first 8 (blue line)";
  const picked = currentState().entries.find((e) => e.id === selected);
  return html2`<div class="tools">
    <span>banks of <b>${me.name}</b></span>
    <span>columns</span>
    <div class="mseg">${COLUMN_COUNTS.map((n) => html2`<button class=${n === cols ? "on" : null} onclick=${() => setColumns(me, n)}>${n}</button>`)}</div>
    <span>${note}</span>
    ${picked ? html2`<div class="rowsof"><b>${nameOf(picked.id)}</b>${rowButtons(me, picked)}</div>` : null}
  </div>`;
}
function rowsBadge(me, e) {
  const l = layout();
  const on = ["pvw", ...rowsOf(me).filter(isKeyRow)].filter((row) => visible(l, me, row, e));
  if (on.length === 1 && on[0] === "pvw") return "";
  if (!on.length) return "off";
  return on.map((row) => row === "pvw" ? "PGM" : "K" + row.slice(3)).join(" ");
}
function tile(me, e, at, extra = false) {
  const badge = rowsBadge(me, e);
  const picture = e.thumb ? `background-image: url("${e.thumb}");` : null;
  return html2`<div class=${classes("tile", e.id === selected && "sel", extra)} style=${picture} data-id=${e.id} title=${nameOf(e.id)}
      data-l=${at?.bank ?? null} data-k=${at?.column ?? null} onpointerdown=${(ev) => dragTile(ev, me, e, at)}>
    <span>${nameOf(e.id)}</span>
    ${badge ? html2`<i class=${badge === "off" ? "off" : null}>${badge}</i>` : null}
  </div>`;
}
function freePlace(me, at, extra) {
  const put = () => {
    if (selected) putScene(me, selected, null, at);
  };
  return html2`<div class=${classes("tile free", extra)} data-l=${at.bank} data-k=${at.column} onclick=${put}></div>`;
}
function bankRow(me, bank, n) {
  const entries = currentState().entries;
  const cols = columnsOf(me);
  const name = nameField("bname", layout().banks[me.name]?.names?.[n] ?? "", groupsOf(bank) || "name", (v) => nameBank(me, n, v));
  const places = bank.map((i, column) => {
    const at = { bank: n, column };
    const apcEnd = column === 7 && cols > 8 && "apcend";
    return i !== null ? tile(me, entries[i], at, apcEnd) : freePlace(me, at, apcEnd);
  });
  return html2`<div class="lrow" style=${{ gridTemplateColumns: `34px minmax(90px, 1.4fr) repeat(${cols}, minmax(0, 1fr))` }}>
    <button class=${n === bankOf(me) ? "on" : null} title="show this bank" onclick=${() => showBank(n)}>${n + 1}</button>
    ${name}
    ${places}
  </div>`;
}
function gallery(me, inBanks) {
  const { entries, groups } = currentState();
  const stock = (groups ?? []).flatMap((group, g) => {
    const of = columns(g);
    if (!of.length) return [];
    return [html2`<h5>${group.name}</h5>`, ...of.map((i) => tile(me, entries[i], null, inBanks.has(i) && "placed"))];
  });
  const reset = resetAsked ? html2`<button class="resetall sure" onclick=${() => pressReset(me)}>REALLY RESET?<small>the banks of ${me.name} are arranged anew, group by group</small></button>` : html2`<button class="resetall" onclick=${() => pressReset(me)}>RESET<small>put ALL patches into the banks</small></button>`;
  return html2`<div class="gallery"><div class="stock">${stock}</div>${reset}</div>`;
}
function buildArrange(me) {
  const banks = banksOf(me);
  const rows = banks.map((bank, n) => bankRow(me, bank, n));
  morphChildren(byId("arrange"), [tools(me), ...rows, gallery(me, new Set(banks.flat()))]);
}
function dragTile(ev, me, e, from) {
  ev.preventDefault();
  const dragged = ev.currentTarget;
  const start2 = { x: ev.clientX, y: ev.clientY };
  const startRect = dragged.getBoundingClientRect();
  const box = byId("arrange");
  const stock = box.querySelector(".stock");
  const old = slotIds(me);
  const places = [...box.querySelectorAll(".lrow .tile")].map((t) => ({
    tile: t,
    bank: Number(t.dataset.l),
    column: Number(t.dataset.k),
    rect: t.getBoundingClientRect()
  }));
  const placeAt = (p) => places.find((c) => c.bank === p.bank && c.column === p.column);
  const scrollTop = box.scrollTop;
  const scrolled = () => box.scrollTop - scrollTop;
  let ghost = null;
  let hole = null;
  let to;
  drag = { id: e.id };
  const target = (m) => {
    const y = m.clientY + scrolled();
    const first = places[0].rect;
    const last = places.at(-1).rect;
    if (y >= first.top - 8 && y <= last.bottom + 4 && m.clientX >= first.left - 8 && m.clientX <= last.right + 8) {
      const distance = (c) => Math.hypot(m.clientX - (c.rect.left + c.rect.right) / 2, 3 * (y - (c.rect.top + c.rect.bottom) / 2));
      const nearest = places.reduce((a, c) => distance(c) < distance(a) ? c : a);
      return { bank: nearest.bank, column: nearest.column };
    }
    const s = stock.getBoundingClientRect();
    const overStock = m.clientX >= s.left && m.clientX <= s.right && m.clientY >= s.top && m.clientY <= s.bottom;
    return from && overStock ? null : void 0;
  };
  const preview = () => {
    const now = to === void 0 ? old : placed(old, e.id, from, to);
    stock.classList.toggle("over", to === null);
    hole.hidden = !to || !now;
    if (to) {
      const r = placeAt(to).rect;
      Object.assign(hole.style, { left: r.left + "px", top: r.top - scrolled() + "px", width: r.width + "px", height: r.height + "px" });
    }
    const free = [];
    (now ?? old).forEach(
      (bank, n) => bank.forEach((id, column) => {
        const isTheDrop = to && now && n === to.bank && column === to.column;
        if (id !== null && !isTheDrop) free.push({ id, bank: n, column });
      })
    );
    const takeNearest = (id, p) => {
      const distance = (q) => Math.abs(q.bank - p.bank) * 100 + Math.abs(q.column - p.column);
      const candidates = free.filter((q) => q.id === id).sort((a, b) => distance(a) - distance(b));
      if (!candidates.length) return null;
      free.splice(free.indexOf(candidates[0]), 1);
      return candidates[0];
    };
    for (const p of places) {
      const id = old[p.bank][p.column];
      if (id === null) continue;
      if (from && p.bank === from.bank && p.column === from.column) {
        p.tile.style.opacity = to === void 0 ? "" : "0";
        continue;
      }
      const goesTo = takeNearest(id, p);
      const r = goesTo && placeAt(goesTo).rect;
      p.tile.style.transform = r ? `translate(${r.left - p.rect.left}px, ${r.top - p.rect.top}px)` : "";
    }
  };
  const move = (m) => {
    if (!ghost) {
      if (Math.hypot(m.clientX - start2.x, m.clientY - start2.y) < 8) return;
      ghost = dragged.cloneNode(true);
      ghost.classList.add("ghost");
      ghost.style.width = startRect.width + "px";
      hole = html2`<div class="hole" hidden></div>`;
      document.body.append(hole, ghost);
      document.body.classList.add("dragging");
    }
    ghost.style.left = m.clientX - (start2.x - startRect.left) + "px";
    ghost.style.top = m.clientY - (start2.y - startRect.top) + "px";
    const now = target(m);
    if (JSON.stringify(now) === JSON.stringify(to)) return;
    to = now;
    preview();
  };
  const end = (m) => {
    document.removeEventListener("pointermove", move);
    document.removeEventListener("pointerup", end);
    document.removeEventListener("pointercancel", end);
    document.body.classList.remove("dragging");
    stock.classList.remove("over");
    drag = null;
    rebuild();
    if (!ghost) {
      if (m.type === "pointerup") select(e.id);
      else redraw();
      return;
    }
    ghost.remove();
    hole.remove();
    if (m.type === "pointerup" && to !== void 0) putScene(me, e.id, from, to);
    else redraw();
  };
  document.addEventListener("pointermove", move);
  document.addEventListener("pointerup", end);
  document.addEventListener("pointercancel", end);
}

// src/ui/operate/beat.ts
var BANDS2 = ["bass", "mid", "high", "all"];
var beatAt = null;
var updateBeat = null;
function say(m) {
  message({ beat: m });
}
function setOptions(menu, options, value) {
  menu.replaceChildren(...options.map(([v, label]) => html2`<option value=${v}>${label}</option>`));
  menu.value = value;
}
function beatDots() {
  const dots = html2`<span class="dots"><i></i><i></i><i></i><i></i></span>`;
  const tick = () => {
    const now = beatAt && beatAt.beat != null && beatAt.bpm != null ? beatAt.beat + (performance.now() - beatAt.t) / 6e4 * beatAt.bpm : null;
    [...dots.children].forEach((dot, k) => {
      const lit = now != null && Math.floor((now % 4 + 4) % 4) === k && now - Math.floor(now) < 0.6;
      dot.classList.toggle("lit", lit);
    });
    requestAnimationFrame(tick);
  };
  tick();
  return dots;
}
function timeSlider(box, name, title, max) {
  const range = html2`<input type="range" min="0" max="1" step="0.005" title=${title}>`;
  const value = html2`<b></b>`;
  const seconds = () => Math.max(1e-3, max * Number(range.value) ** 3);
  const milliseconds = (s) => `${Math.round(s * 1e3)} ms`;
  range.oninput = () => {
    value.textContent = milliseconds(seconds());
    say(name === "attack" ? { attack: seconds() } : { release: seconds() });
  };
  box.append(name, range, value);
  return (s) => {
    if (document.activeElement !== range) {
      range.value = String(Math.cbrt(s / max));
      fillTrack(range);
    }
    value.textContent = milliseconds(s);
  };
}
function tempoSays(b) {
  if (!b.auto) return "set by hand (TAP or typed): “auto” follows the sound again";
  if (!b.input) return "choose a sound input below, or TAP";
  if (b.error || b.silent) return "no sound to follow";
  if (b.bpm == null) return "listening: the first tempo takes about 4 seconds of music";
  if (b.confidence < 0.15) return "keeps the tempo: no clear beat right now";
  return `follows the sound (${Math.round(b.confidence * 100)} % sure)`;
}
function channelOptions(n, current) {
  const options = [["", "all"]];
  for (let k = 1; k <= n; k++) options.push([`${k}`, `${k}`]);
  for (let k = 1; k < n; k += 2) options.push([`${k}-${k + 1}`, `${k} + ${k + 1}`]);
  if (!options.some(([v]) => v === current)) options.push([current, current]);
  return options;
}
function buildBeat() {
  const panel = byId("flybeat");
  const button = (text, title, m) => html2`<button title=${title} onclick=${() => say(m())}>${text}</button>`;
  const tempo = html2`<button class="bpm" title="tempo, sound input, attack and release">–</button>`;
  tempo.onclick = () => {
    if (openFlyout(panel, tempo)) say({ look: true });
  };
  const tap = html2`<button title="tap along: sets the tempo (from 4 taps on it turns auto off)">TAP</button>`;
  tap.onpointerdown = (ev) => {
    ev.preventDefault();
    say({ tap: true });
  };
  byId("beat").replaceChildren(beatDots(), tempo, tap);
  const bpm = html2`<input type="number" min="20" max="400" step="any" inputmode="decimal" title="the tempo, beats a minute (a typed one turns auto off)">`;
  bpm.onchange = () => {
    if (Number(bpm.value) >= 20) say({ bpm: Number(bpm.value) });
    bpm.blur();
  };
  const auto = button("auto", "the tempo follows the sound", () => ({ auto: !auto.classList.contains("on") }));
  const tempoRow = html2`<div class="tempo">
    ${bpm}
    ${button("÷2", "half the tempo", () => ({ scale: 0.5 }))}
    ${button("×2", "twice the tempo", () => ({ scale: 2 }))}
    ${button("1 = now", "now is the one (beat 1)", () => ({ resync: true }))}
    ${auto}
  </div>`;
  const levels = html2`<div class="levels">${BANDS2.map((band) => html2`<span><i></i><b>${band}</b></span>`)}</div>`;
  const input = html2`<select></select>`;
  const channels = html2`<select></select>`;
  input.onchange = () => say({ input: input.value, channels: "" });
  channels.onchange = () => say({ channels: channels.value });
  const listen = html2`<div class="listen">input${input}channels${channels}</div>`;
  const showAttack = timeSlider(listen, "attack", "how fast animated values go up", 1);
  const showRelease = timeSlider(listen, "release", "how fast they go down again", 3);
  const error = html2`<div class="err"></div>`;
  const says = html2`<div class="says"></div>`;
  panel.replaceChildren(html2`<h4>Tempo</h4>`, tempoRow, says, html2`<h4>Sound</h4>`, levels, listen, error);
  let offered = "";
  return (b) => {
    tempo.textContent = b.bpm == null ? "– bpm" : b.bpm.toFixed(1);
    const deaf = b.auto && b.input && (b.error || b.silent);
    tempo.className = classes("bpm", !!deaf && "deaf", !b.auto && "hand");
    if (panel.hidden) return;
    if (document.activeElement !== bpm) bpm.value = b.bpm == null ? "" : b.bpm.toFixed(1);
    auto.classList.toggle("on", b.auto);
    [...levels.children].forEach((level, k) => {
      level.children[0].style.height = `${Math.round(b.levels[k] * 100)}%`;
    });
    showAttack(b.attack);
    showRelease(b.release);
    const silentText = `“${b.input}” is silent: is something playing into it? macOS must also allow the terminal the microphone (System Settings › Privacy & Security › Microphone).`;
    error.textContent = b.error ?? (b.silent ? silentText : "");
    says.textContent = tempoSays(b);
    const devicesNow = JSON.stringify([b.devices, b.input, b.channels]);
    if (devicesNow === offered) return;
    offered = devicesNow;
    const known = b.devices.some((d) => d.name === b.input);
    const inputs = [["", "none"], ...b.devices.map((d) => [d.name, d.name])];
    if (b.input && !known) inputs.push([b.input, b.input + " (not there)"]);
    setOptions(input, inputs, b.input);
    const channelCount = b.devices.find((d) => d.name === b.input)?.channels ?? 0;
    setOptions(channels, channelOptions(channelCount, b.channels), b.channels);
  };
}
function renderBeat(b) {
  if (!b) return;
  updateBeat ??= buildBeat();
  beatAt = { beat: b.beat, bpm: b.bpm, t: performance.now() };
  updateBeat(b);
}

// src/ui/operate/master.ts
var SEND_EVERY_MS = 50;
var dragging = false;
var draggedTo = 1;
var sentAt = 0;
var sendTimer;
function sendBrightness() {
  sentAt = Date.now();
  act("brightness", { value: draggedTo });
}
function dragBrightness(v) {
  draggedTo = v;
  renderBrightness(v);
  clearTimeout(sendTimer);
  const wait = SEND_EVERY_MS - (Date.now() - sentAt);
  if (wait <= 0) sendBrightness();
  else sendTimer = setTimeout(sendBrightness, wait);
}
var brightness = fader(0, 1, 1, dragBrightness, (held) => dragging = held);
byId("master").append(brightness, html2`<span class="fn"></span>`);
function renderBrightness(v) {
  const shown = dragging ? draggedTo : v;
  if (!dragging) brightness.show(v);
  byId("brightval").textContent = `${Math.round(shown * 100)}%`;
  byId("master").classList.toggle("low", shown < 0.995);
}
function renderController(c) {
  byId("apc").hidden = !c?.device;
  if (c?.device) byId("apcinfo").textContent = `· ${c.me} · bank ${c.bank}`;
}
function markFader(box, f, n) {
  const hardware = box.querySelector(".hw");
  const number = box.querySelector(".fn");
  hardware.hidden = f?.hw == null || f.caught;
  hardware.style.setProperty("--hw", String(f?.hw ?? 0));
  number.textContent = f ? `fader ${n}` : "";
  number.classList.toggle("caught", !!f?.caught);
}
function renderFaders(c) {
  const playsThisScene = c?.device && c.sel === selected;
  byId("strip").querySelectorAll(".vert").forEach((box, k) => markFader(box, playsThisScene && k < 8 ? c.faders[k] : null, k + 1));
  markFader(byId("master"), c?.device ? c.faders[8] : null, 9);
}

// src/ui/operate/more.ts
var AUTOMIX_BEATS = [0, 8, 16, 32, 64];
function keyLayer(key, k) {
  const status = key.level > 0 ? html2`<span class="state air">ON AIR</span>` : key.tie ? html2`<span class="state armed">ARMED</span>` : null;
  return html2`<div class="keylayer">
    <div class="title">KEY ${k + 1} · <b>${key.src ? nameOf(key.src) : "no source"}</b>${status}</div>
    <div class="bar"><div style=${{ width: `${key.level * 100}%` }}></div></div>
    <div class="rate">
      <button onclick=${() => act("keyrate-", { key: k })}>−</button>
      <div class="val">${key.rate.toFixed(2)} s</div>
      <button onclick=${() => act("keyrate+", { key: k })}>+</button>
    </div>
  </div>`;
}
function renderKeys(me) {
  morphChildren(byId("keylayers"), (me.keys ?? []).map(keyLayer));
}
function renderMore(s, me) {
  byId("rate").textContent = byId("autorate").textContent = `${me.rate.toFixed(2)} s`;
  for (const button of byId("automix").querySelectorAll("button")) button.classList.toggle("on", Number(button.dataset.beats) === me.automix);
  byId("reloadpgm").classList.toggle("on", s.reloadPgm);
  byId("reloadpgm").hidden = !s.editor && !s.entries.some((e) => e.kind !== "cables");
  byId("ontop").classList.toggle("on", s.onTop);
  byId("ontop").hidden = !s.multiview;
  const log = byId("log");
  const atEnd = log.scrollTop + log.clientHeight >= log.scrollHeight - 4;
  const text = s.log.join("\n");
  if (log.textContent === text) return;
  log.textContent = text;
  if (atEnd) log.scrollTop = log.scrollHeight;
}
byId("ratedn").onclick = () => act("rate-");
byId("rateup").onclick = () => act("rate+");
byId("reloadpgm").onclick = () => act("reloadpgm");
byId("ontop").onclick = () => act("ontop");
byId("automix").append(
  ...AUTOMIX_BEATS.map((n) => html2`<button data-beats=${n} onclick=${() => act("automix", { value: n })}>${n ? `${n} beats` : "off"}</button>`)
);
byId("output").onclick = () => act("output");
byId("fullscreen").onclick = () => act("fullscreen");
byId("rescan").onclick = () => act("rescan");
byId("more").onclick = () => {
  if (state) renderHealth(state);
  openFlyout(byId("flymore"), byId("more"));
};

// src/ui/operate/awake.ts
var SILENT_VIDEO = "data:video/mp4;base64,AAAAIGZ0eXBpc29tAAACAGlzb21pc28yYXZjMW1wNDEAAAjBbW9vdgAAAGxtdmhkAAAAAAAAAAAAAAAAAAAfQAACcQAAAQAAAQAAAAAAAAAAAAAAAAEAAAAAAAAAAAAAAAAAAAABAAAAAAAAAAAAAAAAAABAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAwAAAtN0cmFrAAAAXHRraGQAAAADAAAAAAAAAAAAAAABAAAAAAACcQAAAAAAAAAAAAAAAAAAAAAAAAEAAAAAAAAAAAAAAAAAAAABAAAAAAAAAAAAAAAAAABAAAAAAEAAAABAAAAAAAAkZWR0cwAAABxlbHN0AAAAAAAAAAEAAnEAAAAAAAABAAAAAAJLbWRpYQAAACBtZGhkAAAAAAAAAAAAAAAAAABAAAAFAABVxAAAAAAALWhkbHIAAAAAAAAAAHZpZGUAAAAAAAAAAAAAAABWaWRlb0hhbmRsZXIAAAAB9m1pbmYAAAAUdm1oZAAAAAEAAAAAAAAAAAAAACRkaW5mAAAAHGRyZWYAAAAAAAAAAQAAAAx1cmwgAAAAAQAAAbZzdGJsAAAAunN0c2QAAAAAAAAAAQAAAKphdmMxAAAAAAAAAAEAAAAAAAAAAAAAAAAAAAAAAEAAQABIAAAASAAAAAAAAAABFExhdmM2My4xLjEwMSBsaWJ4MjY0AAAAAAAAAAAAAAAAGP//AAAAMGF2Y0MBQsAK/+EAF2dCwArZBCbARAAAAwAEAAADAAg8SJkgAQAGaMuAZSyAAAAAEHBhc3AAAAABAAAAAQAAABRidHJ0AAAAAAAAAVIAAAAAAAAAGHN0dHMAAAAAAAAAAQAAABQAAEAAAAAAFHN0c3MAAAAAAAAAAQAAAAEAAAAoc3RzYwAAAAAAAAACAAAAAQAAAAoAAAABAAAAAgAAAAEAAAABAAAAZHN0c3oAAAAAAAAAAAAAABQAAAKPAAAACgAAAAsAAAAKAAAACgAAAAoAAAAKAAAACgAAAAoAAAAKAAAACgAAAAoAAAAKAAAACgAAAAoAAAAKAAAACgAAAAoAAAAKAAAACgAAADxzdGNvAAAAAAAAAAsAAAo8AAANKgAADVAAAA16AAANpAAADc4AAA34AAAOHgAADkgAAA5yAAAOnAAABRl0cmFrAAAAXHRraGQAAAADAAAAAAAAAAAAAAACAAAAAAACcQAAAAAAAAAAAAAAAAEBAAAAAAEAAAAAAAAAAAAAAAAAAAABAAAAAAAAAAAAAAAAAABAAAAAAAAAAAAAAAAAAAAkZWR0cwAAABxlbHN0AAAAAAAAAAEAAnEAAAAEAAABAAAAAASRbWRpYQAAACBtZGhkAAAAAAAAAAAAAAAAAAAfQAACdQBVxAAAAAAALWhkbHIAAAAAAAAAAHNvdW4AAAAAAAAAAAAAAABTb3VuZEhhbmRsZXIAAAAEPG1pbmYAAAAQc21oZAAAAAAAAAAAAAAAJGRpbmYAAAAcZHJlZgAAAAAAAAABAAAADHVybCAAAAABAAAEAHN0YmwAAAB+c3RzZAAAAAAAAAABAAAAbm1wNGEAAAAAAAAAAQAAAAAAAAAAAAEAEAAAAAAfQAAAAAAANmVzZHMAAAAAA4CAgCUAAgAEgICAF0AVAAAAAAAfQAAAAQEFgICABRWIVuUABoCAgAECAAAAFGJ0cnQAAAAAAAAfQAAAAQEAAAAgc3R0cwAAAAAAAAACAAAAnQAABAAAAAABAAABAAAAAFhzdHNjAAAAAAAAAAYAAAABAAAATwAAAAEAAAACAAAAAQAAAAEAAAADAAAABwAAAAEAAAAEAAAACAAAAAEAAAAIAAAABwAAAAEAAAAJAAAACAAAAAEAAAKMc3RzegAAAAAAAAAAAAAAngAAABMAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAAQHN0Y28AAAAAAAAADAAACPEAAA0mAAANNAAADVoAAA2EAAANrgAADdgAAA4CAAAOKAAADlIAAA58AAAOpgAAABpzZ3BkAQAAAHJvbGwAAAACAAAAAf//AAAAHHNiZ3AAAAAAcm9sbAAAAAEAAACeAAAAAQAAAGF1ZHRhAAAAWW1ldGEAAAAAAAAAIWhkbHIAAAAAAAAAAG1kaXJhcHBsAAAAAAAAAAAAAAAALGlsc3QAAAAkqXRvbwAAABxkYXRhAAAAAQAAAABMYXZmNjMuMS4xMDEAAAAIZnJlZQAABd1tZGF03ABMYXZjNjMuMS4xMDEAAjBADgEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwAAAnAGBf//bNxF6b3m2Ui3lizYINkj7u94MjY0IC0gY29yZSAxNjUgcjMyMjIgYjM1NjA1YSAtIEguMjY0L01QRUctNCBBVkMgY29kZWMgLSBDb3B5bGVmdCAyMDAzLTIwMjUgLSBodHRwOi8vd3d3LnZpZGVvbGFuLm9yZy94MjY0Lmh0bWwgLSBvcHRpb25zOiBjYWJhYz0wIHJlZj0zIGRlYmxvY2s9MTowOjAgYW5hbHlzZT0weDE6MHgxMTEgbWU9aGV4IHN1Ym1lPTcgcHN5PTEgcHN5X3JkPTEuMDA6MC4wMCBtaXhlZF9yZWY9MSBtZV9yYW5nZT0xNiBjaHJvbWFfbWU9MSB0cmVsbGlzPTEgOHg4ZGN0PTAgY3FtPTAgZGVhZHpvbmU9MjEsMTEgZmFzdF9wc2tpcD0xIGNocm9tYV9xcF9vZmZzZXQ9LTIgdGhyZWFkcz0yIGxvb2thaGVhZF90aHJlYWRzPTEgc2xpY2VkX3RocmVhZHM9MCBucj0wIGRlY2ltYXRlPTEgaW50ZXJsYWNlZD0wIGJsdXJheV9jb21wYXQ9MCBjb25zdHJhaW5lZF9pbnRyYT0wIGJmcmFtZXM9MCB3ZWlnaHRwPTAga2V5aW50PTI1MCBrZXlpbnRfbWluPTEgc2NlbmVjdXQ9NDAgaW50cmFfcmVmcmVzaD0wIHJjX2xvb2thaGVhZD00MCByYz1jcmYgbWJ0cmVlPTEgY3JmPTUxLjAgcWNvbXA9MC42MCBxcG1pbj0wIHFwbWF4PTY5IHFwc3RlcD00IGlwX3JhdGlvPTEuNDAgYXE9MToxLjAwAIAAAAAXZYiEBfyYoAAhfycnJ1111111111114AAAAAGQZo4C/hGAAAAB0GaVAL+EYAAAAAGQZpgF/CMAAAABkGagBfwjAAAAAZBmqAX8IwAAAAGQZrAF/CMAAAABkGa4BfwjAAAAAZBmwAX8IwAAAAGQZsgF/CMARggBwAAAAZBm0AX8IwBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHAAAABkGbYBfwjAEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHAAAABkGbgBfwjAEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHAAAABkGboBfwjAEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHAAAABkGbwBfwjAEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHAAAABkGb4BfwjAEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcAAAAGQZoAF/CMARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcAAAAGQZogF/CMARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcAAAAGQZpAFvCMARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcAAAAGQZpgFfCMARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAc=";
var wakeLock = null;
var video = null;
function silentVideo() {
  const v = document.createElement("video");
  v.setAttribute("playsinline", "");
  v.loop = true;
  v.disableRemotePlayback = true;
  v.style.cssText = "position:fixed;left:0;bottom:0;width:1px;height:1px;opacity:.01;pointer-events:none";
  v.src = SILENT_VIDEO;
  document.body.append(v);
  return v;
}
async function stayAwake() {
  if (document.visibilityState === "hidden") return;
  if (navigator.wakeLock) {
    if (wakeLock && !wakeLock.released) return;
    try {
      wakeLock = await navigator.wakeLock.request("screen");
      return;
    } catch {
    }
  }
  if (!matchMedia("(pointer: coarse)").matches) return;
  video ??= silentVideo();
  if (video.paused) video.play().catch(() => {
  });
}
document.addEventListener("pointerup", stayAwake);
document.addEventListener("visibilitychange", stayAwake);

// src/ui/operate/main.ts
function gridBuiltFrom(s, me) {
  const scenes = s.entries.map((e) => e.id + (e.thumb ?? "") + (e.note ?? "") + e.restart).join("|");
  const parts = [s.active, arranging, arranging ? selected : "", bankOf(me), layoutText(layout()), (me.keys ?? []).length, JSON.stringify(s.groups), scenes];
  return parts.join("#");
}
function buildView(s, me) {
  const from = gridBuiltFrom(s, me);
  const renaming = document.activeElement?.classList.contains("bname");
  if (!needsBuild(from) || drag || renaming) return;
  built(from);
  if (arranging) buildArrange(me);
  else {
    buildGrid(me);
    byId("hint").textContent = "";
  }
}
function render(s) {
  syncSelected(s);
  settleLayout(s);
  renderMes(s);
  const me = s.mes[s.active];
  if (!me) return;
  byId("editall").hidden = !s.editor;
  byId("arrange").hidden = !arranging;
  byId("deck").hidden = byId("desk").hidden = arranging;
  buildView(s, me);
  const mixing = me.mix !== null && me.mix !== void 0;
  tally(s, me);
  renderKeys(me);
  renderBeat(s.beat);
  renderStrip(s);
  byId("arrangebtn").classList.toggle("on", arranging);
  byId("auto").classList.toggle("lit", mixing);
  byId("autobar").style.width = mixing ? `${me.mix * 100}%` : "0";
  renderBrightness(me.brightness ?? 1);
  renderController(s.controller);
  renderFaders(s.controller);
  renderMore(s, me);
}
byId("cut").onclick = () => act("cut");
byId("auto").onclick = () => act("auto");
document.addEventListener("focusout", () => scrollTo(0, 0));
byId("arrangebtn").onclick = () => {
  toggleArrange();
  closeFlyout();
  if (state) render(state);
};
var KEY_ACTIONS = { " ": "auto", c: "cut", "+": "rate+", "=": "rate+", "-": "rate-", d: "automix", s: "rescan", o: "output", f: "fullscreen" };
function onKey(ev, s) {
  const key = ev.key;
  if (key === "Escape" && flyoutButton) return closeFlyout();
  if (key === "Escape" && selected) return select(null);
  if (key === "PageDown" || key === "PageUp") {
    ev.preventDefault();
    showBank(bankOf(s.mes[s.active]) + (key === "PageDown" ? 1 : -1));
    return;
  }
  if (key === "Tab") {
    ev.preventDefault();
    act("me", { me: (s.active + 1) % s.mes.length });
    return;
  }
  if (/^[1-9]$/.test(key)) {
    const i = sceneOrder[Number(key) - 1];
    if (i !== void 0) act(ev.ctrlKey || ev.metaKey ? "program" : "cue", { id: s.entries[i].id });
    ev.preventDefault();
    return;
  }
  const action = KEY_ACTIONS[key.toLowerCase()];
  if (action && !ev.ctrlKey && !ev.metaKey) {
    ev.preventDefault();
    act(action);
  }
}
document.addEventListener("keydown", (ev) => {
  const typing = ["INPUT", "SELECT"].includes(ev.target.tagName);
  if (state && !typing) onKey(ev, state);
});
if (location.search.includes("pin=")) history.replaceState(null, "", "/");
start(render);
