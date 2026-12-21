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
    let state2 = STATE_DATA;
    let string = "";
    let tagNameStart;
    let tagName;
    let attributeNameStart;
    let attributeNameEnd;
    let nodeFilter = 0;
    for (let j = -1, m = values.length; j < m; ++j) {
      const input2 = strings[j + 1];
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
            } else if (value instanceof Node || typeof value !== "string" && isIterable(value) || /(?:^|>)$/.test(strings[j]) && /^(?:<|$)/.test(input2)) {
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
            if (/^[\s>]/.test(input2)) {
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
      for (let i = 0, n = input2.length; i < n; ++i) {
        const code = input2.charCodeAt(i);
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
              tagName = lower(input2, tagNameStart, i);
            } else if (code === CODE_SLASH) {
              state2 = STATE_SELF_CLOSING_START_TAG;
            } else if (code === CODE_GT) {
              tagName = lower(input2, tagNameStart, i);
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
            if (code === CODE_DASH && input2.charCodeAt(i + 1) === CODE_DASH) {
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
            if (isSpaceCode(code) && tagName === lower(input2, tagNameStart, i)) {
              state2 = STATE_BEFORE_ATTRIBUTE_NAME;
            } else if (code === CODE_SLASH && tagName === lower(input2, tagNameStart, i)) {
              state2 = STATE_SELF_CLOSING_START_TAG;
            } else if (code === CODE_GT && tagName === lower(input2, tagNameStart, i)) {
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
      string += input2;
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
function isAttributeString(input2) {
  let state2 = STATE_BEFORE_ATTRIBUTE_NAME;
  for (let i = 0, n = input2.length; i < n; ++i) {
    const code = input2.charCodeAt(i);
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
function lower(input2, start2, end3) {
  return input2.slice(start2, end3).toLowerCase();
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
    function normalizeElement2(content2) {
      if (is.document(content2)) {
        return content2.documentElement;
      } else {
        return (
          /** @type {Element} */
          content2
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
        let content2 = parser.parseFromString(newContent, "text/html");
        content2.doctype?.remove();
        if (contentWithSvgsRemoved.match(/<\/html>/)) {
          generatedByIdiomorph.add(content2);
          return content2;
        } else {
          let htmlElement = content2.firstChild;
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
        let content2 = (
          /** @type {HTMLTemplateElement} */
          responseDoc.body.querySelector("template").content
        );
        generatedByIdiomorph.add(content2);
        return content2;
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
function sortedJson(value) {
  const sorted = (v) => {
    if (!v || typeof v !== "object") return v;
    if (Array.isArray(v)) return v.map(sorted);
    return Object.fromEntries(Object.keys(v).sort().map((k) => [k, sorted(v[k])]));
  };
  return JSON.stringify(sorted(value));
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
function take(received) {
  if (received.build && received.build !== BUILD) {
    location.reload();
    return;
  }
  state = received;
  draw(received);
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
  opening.onmessage = (ev) => {
    const received = JSON.parse(ev.data);
    if ("mes" in received) take(received);
    else if (received.error) byId("hint").textContent = received.error;
  };
  opening.onclose = () => {
    if (socket === opening) socket = null;
    if (++socketFailures >= 3) {
      fetch("/", { cache: "no-store" }).then((response) => {
        if (response.ok) location.reload();
      }).catch(() => {
      });
    }
    setTimeout(connect, 1e3);
  };
}
function socketOpen() {
  return socket !== null && socket.readyState === WebSocket.OPEN;
}
function send(...commands) {
  if (!commands.length) return;
  const body = commands.length === 1 ? commands[0] : commands;
  if (socketOpen()) socket.send(JSON.stringify(body));
  else
    post("/api/command", body).then(() => poll()).catch(() => {
    });
}
function onActiveMe(command2) {
  return { me: currentState().activeMe, ...command2 };
}
function onDsk(dsk, command2) {
  return { me: currentState().activeMe, dsk, ...command2 };
}
function onScene(scene, command2) {
  return { scene, ...command2 };
}
var polling = false;
async function poll() {
  if (polling || socketOpen()) return;
  polling = true;
  try {
    const response = await fetch("/api/state", { cache: "no-store" });
    if (response.status === 403) location.reload();
    const received = await response.json();
    showOffline(false);
    take(received);
  } catch {
    showOffline(true);
  }
  polling = false;
}

// src/ui/operate/ui.ts
var ui = {
  screen: "live",
  /** the timeline that is open (its scene; kept on this device), the clip selected in it, its scale, and whether edges
   *  attract what is dragged */
  timeline: kept("cn-timeline"),
  clip: null,
  pixelsPerSecond: 20,
  snaps: true,
  /** the strip's ⚙ is open: the settings can be changed */
  settingsOpen: false,
  /** RESET was tapped once: a second tap resets (for a few seconds) */
  resetAsked: false,
  /** the failed outputs are being tried now (the button waits) */
  retrying: false,
  /** the button the open flyout belongs to */
  flyoutButton: null,
  /** the height of the grid's scene rows, times their own (kept on this device) */
  rows: Number(kept("cn-rows")) || 1,
  /** the scene selected here last time was offered to the show (selection.ts) */
  selectionOffered: false,
  /** the changes the show does not have yet, by the value's key */
  changes: /* @__PURE__ */ new Map(),
  /** what the grid (or arrange) and the strip were last built from: built again only when that changes */
  viewFrom: "",
  stripFrom: ""
};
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

// src/ui/operate/changes.ts
var HOLDS_MS = 3e3;
var PASSES_MS = 500;
function shown(shared, theirs = shared.of(currentState())) {
  const change3 = ui.changes.get(shared.key);
  return change3 ? change3.value : theirs;
}
var inState = /* @__PURE__ */ new Map();
function change(shared, value, command2) {
  inState.set(shared.key, shared.of);
  ui.changes.set(shared.key, { value, at: Date.now(), again: ui.changes.has(shared.key) });
  send(command2);
  redraw();
  setTimeout(redraw, HOLDS_MS + 20);
}
function settle(state2) {
  for (const [key, { value, at, again }] of ui.changes) {
    const age = Date.now() - at;
    const arrived = sortedJson(inState.get(key)(state2)) === sortedJson(value) && (!again || age >= PASSES_MS);
    if (arrived || age >= HOLDS_MS) ui.changes.delete(key);
  }
}

// src/ui/operate/looks.ts
var lookIn = (id) => ({ key: "look " + id, of: (state2) => state2.scenes.find((scene) => scene.id === id)?.look });
function lookOf(scene) {
  return shown(lookIn(scene.id), scene.look);
}
function lookById(id) {
  const scene = currentState().scenes.find((x) => x.id === id);
  return scene ? lookOf(scene) : { role: "background" };
}
function saveLook(scene, look) {
  change(lookIn(scene.id), look, { do: "setLook", scene: scene.id, look });
}

// src/ui/operate/arrangement.ts
var ARRANGEMENT = {
  key: "arrangement",
  of: (state2) => {
    const theirs = state2.arrangement ?? {};
    return { order: theirs.order ?? [], buttons: theirs.buttons ?? {}, banks: theirs.banks ?? {} };
  }
};
function arrangement() {
  return shown(ARRANGEMENT);
}
function nameOf(id) {
  if (!state) return id;
  return lookById(id).name || (state.scenes.find((scene) => scene.id === id)?.name ?? id);
}
var isDskRow = (row) => row.startsWith("dsk");
var dskIndex = (row) => Number(row.slice(3)) - 1;
function rowsOf(me) {
  return [...(me.dsks ?? []).map((_, k) => "dsk" + (k + 1)), "pgm", "pvw"];
}
function rowLabel(row) {
  return isDskRow(row) ? "DSK " + row.slice(3) : row.toUpperCase();
}
function visible(shown3, me, row, scene) {
  const settingRow = row === "pgm" ? "pvw" : row;
  const own = shown3.buttons[me.name]?.[settingRow]?.[scene.id];
  const forAll = shown3.buttons["*"]?.[settingRow]?.[scene.id];
  return own ?? forAll ?? isDskRow(settingRow) === (lookOf(scene).role === "key");
}
function restartOf(scene) {
  return lookOf(scene).autoRestart ?? scene.autoRestart;
}
function columns(group) {
  const scenes2 = currentState().scenes;
  const indexOf = new Map(scenes2.map((scene, i) => [scene.id, i]));
  const ordered = arrangement().order.filter((id) => indexOf.has(id)).map((id) => indexOf.get(id));
  scenes2.forEach((_, i) => {
    if (!ordered.includes(i)) ordered.push(i);
  });
  return ordered.filter((i) => group === void 0 || scenes2[i].group === group);
}
function saveArrangement(next) {
  const order = next.order.length ? next.order : columns().map((i) => currentState().scenes[i].id);
  const saved = { order, buttons: next.buttons, banks: next.banks };
  change(ARRANGEMENT, saved, { do: "setArrangement", arrangement: saved });
}

// src/ui/operate/banks.ts
var BANKS = 8;
function columnsOf(me) {
  return arrangement().banks[me.name]?.cols ?? 8;
}
function banksOf(me) {
  const shown3 = arrangement();
  const scenes2 = currentState().scenes;
  const cols = columnsOf(me);
  const own = shown3.banks[me.name]?.slots;
  let filled;
  if (own) {
    const indexOf = new Map(scenes2.map((scene, i) => [scene.id, i]));
    filled = own.map((bank) => bank.map((id) => id === null ? null : indexOf.get(id) ?? null));
  } else {
    const rows = rowsOf(me);
    const groups = currentState().groups ?? [];
    const placed4 = groups.flatMap((_, g) => columns(g)).filter((i) => rows.some((row) => visible(shown3, me, row, scenes2[i])));
    filled = Array.from({ length: BANKS }, (_, k) => placed4.slice(k * cols, (k + 1) * cols));
  }
  return Array.from({ length: BANKS }, (_, k) => Array.from({ length: cols }, (_2, c) => filled[k]?.[c] ?? null));
}
function slotIds(me) {
  const scenes2 = currentState().scenes;
  return banksOf(me).map((bank) => bank.map((i) => i === null ? null : scenes2[i].id));
}
var bankIn = (name) => ({ key: "bank " + name, of: (state2) => state2.mes.find((me) => me.name === name)?.bank ?? 0 });
function bankOf(me) {
  return shown(bankIn(me.name), me.bank ?? 0);
}
function showBank(n) {
  const state2 = currentState();
  const me = state2.mes[state2.activeMe];
  if (n < 0 || n >= BANKS) return;
  change(bankIn(me.name), n, { do: "bank", me: state2.activeMe, bank: n });
}
function groupsOf(bank) {
  const { scenes: scenes2, groups } = currentState();
  const names = bank.filter((i) => i !== null).map((i) => groups?.[scenes2[i].group]?.name);
  return [...new Set(names)].join(", ");
}
function bankName(me, n, bank) {
  return arrangement().banks[me.name]?.names?.[n] || groupsOf(bank);
}
function rowButtons(me, scene) {
  const rows = ["pvw", ...rowsOf(me).filter(isDskRow)];
  return rows.map((row) => {
    const on = visible(arrangement(), me, row, scene);
    const label = row === "pvw" ? "PGM / PVW" : rowLabel(row);
    return html2`<button class=${classes("rowb", on && "on")} onclick=${() => setVisible(me, row, scene, !on)}>${label}</button>`;
  });
}
function setVisible(me, row, scene, on) {
  const shown3 = arrangement();
  const own = shown3.banks[me.name];
  const banks = own?.slots ? shown3.banks : { ...shown3.banks, [me.name]: { ...own, cols: columnsOf(me), slots: slotIds(me) } };
  const meButtons = { ...shown3.buttons[me.name] ?? {} };
  for (const r of isDskRow(row) ? [row] : ["pvw", "pgm"]) meButtons[r] = { ...meButtons[r] ?? {}, [scene.id]: on };
  saveArrangement({ ...shown3, banks, buttons: { ...shown3.buttons, [me.name]: meButtons } });
}

// src/ui/operate/selection.ts
var KEPT = "cn-sel";
var SELECTED = { key: "selected", of: (state2) => state2.selected ?? null };
function selected() {
  return shown(SELECTED);
}
function select(id) {
  change(SELECTED, id, { do: "select", scene: id });
}
function keepSelection(state2) {
  if (!ui.selectionOffered) {
    ui.selectionOffered = true;
    const last = kept(KEPT);
    if (last && !state2.selected) select(last);
  }
  if (kept(KEPT) !== selected()) keep(KEPT, selected());
}

// src/ui/operate/flyout.ts
function openFlyout(panel, anchor) {
  const again = !panel.hidden && ui.flyoutButton === anchor;
  closeFlyout();
  if (again) return false;
  ui.flyoutButton = anchor;
  anchor.classList.add("open");
  panel.hidden = false;
  const at = anchor.getBoundingClientRect();
  const width = panel.offsetWidth;
  const left = at.left < innerWidth / 2 ? at.left : at.right - width;
  panel.style.left = Math.max(8, Math.min(innerWidth - width - 8, left)) + "px";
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
  ui.flyoutButton?.classList.remove("open");
  ui.flyoutButton = null;
}
document.addEventListener(
  "pointerdown",
  (ev) => {
    const target = ev.target;
    if (ui.flyoutButton && !target.closest(".fly") && !ui.flyoutButton.contains(target)) closeFlyout();
  },
  true
);

// src/ui/operate/timeline/model.ts
var SAME = 1e-3;
var SHORTEST = 0.2;
var NEAR = 0.03;
var sameTarget = (a, b) => a.me === b.me && (a.dsk ?? null) === (b.dsk ?? null);
var endOf = (clip) => clip.start + clip.length;
function clipsOn(timeline2, target) {
  return timeline2.tracks.find((track) => sameTarget(track.target, target))?.clips ?? [];
}
function findClip(timeline2, id) {
  for (const { target, clips } of timeline2.tracks) {
    const clip = clips.find((other) => other.id === id);
    if (clip) return { clip, target };
  }
  return null;
}
function clipAt(timeline2, target, time) {
  return clipsOn(timeline2, target).find((clip) => time >= clip.start - SAME && time < endOf(clip) - SAME);
}
function endOfAll(timeline2) {
  return Math.max(0, ...timeline2.tracks.flatMap((track) => track.clips.map(endOf)), ...timeline2.songs.map((song2) => song2.start + song2.length));
}
function freshId(timeline2, like) {
  const taken = new Set(timeline2.tracks.flatMap((track) => track.clips.map((clip) => clip.id)));
  let id = like === void 0 ? Math.floor(Math.random() * 4294967295) : Math.imul(like, 2654435761) + 1 >>> 0;
  while (taken.has(id)) id = id + 1 >>> 0;
  return id;
}
function between(a, b, x) {
  if (typeof a === "number" && typeof b === "number") return a + (b - a) * x;
  if (Array.isArray(a) && Array.isArray(b) && a.length === b.length) return a.map((v, i) => v + (b[i] - v) * x);
  return a;
}
var progress = { soft: (x) => x * x * (3 - 2 * x), line: (x) => x, hold: () => 0 };
function keyedValue(keyframes, at, steps = false) {
  const next = keyframes.findIndex((keyframe) => keyframe.at > at);
  if (next === 0) return keyframes[0].value;
  const from2 = keyframes[next < 0 ? keyframes.length - 1 : next - 1];
  const to = keyframes[next];
  if (!to || steps) return from2.value;
  return between(from2.value, to.value, progress[from2.ease]((at - from2.at) / (to.at - from2.at)));
}
var keyframesOf = (clip, name) => clip.keyframes?.[name] ?? [];
function presetOf(timeline2, clip) {
  return clip.preset === void 0 ? void 0 : timeline2.presets[clip.scene]?.[clip.preset];
}
function sets(clip, name) {
  return clip.values?.[name] !== void 0 || keyframesOf(clip, name).length > 0;
}
function valueOf(timeline2, clip, param, at) {
  const keyframes = keyframesOf(clip, param.name);
  if (keyframes.length) return keyedValue(keyframes, at, param.kind === "choice");
  return clip.values?.[param.name] ?? presetOf(timeline2, clip)?.values[param.name] ?? param.default;
}
function keyframeAt(clip, name, at) {
  return keyframesOf(clip, name).find((keyframe) => Math.abs(keyframe.at - at) < NEAR);
}
var without = (record, name) => Object.fromEntries(Object.entries(record ?? {}).filter(([key]) => key !== name));
function withKeyframes(clip, name, keyframes) {
  const others = without(clip.keyframes, name);
  return { ...clip, keyframes: keyframes.length ? { ...others, [name]: [...keyframes].sort((a, b) => a.at - b.at) } : others };
}
function withKeyframe(clip, name, at, value) {
  const there = keyframeAt(clip, name, at);
  const others = keyframesOf(clip, name).filter((keyframe) => keyframe !== there);
  return withKeyframes(clip, name, [...others, { at: there?.at ?? at, ease: there?.ease ?? "soft", value }]);
}
function withoutKeyframe(clip, name, at) {
  const there = keyframeAt(clip, name, at);
  if (!there) return clip;
  const others = keyframesOf(clip, name).filter((keyframe) => keyframe !== there);
  const next = withKeyframes(clip, name, others);
  return others.length ? next : { ...next, values: { ...next.values, [name]: there.value } };
}
function withValue(clip, name, at, value) {
  return keyframesOf(clip, name).length ? withKeyframe(clip, name, at, value) : { ...clip, values: { ...clip.values, [name]: value } };
}
function followingPreset(clip, name) {
  return { ...clip, values: without(clip.values, name), keyframes: without(clip.keyframes, name) };
}
function startingAt(clip, start2) {
  const by = start2 - clip.start;
  const moved = Object.entries(clip.keyframes ?? {}).map(([name, keyframes]) => [name, keyframes.map((keyframe) => ({ ...keyframe, at: keyframe.at - by }))]);
  return { ...clip, start: start2, length: clip.length - by, fade: by > 0 ? 0 : clip.fade, keyframes: Object.fromEntries(moved) };
}
function cleared(timeline2, clips, from2, to) {
  return clips.flatMap((clip) => {
    if (endOf(clip) <= from2 + SAME || clip.start >= to - SAME) return [clip];
    const before2 = clip.start < from2 - SAME ? [{ ...clip, length: from2 - clip.start, fade: Math.min(clip.fade, from2 - clip.start) }] : [];
    if (endOf(clip) <= to + SAME) return before2;
    const after = startingAt(clip, to);
    return [...before2, before2.length ? { ...after, id: freshId(timeline2, clip.id) } : after];
  });
}
function withoutClip(timeline2, id) {
  return { ...timeline2, tracks: timeline2.tracks.map((track) => ({ ...track, clips: track.clips.filter((clip) => clip.id !== id) })) };
}
function withClip(timeline2, target, clip) {
  const rest2 = withoutClip(timeline2, clip.id);
  const put2 = (track) => {
    const clips = [...cleared(timeline2, track.clips, clip.start, endOf(clip)), clip].sort((a, b) => a.start - b.start);
    return { ...track, clips };
  };
  const there = rest2.tracks.some((track) => sameTarget(track.target, target));
  const tracks = there ? rest2.tracks : [...rest2.tracks, { target, clips: [] }];
  return { ...rest2, tracks: tracks.map((track) => sameTarget(track.target, target) ? put2(track) : track) };
}
function split(timeline2, id, time) {
  const found = findClip(timeline2, id);
  if (!found || time <= found.clip.start + SAME || time >= endOf(found.clip) - SAME) return timeline2;
  const { clip, target } = found;
  const second = { ...startingAt(clip, time), id: freshId(timeline2, clip.id) };
  const first = { ...clip, length: time - clip.start, fade: Math.min(clip.fade, time - clip.start) };
  return withClip(withClip(timeline2, target, first), target, second);
}
function withPreset(timeline2, scene, slot2, preset) {
  return { ...timeline2, presets: { ...timeline2.presets, [scene]: { ...timeline2.presets[scene], [slot2]: preset } } };
}
function storingPreset(timeline2, id, slot2, params, at) {
  const found = findClip(timeline2, id);
  if (!found) return timeline2;
  const { clip, target } = found;
  const values = Object.fromEntries(params.filter((param) => param.kind !== "event").map((param) => [param.name, valueOf(timeline2, clip, param, at)]));
  const followed = presetOf(timeline2, clip);
  const moves = Object.entries(followed?.animations ?? {}).filter(([name]) => !sets(clip, name));
  const preset = { ...followed, values, animations: Object.fromEntries(moves) };
  return withClip(withPreset(timeline2, clip.scene, slot2, preset), target, { ...clip, preset: slot2, values: {} });
}
function edits(before2, after) {
  const known = (timeline2) => new Map(timeline2.tracks.flatMap(({ target, clips }) => clips.map((clip) => [clip.id, { target, clip }])));
  const [old, now] = [known(before2), known(after)];
  const list = [];
  for (const id of old.keys()) if (!now.has(id)) list.push({ do: "removeClip", id });
  for (const [id, { target, clip }] of now) {
    const was = old.get(id);
    if (!was || was.clip !== clip && sortedJson(was.clip) !== sortedJson(clip) || !sameTarget(was.target, target)) list.push({ do: "putClip", target, clip });
  }
  for (const scene of /* @__PURE__ */ new Set([...Object.keys(before2.presets), ...Object.keys(after.presets)])) {
    const [a, b] = [before2.presets[scene] ?? {}, after.presets[scene] ?? {}];
    for (const slot2 of new Set([...Object.keys(a), ...Object.keys(b)].map(Number))) {
      if (sortedJson(a[slot2] ?? null) !== sortedJson(b[slot2] ?? null)) list.push({ do: "setPreset", scene, slot: slot2, preset: b[slot2] ?? null });
    }
  }
  return list;
}
function put(timeline2, target, clip) {
  const rest2 = withoutClip(timeline2, clip.id);
  const tracks = rest2.tracks.some((track) => sameTarget(track.target, target)) ? rest2.tracks : [...rest2.tracks, { target, clips: [] }];
  const withIt = (clips) => [...clips, clip].sort((a, b) => a.start - b.start);
  return { ...rest2, tracks: tracks.map((track) => sameTarget(track.target, target) ? { ...track, clips: withIt(track.clips) } : track) };
}
function edited(timeline2, list) {
  let next = timeline2;
  for (const edit of list) if (edit.do === "removeClip") next = withoutClip(next, edit.id);
  for (const edit of list) {
    if (edit.do === "putClip") next = put(next, edit.target, edit.clip);
    if (edit.do === "setPreset") {
      const slots = without(next.presets[edit.scene], String(edit.slot));
      next = { ...next, presets: { ...next.presets, [edit.scene]: edit.preset ? { ...slots, [edit.slot]: edit.preset } : slots } };
    }
  }
  return next;
}

// src/ui/operate/timeline/content.ts
var SETTLED_MS = 600;
var content = null;
var version = 0;
var told = null;
var before = null;
var changedAt = -Infinity;
var fetching = false;
var done = [];
var undone = [];
function openTimeline() {
  return currentState().timelines.find((timeline2) => timeline2.scene === ui.timeline);
}
function timeline() {
  return content && content.scene === ui.timeline ? content.timeline : null;
}
var contentVersion = () => version;
var canUndo = () => done.length > 0;
var canRedo = () => undone.length > 0;
function editable() {
  const state2 = openTimeline();
  return !!state2 && !state2.locked && !state2.error && timeline() !== null;
}
function follow() {
  const state2 = openTimeline();
  if (!state2 || fetching || before) return;
  if (content?.scene !== state2.scene) {
    done = undone = [];
    void load(state2.scene);
  } else if (content.revision !== state2.revision && performance.now() - changedAt > SETTLED_MS) void load(state2.scene);
}
async function load(scene) {
  fetching = true;
  const from2 = performance.now();
  try {
    const received = await getJson(`/api/timeline?scene=${encodeURIComponent(scene)}`);
    if (scene === ui.timeline && changedAt < from2 && !before) {
      content = received;
      told = received.timeline;
      version++;
    }
  } catch {
  }
  fetching = false;
  redraw();
}
var frame = 0;
function tellSoon() {
  frame ||= requestAnimationFrame(tell);
}
function tell() {
  cancelAnimationFrame(frame);
  frame = 0;
  if (!content || !told) return;
  const list = edits(told, content.timeline);
  told = content.timeline;
  if (list.length) send({ timeline: content.scene, do: "edit", edits: list });
}
function show(next) {
  content = { ...content, timeline: next };
  version++;
  changedAt = performance.now();
  tellSoon();
  setTimeout(() => {
    if (content && !before && performance.now() - changedAt >= SETTLED_MS) void load(content.scene);
  }, SETTLED_MS + 20);
}
function begin() {
  if (!editable()) return null;
  before ??= timeline();
  return before;
}
function during(next) {
  if (!before) return;
  show(next);
  redraw();
}
function end(keep2 = true) {
  if (!before || !content) return;
  const from2 = before;
  if (!keep2) show(from2);
  before = null;
  tell();
  const undo2 = edits(content.timeline, from2);
  if (keep2 && undo2.length) {
    done.push({ undo: undo2, redo: edits(from2, content.timeline) });
    undone = [];
  }
  redraw();
}
function change2(how) {
  const now = begin();
  if (!now) {
    byId("hint").textContent = openTimeline()?.locked ? "locked: it is on air" : "";
    return;
  }
  during(how(now));
  end();
}
function step(from2, to, list) {
  const now = timeline();
  if (!now || before || !editable()) return;
  const step2 = from2.pop();
  if (!step2) return;
  to.push(step2);
  show(edited(now, list(step2)));
  redraw();
}
var undo = () => step(done, undone, (step2) => step2.undo);
var redo = () => step(undone, done, (step2) => step2.redo);

// src/ui/operate/editing.ts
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
function whileEditing(name) {
  const done2 = () => doneEditing(name);
  const start2 = () => startEditing(name);
  return { onpointerdown: start2, onfocus: start2, onpointerup: done2, onpointercancel: done2, onblur: done2 };
}
var pendingValues = /* @__PURE__ */ new Map();
var sendFrame = 0;
function sendSoon(key, command2) {
  pendingValues.set(key, command2);
  if (sendFrame) return;
  sendFrame = requestAnimationFrame(() => {
    sendFrame = 0;
    send(...pendingValues.values());
    pendingValues.clear();
  });
}
function setParam(id, name, value) {
  sendSoon(id + "\n" + name, onScene(id, { do: "setValue", name, value }));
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
function isLight(color) {
  return 0.299 * color[0] + 0.587 * color[1] + 0.114 * color[2] > 0.55;
}
function formatValue(v) {
  if (Math.abs(v) >= 100) return v.toFixed(0);
  if (Math.abs(v) >= 10) return v.toFixed(1);
  return v.toFixed(2);
}
function fillTrack(input2) {
  if (!(input2 instanceof HTMLInputElement) || input2.type !== "range") return;
  const min = Number(input2.min);
  const max = Number(input2.max);
  const filled = Math.max(0, Math.min(1, (Number(input2.value) - min) / (max - min))) || 0;
  input2.style.setProperty("--p", String(filled));
}
document.addEventListener("input", (ev) => fillTrack(ev.target), true);
function numberInput(min, max, value, onValue) {
  const changed = (ev) => {
    const typed = parseFloat(ev.target.value);
    if (Number.isFinite(typed)) onValue(typed);
  };
  if (min === null || max === null || max <= min) return html2`<input type="number" step="any" value=${value} oninput=${changed}>`;
  const filled = String(clamp01((value - min) / (max - min)) || 0);
  return html2`<input type="range" min=${min} max=${max} step=${(max - min) / 1e3} value=${value} style=${{ "--p": filled }} oninput=${changed}>`;
}
function onPress(button, act) {
  button.addEventListener("pointerdown", (ev) => {
    if (ev.button === 0) act();
  });
  button.addEventListener("click", (ev) => {
    if (ev.detail === 0) act();
  });
}
function fader(min, max, value, onValue, onHold = () => {
}, more = false) {
  let position = 0;
  let dragFrom = null;
  const disabled = () => element.classList.contains("off");
  const show4 = (v) => {
    position = clamp01((v - min) / (max - min)) || 0;
    element.style.setProperty("--p", String(position));
  };
  const moveTo = (to) => {
    show4(min + clamp01(to) * (max - min));
    onValue(min + position * (max - min));
  };
  const grab = (ev) => {
    if (disabled()) return;
    element.setPointerCapture(ev.pointerId);
    dragFrom = { y: ev.clientY, position };
    onHold(true);
  };
  const drag2 = (ev) => {
    if (dragFrom && ev.clientY !== dragFrom.y) moveTo(dragFrom.position + (dragFrom.y - ev.clientY) / (element.clientHeight - 24));
  };
  const letGo = () => {
    if (!dragFrom) return;
    dragFrom = null;
    onHold(false);
  };
  const nudge = (ev) => {
    const step2 = ev.key === "ArrowUp" ? 0.01 : ev.key === "ArrowDown" ? -0.01 : 0;
    if (!step2 || disabled()) return;
    ev.preventDefault();
    moveTo(position + step2);
  };
  const element = html2`<div class=${classes("vf", more)} tabindex="0" role="slider" onpointerdown=${grab} onpointermove=${drag2} onpointerup=${letGo} onpointercancel=${letGo} onkeydown=${nudge}>
    <i class="fill"></i><i class="hw" hidden></i><i class="cap"></i>
  </div>`;
  show4(value);
  return Object.assign(element, { show: show4 });
}
function nameField(cls, value, usual, save) {
  const typed = (ev) => {
    ev.stopPropagation();
    if (ev.key === "Enter") ev.target.blur();
  };
  const changed = (ev) => {
    const input2 = ev.target;
    setTimeout(() => save(input2.value.trim()), 250);
  };
  return html2`<input class=${"nm " + cls} type="text" maxlength="60" placeholder=${usual} value=${value} enterkeyhint="done" onkeydown=${typed} onchange=${changed}>`;
}

// src/ui/operate/animation.ts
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
function sendAnimation(id, name, animation) {
  sendSoon(id + "\n" + name + "\nanimation", onScene(id, { do: "setAnimation", name, animation }));
}
function labelOf(choices, value) {
  return choices.find(([v]) => v === value)?.[1] ?? String(value);
}
function animationText(animation) {
  if (!animation) return "♩";
  if (animation.mode === "beat") {
    const curve = animation.curve === "randomColor" ? "any colour" : labelOf(CURVES, animation.curve);
    return `♩ ${curve} · ${labelOf(BEATS, animation.beats)}`;
  }
  const hits = animation.each === "level" ? "" : animation.each === "switch" ? " · switch" : " · random";
  return `≋ ${animation.band}${hits}`;
}
var ANIMATION_TITLE = "fixed, or follow the beat or the sound";
function openAnimation(scene, param, button) {
  if (openFlyout(byId("flyanimation"), button)) animationEditor(scene.id, param, button.getBoundingClientRect());
}
function animationButton(scene, param) {
  const open3 = (ev) => openAnimation(scene, param, ev.currentTarget);
  return html2`<button class="fb opens" title=${ANIMATION_TITLE} onclick=${open3}>${animationText(scene.controls.animations?.[param.name])}</button>`;
}
function beatButton(scene, param) {
  const animation = scene.controls.animations?.[param.name];
  const open3 = (ev) => openAnimation(scene, param, ev.currentTarget);
  return html2`<button class=${classes("fb beatb opens", animation && "on")} title=${ANIMATION_TITLE} onclick=${open3}>${animation ? animationText(animation) : "♩ beat"}</button>`;
}
function startingEnds(id, param) {
  const scene = currentState().scenes.find((x) => x.id === id);
  const now = scene?.controls.values?.[param.name] ?? param.default;
  if (param.kind === "color") {
    const color = Array.isArray(now) ? now : [];
    const rgb = [0, 1, 2].map((k) => Number(color[k] ?? 0));
    const alpha = color[3] ?? 1;
    return { from: [rgb[0], rgb[1], rgb[2], alpha], to: [1 - rgb[0], 1 - rgb[1], 1 - rgb[2], alpha] };
  }
  const value = Number(now) || 0;
  const range = param.kind === "float" ? param : { min: null, max: null };
  const min = range.min ?? Math.min(0, value);
  const max = range.max ?? (Math.max(value * 2, 0) || 1);
  return { from: value, to: max - value >= value - min ? max : min };
}
function animationEditor(id, param, at) {
  const panel = byId("flyanimation");
  const isColor = param.kind === "color";
  const range = param.kind === "float" ? param : { min: null, max: null };
  const before2 = currentState().scenes.find((x) => x.id === id)?.controls.animations?.[param.name];
  let animation = before2 ? { ...before2 } : null;
  const save = () => sendAnimation(id, param.name, animation ? { ...animation } : null);
  const segment = (choices, value, pick) => html2`<div class="mseg">${choices.map(([v, text]) => {
    const choose2 = () => {
      pick(v);
      save();
      draw2();
    };
    return html2`<button class=${v === value ? "on" : null} onclick=${choose2}>${text}</button>`;
  })}</div>`;
  const setMode = (mode) => {
    const kept2 = animation ? { from: animation.from, to: animation.to, soft: !!animation.soft } : { ...startingEnds(id, param), soft: false };
    if (mode === "fixed") animation = null;
    else if (mode === "beat") animation = { mode, curve: isColor ? "randomColor" : "sine", beats: isColor ? 1 : 4, ...kept2 };
    else animation = { mode: "audio", band: "bass", each: isColor ? "randomColor" : "level", ...kept2 };
  };
  const beatChoices = (f) => {
    const curves = CURVES.map(([v, t]) => [v, v === "random" && isColor ? "random between" : t]);
    const anyColour = isColor ? [["randomColor", "any colour"]] : [];
    return fragment`<h4>curve</h4>${segment([...curves, ...anyColour], f.curve, (v) => f.curve = v)}
      <h4>beats</h4>${segment(BEATS, f.beats, (v) => f.beats = v)}`;
  };
  const soundChoices = (f) => {
    const hits = [
      ["level", "with the level"],
      ["switch", "hit: switch"],
      ["random", isColor ? "hit: random between" : "hit: random"],
      ...isColor ? [["randomColor", "hit: any colour"]] : []
    ];
    return fragment`<h4>sound</h4>${segment(BANDS, f.band, (v) => f.band = v)}
      <h4>it moves</h4>${segment(hits, f.each, (v) => f.each = v)}`;
  };
  const colourEnd = (f, end3) => {
    const color = f[end3];
    const pick = (ev) => {
      f[end3] = fromHex(ev.target.value, color[3]);
      save();
    };
    return fragment`<span>${end3}</span><input type="color" value=${toHex(color)} oninput=${pick}>`;
  };
  const numberEnd = (f, end3) => {
    const label = html2`<span>${end3} ${formatValue(f[end3])}</span>`;
    const slid = (v) => {
      label.textContent = `${end3} ${formatValue(v)}`;
      f[end3] = v;
      save();
    };
    return fragment`${label}${numberInput(range.min, range.max, f[end3], slid)}`;
  };
  const animationChoices = (f) => {
    const steps = f.mode === "beat" ? f.curve === "random" || f.curve === "randomColor" : f.each !== "level";
    const anyColourChosen = (f.mode === "beat" ? f.curve : f.each) === "randomColor";
    const ends = ["from", "to"].map((end3) => isColor ? colourEnd(f, end3) : numberEnd(f, end3));
    return fragment`${f.mode === "beat" ? beatChoices(f) : soundChoices(f)}
      ${steps ? fragment`<h4>change</h4>${segment([[false, "hard"], [true, "soft"]], !!f.soft, (v) => f.soft = v)}` : null}
      ${!anyColourChosen || !steps ? fragment`<h4>between</h4><div class="ends">${ends}</div>` : null}`;
  };
  const MODES = [["fixed", "fixed"], ["beat", "♩ beat"], ["audio", "≋ audio"]];
  const draw2 = () => {
    panel.replaceChildren(fragment`<h4>${param.label}</h4>${segment(MODES, animation?.mode ?? "fixed", setMode)}${animation ? animationChoices(animation) : null}`);
    placeFlyout(panel, at);
  };
  draw2();
}

// src/ui/operate/picker.ts
var HARMONIES = [
  [null, "free", "each colour on its own"],
  ["similar", "similar", "neighbours on the wheel"],
  ["monochrome", "one hue", "all in the hue of colA"],
  ["complementary", "opposite", "colB opposite colA"],
  ["splitComplementary", "split", "colB and colC beside the opposite of colA"],
  ["triad", "triad", "a third of the wheel apart"]
];
function hsvOf([r, g, b]) {
  const max = Math.max(r, g, b);
  const range = max - Math.min(r, g, b);
  if (range < 1e-6) return { hue: 0, strong: 0, bright: max };
  const sixth = max === r ? ((g - b) / range % 6 + 6) % 6 : max === g ? (b - r) / range + 2 : (r - g) / range + 4;
  return { hue: sixth / 6, strong: range / max, bright: max };
}
function colorOf({ hue, strong, bright }, alpha) {
  const channel = (n) => {
    const k = (n + hue * 6) % 6;
    return bright - bright * strong * Math.min(1, Math.max(0, Math.min(k, 4 - k)));
  };
  return [channel(5), channel(3), channel(1), alpha];
}
var open = null;
var held = false;
function colorNow(scene, param) {
  const value = scene.animationValues?.[param.name] ?? scene.controls.values?.[param.name] ?? param.default;
  return Array.isArray(value) ? value : [0, 0, 0, 1];
}
function connects(params) {
  const roles = params.filter((param) => /^(colA|colB|colC|colBg)$/.test(param.label));
  return roles.length > 1 && roles.some((param) => param.label === "colA");
}
function build(scene, param, params, pick) {
  const follows = !!scene.controls.animations?.[param.name];
  let now = { hue: 0, strong: 0, bright: 1 };
  let alpha = 1;
  const dots = params.map((other) => {
    const dot = html2`<button class=${classes("hue-dot", other === param && "main")} title=${other.label}>${other.label.replace(/^col(?=.)/, "")}</button>`;
    if (other !== param) dot.onpointerdown = (ev) => (ev.stopPropagation(), pick(other));
    return dot;
  });
  const disc = html2`<div class=${classes("disc", follows && "off")}>${dots}</div>`;
  const bright = html2`<input type="range" min="0" max="1" step="0.005" disabled=${follows}>`;
  const hex = html2`<input class="hex" type="text" maxlength="7" spellcheck="false" autocomplete="off" disabled=${follows}>`;
  const whose = html2`<span class="whose"></span>`;
  const place = (dot, { hue, strong }, color) => {
    dot.style.left = `${50 + 45 * strong * Math.sin(hue * 2 * Math.PI)}%`;
    dot.style.top = `${50 - 45 * strong * Math.cos(hue * 2 * Math.PI)}%`;
    dot.style.background = toHex(color);
  };
  const showNow = () => {
    const color = colorOf(now, alpha);
    place(dots[params.indexOf(param)], now, color);
    if (document.activeElement !== hex) hex.value = toHex(color);
    if (document.activeElement !== bright || !held) bright.value = String(now.bright);
    fillTrack(bright);
  };
  const changed = () => {
    showNow();
    setParam(scene.id, param.name, colorOf(now, alpha));
  };
  const turn = (ev) => {
    const at = disc.getBoundingClientRect();
    const x = (ev.clientX - at.left) / at.width - 0.5;
    const y = 0.5 - (ev.clientY - at.top) / at.height;
    now = { hue: (Math.atan2(x, y) / (2 * Math.PI) + 1) % 1, strong: Math.min(1, Math.hypot(x, y) / 0.45), bright: now.bright < 0.02 ? 1 : now.bright };
    changed();
  };
  const letGo = () => held = false;
  disc.onpointerdown = (ev) => {
    if (follows) return;
    disc.setPointerCapture(ev.pointerId);
    held = true;
    turn(ev);
  };
  disc.onpointermove = (ev) => {
    if (held && disc.hasPointerCapture(ev.pointerId)) turn(ev);
  };
  disc.onpointerup = disc.onpointercancel = letGo;
  bright.onpointerdown = () => held = true;
  bright.onpointerup = bright.onpointercancel = letGo;
  bright.oninput = () => {
    now = { ...now, bright: Number(bright.value) };
    changed();
  };
  hex.onchange = () => {
    const typed = hex.value.trim().replace(/^#?/, "#");
    if (/^#[0-9a-f]{6}$/i.test(typed)) {
      now = hsvOf(fromHex(typed));
      changed();
    }
    hex.blur();
  };
  const buttons = HARMONIES.map(([harmony, label, hint]) => {
    const choose2 = () => send(onScene(scene.id, { do: "setHarmony", harmony }));
    return html2`<button title=${hint} onclick=${choose2}>${label}</button>`;
  });
  const parts = html2`<div class="picker">
    <h4>${param.label}${whose}</h4>
    <div class="pickrow">${disc}<div class="pickside">
      <span>brightness</span>${bright}<span>colour</span>${hex}
      ${follows ? html2`<p class="dim">Follows the beat or the sound: its colours are set with the button over its fader.</p>` : null}
    </div></div>
    ${connects(params) ? html2`<div class="harmony"><h4>Colours together</h4><div class="mseg">${buttons}</div></div>` : null}
  </div>`;
  const show4 = (scene2, state2) => {
    params.forEach((other, k) => {
      const color = colorNow(scene2, other);
      if (other !== param) return place(dots[k], hsvOf(color), color);
      if (held) return;
      const shown3 = hsvOf(color);
      now = { hue: shown3.strong ? shown3.hue : now.hue, strong: shown3.bright ? shown3.strong : now.strong, bright: shown3.bright };
      alpha = color[3] ?? 1;
      showNow();
    });
    buttons.forEach((button, k) => button.classList.toggle("on", HARMONIES[k][0] === (scene2.controls.harmony ?? null)));
    const me = state2.mes[state2.activeMe];
    whose.textContent = me?.keepsColors === "on" && lookOf(scene2).role !== "key" ? `kept on ${me.name}` : "";
  };
  return { parts, show: show4 };
}
function fill(scene, name) {
  const params = (scene.params ?? []).filter((param2) => param2.kind === "color");
  const param = params.find((param2) => param2.name === name);
  if (!param) return closeFlyout();
  held = false;
  const { parts, show: show4 } = build(scene, param, params, (other) => fill(currentState().scenes.find((now) => now.id === scene.id) ?? scene, other.name));
  open = { scene: scene.id, name, show: show4 };
  byId("flycolor").replaceChildren(parts);
  show4(scene, currentState());
}
function openPicker(scene, name, button) {
  const panel = byId("flycolor");
  if (!openFlyout(panel, button)) return;
  fill(currentState().scenes.find((now) => now.id === scene.id) ?? scene, name);
  placeFlyout(panel, button.getBoundingClientRect());
}
function renderPicker(scene, state2) {
  if (byId("flycolor").hidden || !open) return;
  if (scene?.id !== open.scene) return closeFlyout();
  open.show(scene, state2);
}

// src/ui/operate/faders.ts
function faderControl(scene, param, send2) {
  const animated = !!scene.controls.animations?.[param.name];
  const isIntensity = param.name === AUDIO;
  const valueText = html2`<span class="v"></span>`;
  const show4 = (value) => valueText.textContent = isIntensity ? percent(value) : formatValue(value);
  const moved = (value) => {
    show4(value);
    send2(value);
  };
  const held3 = (holding) => holding ? startEditing(param.name) : stopEditing();
  const slider = fader(param.min, param.max, param.default, moved, held3, animated && "off");
  const over = isIntensity ? html2`<span class="nobeat">intensity</span>` : beatButton(scene, param);
  const box = html2`<div class=${classes("ctrl vert", animated && "animated")} data-name=${param.name}>
    <b title=${param.label}>${param.label}</b>${valueText}${over}${slider}<span class="fn"></span>
  </div>`;
  return asControl(box, (value) => {
    if (typeof value !== "number") return;
    slider.show(value);
    show4(value);
  });
}
function colorControl(scene, param) {
  const animated = !!scene.controls.animations?.[param.name];
  let dragging3 = false;
  const valueText = html2`<span class="v"></span>`;
  const show4 = (color) => {
    valueText.textContent = toHex(color);
    head2.style.background = toHex(color);
    head2.classList.toggle("light", isLight(color));
  };
  const turned = (pos) => sendSoon(scene.id + "\n" + param.name, onScene(scene.id, { do: "hue", name: param.name, pos }));
  const hue = fader(0, 1, 0, turned, (holding) => dragging3 = holding, classes("hue", animated && "off"));
  const head2 = html2`<button class="chead opens" title="any colour, and the scene's colours together" onclick=${() => openPicker(scene, param.name, head2)}><b>${param.label}</b>${valueText}</button>`;
  const box = html2`<div class=${classes("ctrl vert", animated && "animated")} data-name=${param.name}>
    ${head2}${beatButton(scene, param)}${hue}<span class="fn"></span>
  </div>`;
  return asControl(box, (value, huePos) => {
    if (!Array.isArray(value)) return;
    show4(value);
    if (!dragging3 && huePos != null) hue.show(huePos);
  });
}

// src/ui/operate/pad.ts
function meSize(fallback) {
  return state?.mes?.[state.activeMe]?.size ?? fallback;
}
function pointRange(param) {
  const { min, max } = param;
  if (Array.isArray(min) && Array.isArray(max) && max[0] > min[0] && max[1] > min[1]) return { min, max };
  const defaults = Array.isArray(param.default) ? param.default : [];
  const inPixels = defaults.some((v) => Math.abs(v) > 1);
  return { min: [0, 0], max: inPixels ? meSize([1920, 1080]) : [1, 1] };
}
function pointControl(param, send2) {
  const range = pointRange(param);
  const size = meSize([16, 9]);
  let point = [0, 0];
  const fraction = (v, k) => (v - range.min[k]) / (range.max[k] - range.min[k]);
  const clamp2 = (x) => Math.max(0, Math.min(1, x));
  const show4 = () => {
    const left = clamp2(fraction(point[0], 0)) * 100 + "%";
    const top = (1 - clamp2(fraction(point[1], 1))) * 100 + "%";
    dot.style.left = vertical.style.left = left;
    dot.style.top = horizontal.style.top = top;
    valueText.textContent = point.map(formatValue).join(", ");
  };
  const moveTo = (ev) => {
    const r = pad.getBoundingClientRect();
    const fx = clamp2((ev.clientX - r.left) / r.width);
    const fy = clamp2(1 - (ev.clientY - r.top) / r.height);
    point = [range.min[0] + fx * (range.max[0] - range.min[0]), range.min[1] + fy * (range.max[1] - range.min[1])];
    show4();
    send2(point);
  };
  const grab = (ev) => {
    startEditing(param.name);
    pad.setPointerCapture(ev.pointerId);
    moveTo(ev);
  };
  const drag2 = (ev) => {
    if (pad.hasPointerCapture(ev.pointerId)) moveTo(ev);
  };
  const letGo = () => doneEditing(param.name);
  const reset = () => {
    point = [...param.default];
    show4();
    send2(point);
  };
  const horizontal = html2`<div class="hx"></div>`;
  const vertical = html2`<div class="hy"></div>`;
  const dot = html2`<div class="dot"></div>`;
  const pad = html2`<div class="pad" style=${{ aspectRatio: `${size[0]} / ${size[1]}` }} onpointerdown=${grab} onpointermove=${drag2} onpointerup=${letGo} onpointercancel=${letGo} ondblclick=${reset}>
    ${horizontal}${vertical}${dot}
  </div>`;
  const valueText = html2`<span></span>`;
  const box = html2`<div class="ctrl other point" data-name=${param.name}>
    <div class="cl"><b>${param.label}</b>${valueText}</div>
    ${pad}
  </div>`;
  return asControl(box, (value) => {
    if (!Array.isArray(value)) return;
    point = [Number(value[0]) || 0, Number(value[1]) || 0];
    show4();
  });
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
var shortName = (choice2) => choice2.replace(/^show:images\//, "");
function imageControl(scene, param, send2) {
  const thumbnail = (choice2) => `/api/image?id=${encodeURIComponent(scene.id)}&f=${encodeURIComponent(choice2)}`;
  const choose2 = (choice2) => {
    control2.sync(choice2);
    send2(choice2);
  };
  const buttons = (scene.images ?? []).map(
    (choice2) => html2`<button title=${choice2} data-choice=${choice2} onclick=${() => choose2(choice2)}><img loading="lazy" src=${thumbnail(choice2)}><span>${shortName(choice2)}</span></button>`
  );
  const picked = async (ev) => {
    const file = ev.target;
    const chosen = file.files?.[0];
    if (!chosen) return;
    picker.firstChild.textContent = "uploading…";
    const uploaded = await upload(chosen);
    if (uploaded !== null) choose2(uploaded);
    picker.firstChild.textContent = "＋ upload";
    file.value = "";
  };
  const picker = html2`<label>＋ upload<input type="file" accept="image/png,image/jpeg,image/webp" onchange=${picked}></label>`;
  const valueText = html2`<span></span>`;
  const box = html2`<div class="ctrl wide other image" data-name=${param.name}>
    <div class="cl"><b>${param.label}</b>${valueText}</div>
    <div class="imgs">${buttons}${picker}</div>
  </div>`;
  const control2 = asControl(box, (value) => {
    valueText.textContent = shortName(String(value ?? ""));
    for (const b of buttons) b.classList.toggle("on", b.dataset.choice === value);
  });
  return control2;
}

// src/ui/operate/controls.ts
var AUDIO = "@audio";
function ranged(p) {
  return p.kind === "float" && p.min !== null && p.max !== null && p.max > p.min;
}
function hasFader(p) {
  return ranged(p) || p.kind === "color";
}
function asControl(box, sync) {
  return Object.assign(box, { sync });
}
function onAir(id) {
  return (state?.mes ?? []).some((me) => {
    const mixingIn = me.transitionPosition != null && me.preview?.scene === id;
    return me.program?.scene === id || mixingIn || (me.dsks ?? []).some((dsk) => dsk.source === id && dsk.level > 0);
  });
}
function numberControl(scene, param, send2) {
  const animated = !!scene.controls.animations?.[param.name];
  const valueText = html2`<span class="v"></span>`;
  const typed = (ev) => {
    const value = parseFloat(ev.target.value);
    if (!Number.isFinite(value)) return;
    valueText.textContent = formatValue(value);
    send2(value);
  };
  const input2 = html2`<input type="number" step="any" value=${param.default} disabled=${animated} oninput=${typed} ${whileEditing(param.name)}>`;
  const box = html2`<div class=${classes("ctrl", animated && "animated", "other float")} data-name=${param.name}>
    <div class="cl"><b>${param.label}</b>${valueText}${animationButton(scene, param)}</div>
    ${input2}
  </div>`;
  return asControl(box, (value) => {
    if (typeof value !== "number") return;
    input2.value = String(value);
    valueText.textContent = formatValue(value);
  });
}
function switchControl(param, send2) {
  const flip = () => {
    const on = !button.classList.contains("on");
    control2.sync(on);
    send2(on);
  };
  const button = html2`<button class="toggle" onclick=${flip}></button>`;
  const box = html2`<div class="ctrl other bool" data-name=${param.name}>
    <div class="cl"><b>${param.label}</b><span></span></div>
    ${button}
  </div>`;
  const control2 = asControl(box, (value) => {
    button.classList.toggle("on", !!value);
    button.textContent = value ? "on" : "off";
  });
  return control2;
}
function choiceControl(param, send2) {
  const buttons = param.values.map((value, k) => {
    const choose2 = () => {
      control2.sync(value);
      send2(value);
    };
    return html2`<button onclick=${choose2}>${param.labels[k] ?? String(value)}</button>`;
  });
  const box = html2`<div class="ctrl other choice" data-name=${param.name}>
    <div class="cl"><b>${param.label}</b><span></span></div>
    <div class="mseg">${buttons}</div>
  </div>`;
  const control2 = asControl(box, (chosen) => buttons.forEach((b, k) => b.classList.toggle("on", param.values[k] === chosen)));
  return control2;
}
function textControl(scene, param, send2) {
  const typed = () => {
    if (!onAir(scene.id)) send2(input2.value);
  };
  const entered = () => send2(input2.value);
  const input2 = html2`<input type="text" oninput=${typed} onchange=${entered} ${whileEditing(param.name)}>`;
  const box = html2`<div class="ctrl other text" data-name=${param.name}>
    <div class="cl"><b>${param.label}</b><span></span></div>
    ${input2}
  </div>`;
  return asControl(box, (value) => {
    input2.value = String(value ?? "");
  });
}
function eventControl(param, send2) {
  const fire = () => send2(true);
  const box = html2`<div class="ctrl other event" data-name=${param.name}>
    <div class="cl"><b>${param.label}</b><span></span></div>
    <button class="fire" onclick=${fire}>fire</button>
  </div>`;
  return asControl(box, () => {
  });
}
function control(scene, param) {
  const send2 = (value) => setParam(scene.id, param.name, value);
  switch (param.kind) {
    case "float":
      return ranged(param) ? faderControl(scene, param, send2) : numberControl(scene, param, send2);
    case "bool":
      return switchControl(param, send2);
    case "choice":
      return choiceControl(param, send2);
    case "color":
      return colorControl(scene, param);
    case "point":
      return pointControl(param, send2);
    case "image":
      return imageControl(scene, param, send2);
    case "text":
      return textControl(scene, param, send2);
    case "event":
      return eventControl(param, send2);
  }
}

// src/ui/operate/timeline/transport.ts
var HOLD_MS = 800;
function command(scene, what) {
  send({ timeline: scene, ...what });
}
var said = /* @__PURE__ */ new Map();
function positionOf(scene) {
  const state2 = currentState().timelines.find((timeline2) => timeline2.scene === scene);
  if (!state2) return 0;
  let last = said.get(scene);
  if (last?.state !== state2) said.set(scene, last = { state: state2, at: performance.now() });
  const since = Math.min(1, (performance.now() - last.at) / 1e3);
  return state2.position + (state2.playing ? since : 0);
}
function timeText(seconds) {
  const tenths = Math.floor(seconds * 10 + 0.01);
  return `${Math.floor(tenths / 600)}:${(tenths % 600 / 10).toFixed(1).padStart(4, "0")}`;
}
function playOrStop(scene) {
  const state2 = currentState().timelines.find((timeline2) => timeline2.scene === scene);
  if (state2) command(scene, { do: state2.playing ? "stop" : "play" });
}
function transport(scene) {
  const play = html2`<button class="transport__button transport__button--play" aria-label="Play or stop" title="play / stop (Space)"></button>`;
  onPress(play, () => playOrStop(scene));
  const rewind = html2`<button class="transport__button" title="to the start (Home)" onclick=${() => command(scene, { do: "seek", at: 0 })}>⇤</button>`;
  const position = html2`<b class="transport__position"></b>`;
  const lock = html2`<button class="transport__button transport__button--lock"></button>`;
  let holding;
  const letGo = () => {
    clearTimeout(holding);
    lock.classList.remove("transport__button--holding");
  };
  const locked = () => !!currentState().timelines.find((timeline2) => timeline2.scene === scene)?.locked;
  lock.addEventListener("pointerdown", () => {
    if (!locked()) return command(scene, { do: "lock", locked: true });
    lock.classList.add("transport__button--holding");
    holding = setTimeout(() => {
      letGo();
      command(scene, { do: "lock", locked: false });
    }, HOLD_MS);
  });
  for (const over of ["pointerup", "pointerleave", "pointercancel"]) lock.addEventListener(over, letGo);
  lock.oncontextmenu = (ev) => ev.preventDefault();
  const box = html2`<div class="transport">${play}${rewind}${position}${lock}</div>`;
  const sync = () => {
    const state2 = currentState().timelines.find((timeline2) => timeline2.scene === scene);
    if (!state2) return;
    play.classList.toggle("transport__button--playing", state2.playing);
    position.textContent = timeText(positionOf(scene));
    lock.hidden = !state2.onAir;
    lock.classList.toggle("transport__button--unlocked", !state2.locked);
    lock.textContent = state2.locked ? "ON AIR, locked: hold to edit" : "ON AIR: edits show at once. Lock";
  };
  return Object.assign(box, { sync });
}

// src/ui/operate/timeline/library.ts
var NEW_SECONDS = 8;
function scenes() {
  return columns().map((i) => currentState().scenes[i]).filter((scene) => scene.kind !== "timeline");
}
function newClip(now, scene, id, preset) {
  const known = now.presets[scene.id];
  const slots = known ?? scene.controls.presets ?? {};
  const first = Object.keys(slots).map(Number).sort((a, b) => a - b)[0];
  const slot2 = preset ?? first;
  const next = known || first === void 0 ? now : { ...now, presets: { ...now.presets, [scene.id]: slots } };
  const clip = { id, start: 0, length: NEW_SECONDS, scene: scene.id, fade: 0, ...slot2 !== void 0 && { preset: slot2 } };
  return { timeline: next, clip };
}
var builtFrom = "";
function renderLibrary() {
  const list = scenes();
  const from2 = JSON.stringify([editable(), list.map((scene) => [scene.id, scene.thumbnail, lookOf(scene).name])]);
  if (from2 === builtFrom) return;
  builtFrom = from2;
  morphChildren(byId("tllib"), list.map(tile));
}
function tile(scene) {
  const picture = scene.thumbnail ? `background-image: url("${scene.thumbnail}");` : null;
  const press = (ev) => {
    if (ev.button !== 0 || !editable()) return;
    const name = nameOf(scene.id);
    const now = currentState().scenes.find((other) => other.id === scene.id) ?? scene;
    const says = () => byId("hint").textContent = `drag ${name} into a track`;
    dragScene(ev, (before2, id) => newClip(before2, now, id), html2`<div class="tile scene-library__ghost" style=${picture}><span>${name}</span></div>`, says);
  };
  return html2`<div class="tile scene-library__scene" style=${picture} title=${`${nameOf(scene.id)}: drag it into a track`} onpointerdown=${press}><span>${nameOf(scene.id)}</span></div>`;
}
function addScene(anchor, target, time, x) {
  const now = timeline();
  const panel = byId("flytimeline");
  if (!now) return;
  const choose2 = (scene, preset) => {
    closeFlyout();
    change2((before2) => {
      const id = freshId(before2);
      const made = newClip(before2, scene, id, preset);
      selectClip(id);
      const free = clipAt(before2, target, time) ? Infinity : Math.min(Infinity, ...clipsOn(before2, target).filter((clip) => clip.start > time).map((clip) => clip.start - time));
      return withClip(made.timeline, target, { ...made.clip, start: Math.max(0, time), length: Math.min(NEW_SECONDS, free) });
    });
  };
  const wanted = scenes().filter((scene) => lookOf(scene).role === "key" === (target.dsk !== void 0));
  const rows = [...wanted, ...scenes().filter((scene) => !wanted.includes(scene))].map((scene) => {
    const slots = Object.keys(now.presets[scene.id] ?? scene.controls.presets ?? {}).map(Number);
    const picture = scene.thumbnail ? `background-image: url("${scene.thumbnail}");` : null;
    return html2`<div class="add-scene">
      <button class="tile add-scene__scene" style=${picture} onclick=${() => choose2(scene)}><span>${nameOf(scene.id)}</span></button>
      ${slots.map((slot2) => html2`<button class="add-scene__preset" onclick=${() => choose2(scene, slot2)} aria-label=${`${nameOf(scene.id)} preset ${slot2}`}>${slot2}</button>`)}
    </div>`;
  });
  panel.replaceChildren(html2`<h4>Scene, and its presets</h4>`, ...rows);
  if (openFlyout(panel, anchor) && x !== void 0) panel.style.left = `${Math.max(8, Math.min(innerWidth - panel.offsetWidth - 8, x))}px`;
}
function newTimeline(anchor, make) {
  const { groups, scenes: all, timelines } = currentState();
  const usual = all.find((scene) => scene.id === (ui.timeline ?? timelines[0]?.scene))?.group ?? 0;
  const name = html2`<input class="nm new-timeline__name" type="text" maxlength="60" placeholder="name" enterkeyhint="done">`;
  const group = html2`<select class="new-timeline__groups">${groups.map((one, i) => html2`<option value=${one.name} selected=${i === usual}>${one.name}</option>`)}</select>`;
  const create = () => {
    if (!name.value.trim()) return name.focus();
    closeFlyout();
    make(group.value, name.value.trim());
    redraw();
  };
  name.onkeydown = (ev) => {
    ev.stopPropagation();
    if (ev.key === "Enter") create();
  };
  const panel = byId("flytimeline");
  panel.replaceChildren(html2`<h4>New timeline</h4>`, html2`<div class="new-timeline">${name}<label class="new-timeline__group">in the group ${group}</label><button class="new-timeline__create" onclick=${create}>Create</button></div>`);
  if (openFlyout(panel, anchor)) name.focus();
}

// src/ui/operate/timeline/tracks.ts
var SNAPS_PX = 9;
var CLICK_PX = 4;
var LONGEST_VIEW = 400;
var scroller = () => byId("tlscroll");
var song = () => byId("tlsong");
var px = (seconds) => `${(seconds * ui.pixelsPerSecond).toFixed(1)}px`;
function targets() {
  const known = currentState().mes.flatMap((me) => [...(me.dsks ?? []).map((_, dsk) => ({ me: me.name, dsk })), { me: me.name }]);
  const others = (timeline()?.tracks ?? []).filter((track) => track.clips.length && !known.some((target) => sameTarget(target, track.target)));
  return [...known, ...others.map((track) => track.target)];
}
function targetName(target) {
  return target.dsk === void 0 ? target.me : `${target.me} KEY ${target.dsk + 1}`;
}
var length = (now) => Math.max(60, endOfAll(now) + 30);
function clipBox(clip, scenes2) {
  const scene = scenes2.get(clip.scene);
  const own = Object.keys(clip.values ?? {}).length > 0;
  const moments = [...new Set(Object.values(clip.keyframes ?? {}).flatMap((keyframes) => keyframes.map((keyframe) => keyframe.at.toFixed(2))))].map(Number);
  const picture = scene?.thumbnail ? { backgroundImage: `url("${scene.thumbnail}")` } : {};
  const label = `${nameOf(clip.scene)}${clip.preset ? ` ${clip.preset}` : ""}${own ? " *" : ""}`;
  return html2`<div class=${classes("clip", clip.id === ui.clip && "clip--selected", !scene && "clip--missing", !editable() && "clip--locked")} data-clip=${clip.id} title=${scene ? label : `${clip.scene}: not in the show`} style=${{ left: px(clip.start), width: px(clip.length), ...picture }}>
    ${clip.fade > 0 ? html2`<i class="clip__fade" style=${{ width: px(clip.fade) }}></i>` : null}
    <b class="clip__name">${label}</b>
    ${moments.filter((at) => at >= -0.01 && at <= clip.length + 0.01).map((at) => html2`<i class="clip__keyframe" style=${{ left: px(at) }}></i>`)}
    <i class="clip__edge clip__edge--start" data-edge="start"></i><i class="clip__edge clip__edge--end" data-edge="end"></i>
    <i class="clip__fade-handle" data-edge="fade" style=${{ left: px(clip.fade) }}></i>
  </div>`;
}
function ruler(seconds) {
  const every = [1, 2, 5, 10, 20, 30, 60].find((n) => n * ui.pixelsPerSecond >= 56) ?? 120;
  const marks = Array.from({ length: Math.ceil(seconds / every) }, (_, i) => html2`<span class="tracks__time" style=${{ left: px(i * every) }}>${timeText(i * every).replace(/\.0$/, "")}</span>`);
  return html2`<div class="tracks__ruler">${marks}</div>`;
}
var builtFrom2 = "";
function renderTracks() {
  const now = timeline();
  const shown3 = targets();
  const scenes2 = currentState().scenes;
  const from2 = JSON.stringify([ui.timeline, contentVersion(), ui.clip, ui.pixelsPerSecond, shown3, editable(), scenes2.map((scene) => scene.thumbnail)]);
  if (from2 !== builtFrom2) {
    builtFrom2 = from2;
    const byScene = new Map(scenes2.map((scene) => [scene.id, scene]));
    byId("tlheads").replaceChildren(html2`<div class="tracks__ruler"></div>`, ...shown3.map(head));
    const lanes = shown3.map((target, i) => html2`<div class=${classes("tracks__lane", target.dsk !== void 0 && "tracks__lane--key")} data-lane=${i}>${now ? clipsOn(now, target).map((clip) => clipBox(clip, byScene)) : null}</div>`);
    const seconds = now ? length(now) : 60;
    song().style.width = px(seconds);
    song().replaceChildren(ruler(seconds), ...lanes, html2`<div class="tracks__snap" id="tlsnap" hidden></div>`, html2`<div class="tracks__playhead" id="tlhead"></div>`);
  }
  movePlayhead();
}
function head(target) {
  const add = html2`<button class="tracks__add" title="a scene at the playhead" aria-label=${`add to ${targetName(target)}`} disabled=${!editable()} onclick=${() => addScene(add, target, positionOf(ui.timeline))}>+</button>`;
  return html2`<div class=${classes("tracks__head", target.dsk !== void 0 && "tracks__head--key")}><span class="tracks__name">${targetName(target)}</span>${add}</div>`;
}
function movePlayhead() {
  const line = document.getElementById("tlhead");
  const state2 = openTimeline();
  if (!line || !state2) return;
  const at = positionOf(state2.scene) * ui.pixelsPerSecond;
  line.style.transform = `translateX(${at.toFixed(1)}px)`;
  if (!state2.playing || dragging) return;
  const { scrollLeft, clientWidth } = scroller();
  if (at < scrollLeft || at > scrollLeft + clientWidth * 0.85) scroller().scrollLeft = at - clientWidth * 0.15;
}
function zoom(to, x = scroller().clientWidth / 2) {
  const now = timeline();
  const box = scroller();
  const at = (box.scrollLeft + x) / ui.pixelsPerSecond;
  const all = (box.clientWidth || 900) / (now ? length(now) : 60);
  ui.pixelsPerSecond = Math.min(LONGEST_VIEW, Math.max(all, to));
  renderTracks();
  box.scrollLeft = at * ui.pixelsPerSecond - x;
}
function snapped(now, time, not) {
  if (!ui.snaps) return { time: Math.max(0, time), hit: false };
  const reach = SNAPS_PX / ui.pixelsPerSecond;
  const clips = now.tracks.flatMap((track) => track.clips).filter((clip) => clip.id !== not);
  const edges = [0, positionOf(ui.timeline), ...clips.flatMap((clip) => [clip.start, endOf(clip)])];
  if (ui.pixelsPerSecond >= 14) edges.push(Math.round(time));
  const nearest = edges.reduce((best, edge) => Math.abs(edge - time) < Math.abs(best - time) ? edge : best, Infinity);
  return Math.abs(nearest - time) <= reach ? { time: nearest, hit: true } : { time: Math.max(0, time), hit: false };
}
function showSnap(time) {
  const line = document.getElementById("tlsnap");
  if (!line) return;
  line.hidden = time === null;
  if (time !== null) line.style.transform = `translateX(${px(time)})`;
}
function placed(now, start2, seconds, not) {
  const a = snapped(now, start2, not);
  const b = snapped(now, start2 + seconds, not);
  const byEnd = b.hit && b.time >= seconds && (!a.hit || Math.abs(b.time - seconds - start2) < Math.abs(a.time - start2));
  if (byEnd) return { start: b.time - seconds, line: b.time };
  return { start: a.time, line: a.hit ? a.time : null };
}
var dragging = false;
var timeAt = (ev) => (ev.clientX - song().getBoundingClientRect().left) / ui.pixelsPerSecond;
function targetAt(ev) {
  const lane = [...song().querySelectorAll(".tracks__lane")].find((box) => {
    const at = box.getBoundingClientRect();
    return ev.clientY >= at.top && ev.clientY < at.bottom;
  });
  return lane && targets()[Number(lane.dataset.lane)];
}
function follow2(down, move, done2) {
  let moved = false;
  const onMove = (ev) => {
    if (ev.pointerId !== down.pointerId) return;
    if (!moved) {
      if (Math.hypot(ev.clientX - down.clientX, ev.clientY - down.clientY) < CLICK_PX) return;
      moved = dragging = true;
      byId("timelines").setPointerCapture(ev.pointerId);
    }
    const box = scroller().getBoundingClientRect();
    if (ev.clientX > box.right - 28) scroller().scrollLeft += 14;
    else if (ev.clientX > box.left && ev.clientX < box.left + 28) scroller().scrollLeft -= 14;
    move(ev);
  };
  const onEnd = (ev) => {
    if (ev.pointerId !== down.pointerId) return;
    for (const [type, listener] of listeners) removeEventListener(type, listener);
    dragging = false;
    showSnap(null);
    done2(moved, ev.type === "pointerup");
  };
  const listeners = [
    ["pointermove", onMove],
    ["pointerup", onEnd],
    ["pointercancel", onEnd]
  ];
  for (const [type, listener] of listeners) addEventListener(type, listener);
}
function selectClip(id) {
  ui.clip = id;
}
function dragClip(down, id, edge, redraw2) {
  const from2 = timeAt(down);
  const wasSelected = ui.clip === id;
  if (down.pointerType === "touch" && !wasSelected) return;
  if (!wasSelected) {
    selectClip(id);
    redraw2();
  }
  const change3 = (ev) => {
    const now = begin();
    const found = now && findClip(now, id);
    if (!now || !found) return;
    const by = timeAt(ev) - from2;
    const { clip } = found;
    let { target } = found;
    let next = clip;
    let line = null;
    if (edge === "fade") next = { ...clip, fade: Math.min(clip.length, Math.max(0, clip.fade + by)) };
    else if (edge === "start") {
      const to = snapped(now, clip.start + by, id);
      line = to.hit ? to.time : null;
      next = startingAt(clip, Math.min(to.time, endOf(clip) - SHORTEST));
    } else if (edge === "end") {
      const to = snapped(now, endOf(clip) + by, id);
      line = to.hit ? to.time : null;
      const seconds = Math.max(SHORTEST, to.time - clip.start);
      next = { ...clip, length: seconds, fade: Math.min(clip.fade, seconds) };
    } else {
      const to = placed(now, clip.start + by, clip.length, id);
      line = to.line;
      next = { ...clip, start: to.start };
      target = targetAt(ev) ?? target;
    }
    during(withClip(now, target, next));
    showSnap(line);
  };
  follow2(down, change3, (moved, kept2) => {
    if (moved) end(kept2);
  });
}
function dragScene(down, make, ghost, clicked) {
  let id = null;
  let over = false;
  const move = (ev) => {
    const now = begin();
    if (!now) return;
    id ??= freshId(now);
    if (!ghost.isConnected) document.body.append(ghost);
    ghost.style.left = `${ev.clientX + 10}px`;
    ghost.style.top = `${ev.clientY + 8}px`;
    const box = scroller().getBoundingClientRect();
    const target = ev.clientX >= box.left && ev.clientX <= box.right ? targetAt(ev) : void 0;
    const made = target && make(now, id);
    over = !!made;
    ghost.hidden = over;
    if (!target || !made) {
      during(now);
      return showSnap(null);
    }
    const to = placed(now, timeAt(ev), made.clip.length, id);
    selectClip(id);
    during(withClip(made.timeline, target, { ...made.clip, start: to.start }));
    showSnap(to.line);
  };
  follow2(down, move, (moved, kept2) => {
    ghost.remove();
    if (!moved) return clicked();
    if (!over || !kept2) selectClip(null);
    end(over && kept2);
  });
}
function startTracks(redraw2) {
  const seek = (ev) => {
    if (ui.timeline) command(ui.timeline, { do: "seek", at: Math.max(0, timeAt(ev)) });
  };
  song().addEventListener("pointerdown", (ev) => {
    if (ev.button !== 0) return;
    const pressed = ev.target;
    if (pressed.closest(".tracks__ruler")) {
      seek(ev);
      return follow2(ev, seek, () => {
      });
    }
    const clip = pressed.closest(".clip");
    if (clip) dragClip(ev, Number(clip.dataset.clip), pressed.dataset.edge, redraw2);
  });
  song().addEventListener("click", (ev) => {
    const pressed = ev.target;
    const clip = pressed.closest(".clip");
    const id = clip ? Number(clip.dataset.clip) : null;
    if (pressed.closest(".tracks__ruler") || id === ui.clip) return;
    selectClip(id);
    redraw2();
  });
  song().addEventListener("dblclick", (ev) => {
    const pressed = ev.target;
    const lane = pressed.closest(".tracks__lane");
    const target = targetAt(ev);
    if (lane && target && !pressed.closest(".clip") && editable()) addScene(lane, target, timeAt(ev), ev.clientX);
  });
  const box = scroller();
  const wheel = (ev) => {
    if (!ev.ctrlKey && !ev.metaKey) return;
    ev.preventDefault();
    zoom(ui.pixelsPerSecond * Math.exp(-ev.deltaY * 0.01), ev.clientX - box.getBoundingClientRect().left);
  };
  box.addEventListener("wheel", wheel, { passive: false });
  let pinch = null;
  const apart = ([a, b]) => Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY);
  box.addEventListener("touchstart", (ev) => pinch = ev.touches.length === 2 ? { apart: apart(ev.touches), scale: ui.pixelsPerSecond } : null, { passive: true });
  const pinched = (ev) => {
    if (!pinch || ev.touches.length !== 2) return;
    ev.preventDefault();
    const middle = (ev.touches[0].clientX + ev.touches[1].clientX) / 2;
    zoom(pinch.scale * apart(ev.touches) / pinch.apart, middle - box.getBoundingClientRect().left);
  };
  box.addEventListener("touchmove", pinched, { passive: false });
}

// src/ui/operate/timeline/clip-strip.ts
var PRESET_SLOTS = 14;
var HOLD_MS2 = 600;
function atPlayhead(clip) {
  const at = positionOf(ui.timeline) - clip.start;
  return { at: Math.min(clip.length, Math.max(0, at)), inside: at >= -0.01 && at <= clip.length + 0.01 };
}
function changeClip(id, how) {
  change2((now) => {
    const found = findClip(now, id);
    return found ? withClip(now, found.target, how(found.clip)) : now;
  });
}
var held2 = null;
var stored = false;
function setValue(id, name, value) {
  const clip = findClip(timeline(), id)?.clip;
  if (!clip) return;
  const { at, inside } = atPlayhead(clip);
  if (keyframesOf(clip, name).length && !inside && !held2) return;
  if (!held2) return changeClip(id, (now2) => withValue(now2, name, at, value));
  const now = begin();
  const found = now && findClip(now, id);
  if (found) during(withClip(now, found.target, withValue(found.clip, name, held2.at, value)));
}
function hold(id, name, on) {
  const clip = timeline() && findClip(timeline(), id)?.clip;
  if (on && !held2 && clip && begin()) held2 = { name, at: atPlayhead(clip).at };
  if (on || !held2) return;
  held2 = null;
  end();
}
function toKeyframe(id, name, by) {
  const found = findClip(timeline(), id);
  if (!found) return;
  const now = positionOf(ui.timeline);
  const all = clipsOn(timeline(), found.target).filter((clip) => clip.scene === found.clip.scene).flatMap((clip) => keyframesOf(clip, name).filter((keyframe) => keyframe.at >= -0.01 && keyframe.at <= clip.length).map((keyframe) => ({ clip: clip.id, at: clip.start + keyframe.at })));
  const next = all.filter(({ at }) => (at - now) * by > 0.03).sort((a, b) => (a.at - b.at) * by)[0];
  if (!next) return;
  ui.clip = next.clip;
  command(ui.timeline, { do: "seek", at: next.at });
}
function input(scene, param, id) {
  const send2 = (value) => setValue(id, param.name, value);
  const holding = (on) => hold(id, param.name, on);
  const text = html2`<span class="v"></span>`;
  const label = html2`<b title=${param.label}>${param.label}</b>`;
  if (ranged(param)) {
    const slider = fader(param.min, param.max, param.default, send2, holding);
    const box = html2`<div class="ctrl vert">${label}${text}${slider}</div>`;
    return asControl(box, (value) => {
      if (typeof value !== "number") return;
      slider.show(value);
      text.textContent = formatValue(value);
    });
  }
  switch (param.kind) {
    case "bool":
      return switchControl(param, send2);
    case "choice":
      return choiceControl(param, send2);
    case "point":
      return pointControl(param, send2);
    case "image":
      return imageControl(scene, param, send2);
    case "color": {
      let alpha = 1;
      const field = html2`<input class="clip-strip__color" type="color" oninput=${() => (holding(true), send2(fromHex(field.value, alpha)))} onchange=${() => holding(false)}>`;
      const box = html2`<div class="ctrl vert">${label}${text}${field}</div>`;
      return asControl(box, (value) => {
        if (!Array.isArray(value)) return;
        alpha = value[3] ?? 1;
        field.value = text.textContent = toHex(value);
      });
    }
    default: {
      const number = param.kind === "float";
      const entered = () => number ? Number.isFinite(parseFloat(field.value)) && send2(parseFloat(field.value)) : send2(field.value);
      const field = html2`<input type=${number ? "number" : "text"} step="any" onchange=${entered}>`;
      const box = html2`<div class=${classes("ctrl other", number ? "float" : "text")}><div class="cl">${label}</div>${field}</div>`;
      return asControl(box, (value) => {
        if (document.activeElement !== field) field.value = String(value ?? "");
      });
    }
  }
}
function valueControl(scene, param, id) {
  const control2 = input(scene, param, id);
  control2.dataset.name = param.name;
  const setOrRemove = () => changeClip(id, (clip) => {
    const { at, inside } = atPlayhead(clip);
    if (!inside) return clip;
    if (keyframeAt(clip, param.name, at)) return withoutKeyframe(clip, param.name, at);
    return withKeyframe(clip, param.name, at, valueOf(timeline(), clip, param, at));
  });
  control2.append(html2`<div class="keyframe-nav">
    <button class="keyframe-nav__button" title="the keyframe before" aria-label=${`${param.label}: keyframe before`} onclick=${() => toKeyframe(id, param.name, -1)}>‹</button>
    <button class="keyframe-nav__button" data-keyframe="here" title="a keyframe at the playhead: set, or removed" aria-label=${`${param.label}: keyframe here`} onclick=${setOrRemove}><i class="keyframe-nav__diamond"></i></button>
    <button class="keyframe-nav__button" title="the next keyframe" aria-label=${`${param.label}: next keyframe`} onclick=${() => toKeyframe(id, param.name, 1)}>›</button>
    <button class="keyframe-nav__button" data-keyframe="reset" title="back to the preset" aria-label=${`${param.label}: back to the preset`} onclick=${() => changeClip(id, (clip) => followingPreset(clip, param.name))}>↺</button>
  </div>`);
  return control2;
}
function slot(scene, params, id, k) {
  let holding;
  const store = () => {
    stored = true;
    button.classList.remove("holding");
    change2((now) => {
      const clip = findClip(now, id)?.clip;
      return clip ? storingPreset(now, id, k, params, atPlayhead(clip).at) : now;
    });
  };
  const press = () => {
    stored = false;
    if (!editable()) return;
    button.classList.add("holding");
    holding = setTimeout(store, HOLD_MS2);
  };
  const letGo = () => {
    clearTimeout(holding);
    button.classList.remove("holding");
  };
  const follow3 = () => {
    const justStored = stored;
    stored = false;
    if (justStored || !timeline()?.presets[scene.id]?.[k]) return;
    changeClip(id, (clip) => ({ ...clip, preset: k, values: {} }));
  };
  const button = html2`<button data-slot=${k} title="tap: the clip follows it · hold: store" onclick=${follow3} onpointerdown=${press} onpointerup=${letGo} onpointerleave=${letGo} onpointercancel=${letGo} oncontextmenu=${(ev) => ev.preventDefault()}>${k}</button>`;
  return button;
}
function build2(box, scene, clip, target) {
  const params = scene.params.filter((param) => param.kind !== "event");
  const values = params.map((param) => valueControl(scene, param, clip.id));
  const says = params.length ? null : html2`<p class="dim">${scene.paramsKnown ? "This scene has nothing to set." : "Its controls show here once it has run (cue it in Live, or play the timeline over it)."}</p>`;
  box.replaceChildren(
    html2`<div class="shead">
      <div class="sname"><div class="sline"><b>${nameOf(scene.id)}</b><span class="skind">clip on ${targetName(target)}</span></div></div>
      <div class="slots clip-strip__presets">${Array.from({ length: PRESET_SLOTS }, (_, i) => slot(scene, params, clip.id, i + 1))}</div>
    </div>`,
    html2`<div class="faders clip-strip__values">${values}</div>`
  );
  if (says) box.append(says);
}
var builtFrom3 = "";
function renderClipStrip() {
  const box = byId("tlstrip");
  const now = timeline();
  const found = now && findClip(now, ui.clip);
  if (!now || !found) {
    builtFrom3 = "";
    const says = now ? "Click a clip to set its values here. Add one with + in a track, or drag a scene into one." : "";
    if (box.textContent !== says) box.replaceChildren(html2`<p class="dim">${says}</p>`);
    return;
  }
  const { clip, target } = found;
  const scene = currentState().scenes.find((other) => other.id === clip.scene);
  if (!scene) {
    builtFrom3 = "";
    return box.replaceChildren(html2`<p class="dim">${clip.scene} is not in the show any more.</p>`);
  }
  const from2 = JSON.stringify([ui.timeline, clip.id, target, scene.id, scene.params, scene.paramsKnown, scene.images ?? null, nameOf(scene.id)]);
  if (from2 !== builtFrom3 && !held2) {
    builtFrom3 = from2;
    build2(box, scene, clip, target);
  }
  box.classList.toggle("clip-strip--locked", !editable());
  const { at, inside } = atPlayhead(clip);
  for (const control2 of box.querySelectorAll(".ctrl")) {
    const param = scene.params.find((other) => other.name === control2.dataset.name);
    if (!param) continue;
    const keyed = keyframesOf(clip, param.name).length > 0;
    const heldHere = held2?.name === param.name;
    control2.sync(valueOf(now, clip, param, heldHere ? held2.at : at));
    control2.classList.toggle("clip-strip__value--own", sets(clip, param.name));
    control2.querySelector(".vf")?.classList.toggle("off", keyed && !inside && !heldHere);
    const diamond = control2.querySelector('[data-keyframe="here"]');
    diamond.classList.toggle("keyframe-nav__button--keyed", keyed);
    diamond.classList.toggle("keyframe-nav__button--here", !!keyframeAt(clip, param.name, at));
    diamond.disabled = !inside;
    control2.querySelector('[data-keyframe="reset"]').disabled = !sets(clip, param.name);
  }
  const slots = now.presets[scene.id] ?? {};
  for (const button of box.querySelectorAll("[data-slot]")) {
    const k = Number(button.dataset.slot);
    button.classList.toggle("full", !!slots[k]);
    button.classList.toggle("clip-strip__preset--followed", clip.preset === k && !!presetOf(now, clip));
  }
}

// src/ui/operate/timeline/screen.ts
var awaited = null;
function open2(scene) {
  ui.timeline = scene;
  ui.clip = null;
  keep("cn-timeline", scene);
  redraw();
}
function choose(state2) {
  const made = awaited && state2.scenes.find((scene) => scene.kind === "timeline" && scene.name === awaited.name && state2.groups[scene.group]?.name === awaited.group);
  if (made && state2.timelines.some((timeline2) => timeline2.scene === made.id)) {
    awaited = null;
    ui.timeline = made.id;
    ui.clip = null;
    keep("cn-timeline", made.id);
  }
  if (!state2.timelines.some((timeline2) => timeline2.scene === ui.timeline)) ui.timeline = state2.timelines[0]?.scene ?? null;
}
function show2(how) {
  const state2 = currentState();
  const scene = ui.timeline;
  if (!scene) return;
  const plays = (me2) => timeline()?.tracks.some((track) => track.target.me === me2 && track.clips.length);
  const active = state2.mes[state2.activeMe];
  const me = active && plays(active.name) ? state2.activeMe : Math.max(0, state2.mes.findIndex((other) => plays(other.name)));
  const what = { do: how, scene };
  send({ me, ...what });
}
function splitAtPlayhead() {
  const at = positionOf(ui.timeline);
  change2((now) => {
    const selected2 = findClip(now, ui.clip);
    const under = selected2 ? [selected2.clip] : targets().flatMap((target) => clipAt(now, target, at) ?? []);
    return under.reduce((next, clip) => split(next, clip.id, at), now);
  });
}
function removeSelected() {
  const id = ui.clip;
  if (id === null || !editable()) return;
  ui.clip = null;
  change2((now) => withoutClip(now, id));
}
var driven = null;
function renderBar(state2) {
  const scene = ui.timeline;
  const bar2 = byId("tlbar");
  if (!scene) {
    driven = null;
    bar2.hidden = true;
    return;
  }
  bar2.hidden = false;
  if (driven?.scene !== scene) {
    driven = { scene, transport: transport(scene) };
    const button2 = (id, text, title, act) => html2`<button class="timeline-bar__button" id=${id} title=${title} onclick=${act}>${text}</button>`;
    bar2.replaceChildren(
      driven.transport,
      html2`<div class="timeline-bar__buses">${button2("tlpvw", "PVW", "on the preview of its MEs, to see it in the multiview", () => show2("cue"))}${button2("tlpgm", "PGM", "on the outputs, at once", () => show2("program"))}</div>`,
      html2`<span class="timeline-bar__gap"></span>`,
      button2("tlsnaps", "Snap", "edges attract (N)", toggleSnap),
      button2("tlsplit", "Split", "the clip in two at the playhead (S)", splitAtPlayhead),
      button2("tldelete", "Delete", "the selected clip (Delete)", removeSelected),
      button2("tlundo", "Undo", "Cmd Z", undo),
      button2("tlredo", "Redo", "Shift Cmd Z", redo),
      button2("tlout", "−", "a longer stretch in view", () => zoom(ui.pixelsPerSecond / 1.5)),
      button2("tlin", "+", "a shorter stretch in view", () => zoom(ui.pixelsPerSecond * 1.5)),
      button2("tlall", "Fit", "all of it in view", () => zoom(0))
    );
  }
  driven.transport.sync();
  const can = editable();
  const button = (id) => byId(id);
  button("tlpvw").classList.toggle("timeline-bar__button--cued", state2.mes.some((me) => me.preview?.scene === scene));
  button("tlpgm").classList.toggle("timeline-bar__button--live", state2.mes.some((me) => me.program?.scene === scene));
  button("tlsnaps").classList.toggle("timeline-bar__button--on", ui.snaps);
  button("tlsplit").disabled = !can;
  button("tldelete").disabled = !can || !timeline() || !findClip(timeline(), ui.clip);
  button("tlundo").disabled = !can || !canUndo();
  button("tlredo").disabled = !can || !canRedo();
}
function toggleSnap() {
  ui.snaps = !ui.snaps;
  redraw();
}
function renderList(state2) {
  const create = (ev) => newTimeline(ev.currentTarget, (group, name) => {
    awaited = { group, name };
    send({ do: "newTimeline", group, name });
    setTimeout(() => {
      if (awaited?.name !== name) return;
      awaited = null;
      byId("hint").textContent = currentState().log.findLast((line) => line.includes("new timeline")) ?? `${name}: not made`;
    }, 3e3);
  });
  const tabs = state2.timelines.map((timeline2) => html2`<button class=${classes("timeline-list__tab", timeline2.scene === ui.timeline && "timeline-list__tab--open", timeline2.onAir && "timeline-list__tab--live")} onclick=${() => open2(timeline2.scene)}>${nameOf(timeline2.scene)}</button>`);
  const says = state2.timelines.length ? null : html2`<p class="dim timeline-list__explanation">A timeline plays scenes at set times, on one ME or on several together. It is a scene itself: cue and take it like any other.</p>`;
  morphChildren(byId("tllist"), [...tabs, html2`<button id="tlnew" class="timeline-list__new opens" onclick=${create}>New timeline</button>`, ...says ? [says] : []]);
}
var listFrom = "";
function renderTimelines(state2) {
  choose(state2);
  const from2 = JSON.stringify([ui.timeline, state2.timelines.map(({ scene, onAir: onAir2 }) => [scene, onAir2, nameOf(scene)])]);
  if (from2 !== listFrom) {
    listFrom = from2;
    renderList(state2);
  }
  follow();
  renderBar(state2);
  const error = openTimeline()?.error;
  byId("tlerror").textContent = error ? `Its file cannot be read, so it cannot be changed here: ${error}` : "";
  for (const id of ["tllib", "tlstrip", "tltracks"]) byId(id).hidden = !ui.timeline;
  if (!ui.timeline) return;
  renderLibrary();
  renderClipStrip();
  renderTracks();
}
function timelineKey(ev) {
  const scene = ui.timeline;
  const key = ev.key.toLowerCase();
  if (!scene || ev.altKey) return;
  const seek = (at) => command(scene, { do: "seek", at: Math.max(0, at) });
  const act = {
    " ": () => playOrStop(scene),
    n: toggleSnap,
    s: splitAtPlayhead,
    delete: removeSelected,
    backspace: removeSelected,
    home: () => seek(0),
    arrowleft: () => seek(Math.ceil(positionOf(scene) - 0.02) - 1),
    arrowright: () => seek(Math.floor(positionOf(scene) + 0.02) + 1),
    escape: () => {
      if (ui.flyoutButton) return closeFlyout();
      ui.clip = null;
      redraw();
    }
  };
  const withModifier = ev.metaKey || ev.ctrlKey;
  const wanted = withModifier ? key === "z" ? ev.shiftKey ? redo : undo : void 0 : act[key];
  if (!wanted || ev.repeat && !key.startsWith("arrow") && key !== "z") return;
  ev.preventDefault();
  wanted();
}
startTracks(redraw);
function tick() {
  if (ui.screen === "timelines" && openTimelineIfAny()?.playing) {
    movePlayhead();
    driven?.transport.sync();
  }
  requestAnimationFrame(tick);
}
function openTimelineIfAny() {
  try {
    return openTimeline();
  } catch {
    return void 0;
  }
}
requestAnimationFrame(tick);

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
var secondsAgo = (seconds) => seconds ? `${seconds} s ago` : "now";
var thisSecond = () => Math.floor(Date.now() / 1e3);
function lastMinute(me) {
  const now = thisSecond();
  return (loads.get(me.name) ?? []).filter(([second]) => now - second < 60);
}
function recordLoad(me) {
  const now = thisSecond();
  const health = me.health;
  const past = lastMinute(me);
  if (health?.headroom != null && past.at(-1)?.[0] !== now) {
    const gpu = me.gpuParts ?? { air: 0, preview: 0 };
    const rest2 = Math.max(0, (health.load?.gpu ?? 0) - gpu.air - gpu.preview);
    past.push([now, 1 - health.headroom, gpu.air, gpu.preview, rest2]);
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
    const bar2 = svg2`<rect x=${i * 4} width="3" y=${30 - height} height=${height} rx="1" fill=${color} />`;
    bars.push(withTip(bar2, `${secondsAgo(59 - i)}: ${dropped} dropped`));
  });
  const uneven = me.displayFit?.fit === "uneven" && !health.recent.slice(-10).some((n) => n);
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
  const x = (second) => 238 - (now - second) * 4;
  const y = (used2) => 28 - Math.min(1, used2) * 26;
  const marks = [svg2`<line x1="0" x2="240" y1="2" y2="2" stroke="#5a5a5a" stroke-dasharray="2 3" />`];
  for (const [second, , ...parts] of past) {
    let top = 28;
    parts.forEach((part, k) => {
      const height = Math.min(part * 26, top - 2);
      if (height <= 0) return;
      top -= height;
      const bar2 = svg2`<rect x=${x(second) - 2} width="4" y=${top.toFixed(1)} height=${height.toFixed(1)} fill=${GPU_PARTS[k].color} />`;
      marks.push(withTip(bar2, `${secondsAgo(now - second)}: ${GPU_PARTS[k].name} ${percent(part)}`));
    });
  }
  let path = "";
  past.forEach(([second, total, ...parts], i) => {
    const gpu = parts.reduce((sum, part) => sum + part, 0);
    if (total <= gpu + 0.02) return;
    const continues = path && second - past[i - 1][0] < 4;
    path += `${continues ? "L" : "M"}${x(second)} ${y(total).toFixed(1)}`;
  });
  if (path) marks.push(svg2`<path d=${path} fill="none" stroke="#e6e6e6" stroke-width="1.5" stroke-linejoin="round" stroke-linecap="round" />`);
  const lastFive = past.slice(-5);
  const meanOf = (k) => lastFive.reduce((sum, second) => sum + second[k], 0) / (lastFive.length || 1);
  const mean = meanOf(1);
  const value = used == null ? "–" : (mean >= 0.9 ? "⚠ " : "") + percent(mean);
  let note;
  if (used == null) note = me.program ? "measuring" : "nothing on air";
  else if (health.limit !== "GPU") note = `limit: ${health.limit}`;
  else note = GPU_PARTS.map((part, k) => html2`<span><span style=${{ color: part.color }}>■</span>${part.short} ${Math.round(meanOf(k + 2) * 100)} </span>`);
  return sparkline("Load · last minute", loadHint(health), marks, value, note);
}
function loadHint(health) {
  const hint = "how much of a frame's time is used; at the dashed line (100 %) frames drop. Red: the patches on air, green: preview, grey: the mixer and the rest (all GPU); a white line: the CPU, where it is the limit. With little to do the Mac slows its GPU down, so a light patch can show 30 % too";
  const load2 = health.load;
  if (!load2) return hint;
  const gpu = load2.gpu != null ? percent(load2.gpu) + " (all patches and MEs)" : "not measured";
  const waiting = percent(Math.max(0, load2.patch - load2.patchWork));
  return hint + `

GPU ${gpu}
patch ${percent(load2.patch)} (computing ${percent(load2.patchWork)}, waiting ${waiting})
mixer CPU ${percent(load2.mixer)}`;
}
function reasons(me, health) {
  const why = [];
  if (me.displayFit?.fit === "uneven") why.push(`uneven motion: the display refreshes at ${Math.round(me.displayFit.hz)} Hz, this ME sends ${Math.round(1e3 / health.paceMs)} frames a second`);
  const cap = me.program && lookById(me.program.scene).frameRateCap;
  if (me.program && cap) why.push(`${nameOf(me.program.scene)} is set to ${cap.fps} renders a second`);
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
function renderHealth(state2) {
  const lines = state2.mes.flatMap((me) => {
    if (!me.health) return [];
    return [html2`<h4>${me.name} · ${me.size[0]}×${me.size[1]} · ${me.measuredFps.toFixed(0)} fps</h4>`, healthLine(me, me.health)];
  });
  byId("health").replaceChildren(...lines);
}
var frameMs = (cost) => Math.max(cost.ms, cost.gpuMs ?? 0);
var gpuText = (cost) => cost.gpuMs != null ? cost.gpuMs.toFixed(2) + " ms" : "not measured";
function showCost(button, scene, periodMs, cap) {
  const cost = scene?.cost?.live ? scene.cost : null;
  const bar2 = button.querySelector(".cost > span");
  const text = button.querySelector(".ms");
  if (!bar2 || !text) return;
  const share = cost ? frameMs(cost) / periodMs : 0;
  bar2.style.width = `${Math.min(100, share * 100)}%`;
  bar2.parentElement.className = "cost" + (share > 0.75 ? " hot" : share > 0.4 ? " warm" : "");
  if (!cost) {
    text.textContent = "";
    text.title = "";
    return;
  }
  const slower = cap || cost.fps < 0.9 * (1e3 / periodMs);
  text.textContent = `${frameMs(cost).toFixed(1)}${slower ? ` · ${cost.fps.toFixed(0)}/s` : ""}`;
  text.title = `per frame ${cost.ms.toFixed(2)} ms (max ${cost.maxMs.toFixed(1)}; ${cost.cpuMs.toFixed(2)} computing, the rest waiting), GPU ${gpuText(cost)}, ${cost.fps.toFixed(1)} frames/s, waited for the GPU turn ${cost.turnMs.toFixed(1)} ms`;
}
function costText(scene) {
  const cost = scene.cost?.live ? scene.cost : null;
  if (!cost) return "";
  return `${cost.ms.toFixed(2)} ms per frame (max ${cost.maxMs.toFixed(1)}; ${cost.cpuMs.toFixed(2)} computing, the rest waiting), GPU ${gpuText(cost)}, ${cost.fps.toFixed(1)} frames a second`;
}

// src/ui/operate/mes.ts
async function retryNow() {
  ui.retrying = true;
  try {
    const answer = await postJson("/api/retry", null);
    if (!answer.ok) byId("hint").textContent = "not tried: " + answer.error;
  } catch {
    byId("hint").textContent = "switcher not reachable";
  }
  ui.retrying = false;
}
function alarmLines(state2) {
  const lines = state2.mes.flatMap((me) => {
    const problems = [...me.error ? ["stopped: " + me.error] : [], ...me.warnings ?? []];
    return problems.map((problem) => `${me.name}: ${problem}`);
  });
  if (state2.setupOffAir) lines.unshift("the DeckLink wizard is running (Setup): the DeckLink outputs are off air until it ends");
  const black = state2.mes.find((me) => me.fadeToBlack.on || me.fadeToBlack.level > 0);
  if (black) lines.unshift(`${black.name} is faded to black (FTB)`);
  const beat = state2.beat;
  if (beat?.input && (beat.error || beat.silent)) lines.push(`no sound from “${beat.input}”`);
  return lines;
}
function alarmButtons(state2) {
  const buttons = [];
  const black = state2.mes.findIndex((me) => me.fadeToBlack.on || me.fadeToBlack.level > 0);
  if (black >= 0) buttons.push(html2`<button onclick=${() => send({ me: black, do: "fadeToBlack", on: false })}>fade up</button>`);
  const wrongRate = state2.mes.findIndex((me) => me.displayFit);
  if (wrongRate >= 0) {
    const me = state2.mes[wrongRate];
    const fps = Number(me.frameRate.toFixed(2));
    const hz = Math.round(me.displayFit.hz);
    buttons.push(
      html2`<button title="the output display goes black for a moment" onclick=${() => send({ do: "displayRate", me: wrongRate })}>display → ${fps} Hz</button>`,
      html2`<button title=${'until the switcher ends; for good: "frameRate" in show.json'} onclick=${() => send({ do: "showRate", me: wrongRate })}>show → ${hz} fps</button>`
    );
  }
  const retryIn = state2.mes.filter((me) => me.down?.length).map((me) => me.retryIn === "now" ? 0 : me.retryIn.after);
  if (retryIn.length) {
    const soonest = Math.min(...retryIn);
    buttons.push(
      html2`<span id="retryin">${soonest > 0 ? `trying again in ${soonest} s` : "trying again now…"}</span>`,
      html2`<button title="an ME's DeckLink outputs restart together: black for about a second" disabled=${ui.retrying} onclick=${retryNow}>try now</button>`
    );
  }
  return buttons;
}
function renderAlarm(state2) {
  const lines = alarmLines(state2);
  const panel = byId("flyalarm");
  byId("alarm").hidden = lines.length === 0;
  byId("alarmcount").textContent = lines.length > 1 ? `${lines.length}` : "";
  byId("alarmtext").textContent = lines[0] ?? "";
  if (!lines.length && !panel.hidden) closeFlyout();
  morphChildren(panel, [html2`<div class="what">${lines.map((line) => html2`<div>${line}</div>`)}</div>`, ...alarmButtons(state2)]);
}
byId("alarm").onclick = () => openFlyout(byId("flyalarm"), byId("alarm"));
function onBus(tagClass, tag, bus) {
  return html2`<span class="on"><span class=${"tag " + tagClass}>${tag}</span>${" " + (bus ? nameOf(bus.scene) : "black")}</span>`;
}
function meSummary(me, index, active) {
  const mixing = me.transitionPosition != null;
  const health = me.health;
  const dropped = health?.dropped ?? 0;
  const load2 = health?.headroom != null ? percent(1 - health.headroom) : "–";
  const dsksOnAir = (me.dsks ?? []).map((dsk, n) => dsk.level > 0 ? html2`<span class="tag pgm">DSK ${n + 1}</span>` : null);
  const choose2 = () => {
    send({ do: "activeMe", me: index });
    closeFlyout();
  };
  return html2`<div class=${classes("me", active && "active")}>
    <button class="mename" onclick=${choose2}>
      <span class="name">${me.name}</span>
      ${onBus("pgm", mixing ? `${Math.round(me.transitionPosition * 100)}%` : "PGM", me.program)}
      ${onBus(mixing ? "pgm" : "pvw", "PVW", me.preview)}
      ${dsksOnAir}
      ${me.automix ? html2`<span class="tag runs">AUTOMIX</span>` : null}
      ${me.loading?.length ? html2`<span class="tag loads">loading</span>` : null}
    </button>
    <button class=${classes("hb", health && !health.smooth ? "bad" : dropped ? "had" : null)}
      title="dropped frames in the last minute (red: it stutters now) · load. Tap: the last minute" onclick=${() => byId("more").click()}>
      <b>${dropped} dropped</b>${" · " + load2}
    </button>
  </div>`;
}
byId("mebutton").onclick = () => openFlyout(byId("flyme"), byId("mebutton"));
function renderMes(state2) {
  renderAlarm(state2);
  state2.mes.forEach(recordLoad);
  byId("mebuttonname").textContent = state2.mes[state2.activeMe]?.name ?? "";
  morphChildren(byId("mebar"), state2.mes.map((me, i) => meSummary(me, i, i === state2.activeMe)));
  morphChildren(byId("mes"), state2.mes.map((me, i) => html2`<button class=${i === state2.activeMe ? "on" : null} title=${me.name} onclick=${() => send({ do: "activeMe", me: i })}>${me.name}</button>`));
  if (!byId("flymore").hidden) renderHealth(state2);
}

// src/ui/operate/pages.ts
var REST_MS = 150;
var pages = null;
var placed2 = "";
var scrolled = -Infinity;
var rest;
var touched = false;
var swiped = false;
function activeMe() {
  const state2 = currentState();
  return state2.mes[state2.activeMe];
}
function stride(el) {
  const [first, second] = el.children;
  return Math.max(1, second.offsetLeft - first.offsetLeft);
}
function bankInView(el) {
  const at = Math.floor((el.scrollLeft + el.clientWidth / 2) / stride(el));
  return Math.min(el.children.length - 1, Math.max(0, at));
}
function highlight(bank) {
  document.querySelectorAll("#grid .head .bankb").forEach((button, k) => button.classList.toggle("on", k === bank));
}
function restSoon() {
  clearTimeout(rest);
  rest = setTimeout(settled, REST_MS);
}
function followPages(el) {
  if (el === pages) return;
  pages = el;
  placed2 = "";
  const touch = (ev) => {
    touched = ev.touches.length > 0;
    if (ev.type === "touchmove") swiped = true;
    restSoon();
  };
  for (const type of ["touchstart", "touchmove", "touchend", "touchcancel"]) el.addEventListener(type, touch, { passive: true });
  const wheel = (ev) => {
    if (ev.deltaX === 0 && !ev.shiftKey) return;
    swiped = true;
    restSoon();
  };
  el.addEventListener("wheel", wheel, { passive: true });
  el.addEventListener("scroll", () => {
    scrolled = performance.now();
    if (swiped) highlight(bankInView(el));
    restSoon();
  });
  el.addEventListener("scrollend", () => {
    scrolled = -Infinity;
    settled();
  });
  el.addEventListener("click", (ev) => pressedIn(el, ev.target), { capture: true });
}
function pressedIn(el, target) {
  const page2 = target.closest(".page");
  if (el !== pages || !page2 || !target.closest("button")) return;
  swiped = false;
  const bank = [...el.children].indexOf(page2);
  if (bank !== bankOf(activeMe())) showBank(bank);
}
function settled() {
  clearTimeout(rest);
  if (!pages || touched) return;
  const bySwipe = swiped && pages.clientWidth > 0;
  swiped = false;
  if (bySwipe) {
    const bank = bankInView(pages);
    if (bank !== bankOf(activeMe())) return showBank(bank);
  }
  redraw();
}
function syncPages() {
  if (!pages) return;
  if (pages.clientWidth === 0) {
    placed2 = "";
    return;
  }
  const me = activeMe();
  const shown3 = bankOf(me);
  const place = `${me.name} ${stride(pages)}`;
  if (place !== placed2) {
    placed2 = place;
    swiped = false;
    pages.scrollLeft = shown3 * stride(pages);
  }
  highlight(swiped ? bankInView(pages) : shown3);
  const slides = performance.now() - scrolled < REST_MS;
  if (!touched && !swiped && !slides && bankInView(pages) !== shown3) pages.scrollTo({ left: shown3 * stride(pages), behavior: "smooth" });
}
addEventListener("resize", redraw);

// src/ui/operate/grid.ts
function selectPressed(id) {
  if (selected() !== id) select(id);
}
function buttonTop(scene, row, number) {
  const { frameRateCap: cap, renderScale: scale } = lookOf(scene);
  const shownNumber = number === void 0 ? null : row === "pgm" ? `⌃${number}` : `${number}`;
  return html2`<span class="num">
    ${shownNumber}
    ${scene.note ? html2`<span class="note" title=${scene.note}></span>` : null}
    ${cap ? html2`<span class="capb">${cap.fps}/s${cap.blend ? " ⇢" : ""}</span>` : null}
    ${scale ? html2`<span class="capb">${scale.div === 2 ? "½" : "¼"}</span>` : null}
  </span>`;
}
function dskNow(dsk) {
  const state2 = currentState();
  return state2.mes[state2.activeMe]?.dsks[dsk];
}
function armDsk(dsk, scene) {
  const now = dskNow(dsk);
  return onDsk(dsk, { do: "arm", scene, armed: !(now?.tie && now.source === scene) });
}
function dskHalves(scene, row) {
  const dsk = dskIndex(row);
  const arm = (ev) => {
    ev.stopPropagation();
    send(armDsk(dsk, scene.id));
    selectPressed(scene.id);
  };
  const go = (ev) => {
    ev.stopPropagation();
    send(onDsk(dsk, { do: "auto", onAir: !dskNow(dsk)?.onAir }));
    selectPressed(scene.id);
  };
  return html2`<div class="halves"><span class="arm" onclick=${arm}></span><span class="go" onclick=${go}></span></div>`;
}
function sceneButton(scene, row, number) {
  const thumb = scene.thumbnail && row === "pvw";
  const press = () => {
    if (isDskRow(row)) send(armDsk(dskIndex(row), scene.id));
    else send(onActiveMe(row === "pgm" ? { do: "program", scene: scene.id } : { do: "cue", scene: scene.id }));
    selectPressed(scene.id);
  };
  return html2`<button class=${classes("src", isDskRow(row) ? "key" : row, thumb && "thumb")} style=${thumb ? `background-image: url("${scene.thumbnail}");` : null}
      title=${nameOf(scene.id)} data-id=${scene.id} data-row=${row} onclick=${press}>
    ${buttonTop(scene, row, number)}
    ${row !== "pgm" ? html2`<span class="label">${nameOf(scene.id)}</span>` : null}
    ${isDskRow(row) ? dskHalves(scene, row) : null}
  </button>`;
}
function bankButtons(me, banks, cols) {
  return Array.from({ length: cols }, (_, k) => {
    if (k >= BANKS) return html2`<div></div>`;
    const name = bankName(me, k, banks[k]);
    return html2`<button class=${classes("bankb", !name && "none")} title=${name} onclick=${() => showBank(k)}>
      ${k + 1}${name ? html2`<small>${name}</small>` : null}
    </button>`;
  });
}
function selButtons(bank) {
  const scenes2 = currentState().scenes;
  return bank.map((i) => {
    if (i === null) return html2`<div></div>`;
    const id = scenes2[i].id;
    return html2`<button class="selb" title=${nameOf(id)} data-sel=${id} onclick=${() => select(selected() === id ? null : id)}>
      SEL<span class="ms"></span>
      <div class="cost"><span></span></div>
    </button>`;
  });
}
function sceneOrder(me) {
  return orderOf(me, banksOf(me)[bankOf(me)]);
}
function orderOf(me, bank) {
  const scenes2 = currentState().scenes;
  return bank.filter((i) => i !== null && visible(arrangement(), me, "pvw", scenes2[i]));
}
function bankCells(me, bank) {
  const shown3 = arrangement();
  const scenes2 = currentState().scenes;
  const rows = rowsOf(me);
  const order = orderOf(me, bank);
  const cells = selButtons(bank);
  for (const row of rows) {
    if (row === "pgm" && rows[0] !== "pgm") for (let k = 0; k < bank.length; k++) cells.push(html2`<div class="rowgap"></div>`);
    for (const i of bank) {
      if (i === null || !visible(shown3, me, row, scenes2[i])) {
        cells.push(html2`<div class="cell"><div class="empty"></div></div>`);
        continue;
      }
      const n = order.indexOf(i) + 1;
      const numbered = !isDskRow(row) && n > 0 && n <= 9;
      cells.push(html2`<div class="cell">${sceneButton(scenes2[i], row, numbered ? n : void 0)}</div>`);
    }
  }
  return cells;
}
function buildGrid(me) {
  const rows = rowsOf(me);
  const banks = banksOf(me);
  const cols = columnsOf(me);
  byId("strip").style.setProperty("--cols", String(cols));
  const tracks = ["42px"];
  const labels = [html2`<div class="rl">BANK</div>`, html2`<div class="rule"></div>`, html2`<div class="rl sel">SEL</div>`];
  for (const row of rows) {
    if (row === "pgm" && rows[0] !== "pgm") {
      labels.push(html2`<div class="rowgap"></div>`);
      tracks.push("4px");
    }
    labels.push(html2`<div class="rl">${rowLabel(row)}</div>`);
    tracks.push(isDskRow(row) ? "calc(48px * var(--rows, 1))" : "calc(76px * var(--rows, 1))");
  }
  const columnsStyle = { gridTemplateColumns: `repeat(${cols}, minmax(0, 1fr))`, minWidth: `${cols * 78 - 6}px` };
  const head2 = html2`<div class="grid head" style=${columnsStyle}>${bankButtons(me, banks, cols)}<div class="rule all"></div></div>`;
  const pages2 = html2`<div class="pages">${banks.map(
    (bank) => html2`<div class="grid page" style=${{ ...columnsStyle, gridTemplateRows: tracks.join(" ") }}>${bankCells(me, bank)}</div>`
  )}</div>`;
  byId("labels").style.gridTemplateRows = ["34px", "5px", ...tracks].join(" ");
  morphChildren(byId("labels"), labels);
  morphChildren(byId("grid"), html2`<div class="gridwrap">${head2}${pages2}</div>`);
  followPages(byId("grid").querySelector(".pages"));
}
function dskTally(button, me, row, id) {
  const dsk = me.dsks[dskIndex(row)];
  const current = dsk?.source === id && (dsk.tie || dsk.onAir || dsk.level > 0);
  const onAir2 = current && dsk.level > 0;
  button.classList.toggle("on", current);
  button.classList.toggle("air", onAir2);
  button.classList.toggle("armed", current && dsk.tie);
  const halves = button.querySelector(".halves");
  if (!halves || !current) return;
  const [secondary, primary] = halves.children;
  secondary.textContent = dsk.tie ? "✕ disarm" : "off with take";
  primary.textContent = onAir2 ? "OFF" : "TO PGM";
  secondary.dataset.short = dsk.tie ? "✕" : "take";
  primary.dataset.short = onAir2 ? "OFF" : "PGM";
}
function tally(state2, me) {
  const mixing = me.transitionPosition != null;
  const sceneOf = new Map(state2.scenes.map((scene) => [scene.id, scene]));
  const periodMs = me.timing?.periodMs ?? 1e3 / 50;
  for (const button of byId("grid").querySelectorAll(".selb")) {
    const id = button.dataset.sel;
    showCost(button, sceneOf.get(id), periodMs, lookById(id).frameRateCap);
  }
  for (const button of byId("grid").querySelectorAll(".src")) {
    const row = button.dataset.row;
    const id = button.dataset.id;
    if (row === "pgm") button.classList.toggle("on", id === me.program?.scene);
    else if (row === "pvw") {
      button.classList.toggle("on", id === me.preview?.scene);
      button.classList.toggle("mixing", mixing);
    } else dskTally(button, me, row, id);
  }
}

// src/ui/operate/slots.ts
var COLUMN_COUNTS = [8, 10, 12, 16];
function saveSlots(me, slots, cols = columnsOf(me)) {
  const now = arrangement();
  const own = now.banks[me.name];
  const all = slots.map((bank, k) => [...bank, ...(own?.slots?.[k] ?? []).slice(bank.length)]);
  saveArrangement({ ...now, banks: { ...now.banks, [me.name]: { cols, slots: all, ...own?.names && { names: own.names } } } });
}
function setColumns(me, cols) {
  saveSlots(me, slotIds(me), cols);
}
function scenesBeyond(me) {
  const scenes2 = currentState().scenes;
  const own = arrangement().banks[me.name]?.slots ?? [];
  return own.flatMap((bank) => bank.slice(columnsOf(me))).filter((id) => id !== null && scenes2.some((scene) => scene.id === id)).length;
}
function nameBank(me, n, name) {
  const now = arrangement();
  const own = now.banks[me.name] ?? { cols: 8 };
  const names = Array.from({ length: BANKS }, (_, k) => k === n ? name : own.names?.[k] ?? "");
  saveArrangement({ ...now, banks: { ...now.banks, [me.name]: { ...own, names } } });
}
function placed3(old, id, from2, to) {
  const slots = old.map((bank2) => [...bank2]);
  if (from2) slots[from2.bank][from2.column] = null;
  if (!to) return slots;
  const bank = slots[to.bank];
  if (bank[to.column] !== null) {
    let gap = from2?.bank === to.bank ? from2.column : bank.indexOf(null, to.column);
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
function putScene(me, id, from2, to) {
  const slots = placed3(slotIds(me), id, from2, to);
  if (slots) saveSlots(me, slots);
  else redraw();
}
function resetBanks(me) {
  const now = arrangement();
  const scenes2 = currentState().scenes;
  const own = {};
  for (const [row, ids] of Object.entries(now.buttons[me.name] ?? {})) own[row] = Object.fromEntries(Object.entries(ids).filter(([, on]) => on));
  const buttons = { ...now.buttons, [me.name]: own };
  for (const scene of scenes2) {
    if (rowsOf(me).some((row) => visible({ ...now, buttons }, me, row, scene))) continue;
    for (const row of ["pvw", "pgm"]) (own[row] ??= {})[scene.id] = true;
  }
  const { slots: _dropped, ...rest2 } = now.banks[me.name] ?? {};
  rest2.cols = COLUMN_COUNTS.find((n) => n >= columnsOf(me) && n * BANKS >= scenes2.length) ?? 16;
  saveArrangement({ ...now, buttons, banks: { ...now.banks, [me.name]: rest2 } });
}
var resetForgotten;
function pressReset(me) {
  clearTimeout(resetForgotten);
  ui.resetAsked = !ui.resetAsked;
  if (!ui.resetAsked) resetBanks(me);
  else {
    resetForgotten = setTimeout(() => {
      ui.resetAsked = false;
      redraw();
    }, 4e3);
  }
  redraw();
}

// src/ui/operate/arrange-drag.ts
var drag = null;
function dragTile(ev, me, scene, from2) {
  ev.preventDefault();
  const dragged = ev.currentTarget;
  const start2 = { x: ev.clientX, y: ev.clientY };
  const startRect = dragged.getBoundingClientRect();
  const box = byId("arrange");
  const stock = box.querySelector(".stock");
  const old = slotIds(me);
  const places = [...box.querySelectorAll(".lrow .tile")].map((placeTile) => ({
    tile: placeTile,
    bank: Number(placeTile.dataset.l),
    column: Number(placeTile.dataset.k),
    rect: placeTile.getBoundingClientRect()
  }));
  const placeAt = (p) => places.find((place) => place.bank === p.bank && place.column === p.column);
  const scrollTop = box.scrollTop;
  const scrolled2 = () => box.scrollTop - scrollTop;
  let ghost = null;
  let hole = null;
  let to;
  drag = { id: scene.id };
  const target = (pointer) => {
    const y = pointer.clientY + scrolled2();
    const first = places[0].rect;
    const last = places.at(-1).rect;
    if (y >= first.top - 8 && y <= last.bottom + 4 && pointer.clientX >= first.left - 8 && pointer.clientX <= last.right + 8) {
      const distance = (place) => Math.hypot(pointer.clientX - (place.rect.left + place.rect.right) / 2, 3 * (y - (place.rect.top + place.rect.bottom) / 2));
      const nearest = places.reduce((best, place) => distance(place) < distance(best) ? place : best);
      return { bank: nearest.bank, column: nearest.column };
    }
    const below = stock.getBoundingClientRect();
    const overStock = pointer.clientX >= below.left && pointer.clientX <= below.right && pointer.clientY >= below.top && pointer.clientY <= below.bottom;
    return from2 && overStock ? null : void 0;
  };
  const preview = () => {
    const now = to === void 0 ? old : placed3(old, scene.id, from2, to);
    stock.classList.toggle("over", to === null);
    hole.hidden = !to || !now;
    if (to) {
      const r = placeAt(to).rect;
      Object.assign(hole.style, { left: r.left + "px", top: r.top - scrolled2() + "px", width: r.width + "px", height: r.height + "px" });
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
      if (from2 && p.bank === from2.bank && p.column === from2.column) {
        p.tile.style.opacity = to === void 0 ? "" : "0";
        continue;
      }
      const goesTo = takeNearest(id, p);
      const r = goesTo && placeAt(goesTo).rect;
      p.tile.style.transform = r ? `translate(${r.left - p.rect.left}px, ${r.top - p.rect.top}px)` : "";
    }
  };
  const move = (pointer) => {
    if (!ghost) {
      if (Math.hypot(pointer.clientX - start2.x, pointer.clientY - start2.y) < 8) return;
      ghost = dragged.cloneNode(true);
      ghost.classList.add("ghost");
      ghost.style.width = startRect.width + "px";
      hole = html2`<div class="hole" hidden></div>`;
      document.body.append(hole, ghost);
      document.body.classList.add("dragging");
    }
    ghost.style.left = pointer.clientX - (start2.x - startRect.left) + "px";
    ghost.style.top = pointer.clientY - (start2.y - startRect.top) + "px";
    const now = target(pointer);
    if (JSON.stringify(now) === JSON.stringify(to)) return;
    to = now;
    preview();
  };
  const end3 = (pointer) => {
    document.removeEventListener("pointermove", move);
    document.removeEventListener("pointerup", end3);
    document.removeEventListener("pointercancel", end3);
    document.body.classList.remove("dragging");
    stock.classList.remove("over");
    drag = null;
    ui.viewFrom = "";
    if (!ghost) {
      if (pointer.type === "pointerup") select(scene.id);
      else redraw();
      return;
    }
    ghost.remove();
    hole.remove();
    if (pointer.type === "pointerup" && to !== void 0) putScene(me, scene.id, from2, to);
    else redraw();
  };
  document.addEventListener("pointermove", move);
  document.addEventListener("pointerup", end3);
  document.addEventListener("pointercancel", end3);
}

// src/ui/operate/arrange.ts
function tools(me) {
  const cols = columnsOf(me);
  const beyond = scenesBeyond(me);
  let note = "";
  if (beyond) note = `${beyond} ${beyond === 1 ? "patch" : "patches"} further right not shown: more columns bring them back`;
  else if (cols > 8) note = "the APC has the first 8 (up to the light line)";
  const picked = currentState().scenes.find((scene) => scene.id === selected());
  return html2`<div class="tools">
    <span>banks of <b>${me.name}</b></span>
    <span>columns</span>
    <div class="mseg">${COLUMN_COUNTS.map((n) => html2`<button class=${n === cols ? "on" : null} onclick=${() => setColumns(me, n)}>${n}</button>`)}</div>
    <span>${note}</span>
    ${picked ? html2`<div class="rowsof"><b>${nameOf(picked.id)}</b>${rowButtons(me, picked)}</div>` : null}
  </div>`;
}
function rowsBadge(me, scene) {
  const shown3 = arrangement();
  const on = ["pvw", ...rowsOf(me).filter(isDskRow)].filter((row) => visible(shown3, me, row, scene));
  if (on.length === 1 && on[0] === "pvw") return "";
  if (!on.length) return "off";
  return on.map((row) => row === "pvw" ? "PGM" : "K" + row.slice(3)).join(" ");
}
function tile2(me, scene, at, extra = false) {
  const badge = rowsBadge(me, scene);
  const picture = scene.thumbnail ? `background-image: url("${scene.thumbnail}");` : null;
  return html2`<div class=${classes("tile", scene.id === selected() && "sel", extra)} style=${picture} data-id=${scene.id} title=${nameOf(scene.id)}
      data-l=${at?.bank ?? null} data-k=${at?.column ?? null} onpointerdown=${(ev) => dragTile(ev, me, scene, at)}>
    <span>${nameOf(scene.id)}</span>
    ${badge ? html2`<i class=${badge === "off" ? "off" : null}>${badge}</i>` : null}
  </div>`;
}
function freePlace(me, at, extra) {
  const put2 = () => {
    const id = selected();
    if (id) putScene(me, id, null, at);
  };
  return html2`<div class=${classes("tile free", extra)} data-l=${at.bank} data-k=${at.column} onclick=${put2}></div>`;
}
function bankRow(me, bank, n) {
  const scenes2 = currentState().scenes;
  const cols = columnsOf(me);
  const name = nameField("bname", arrangement().banks[me.name]?.names?.[n] ?? "", groupsOf(bank) || "name", (v) => nameBank(me, n, v));
  const places = bank.map((i, column) => {
    const at = { bank: n, column };
    const apcEnd = column === 7 && cols > 8 && "apcend";
    return i !== null ? tile2(me, scenes2[i], at, apcEnd) : freePlace(me, at, apcEnd);
  });
  return html2`<div class="lrow" style=${{ gridTemplateColumns: `34px minmax(90px, 1.4fr) repeat(${cols}, minmax(0, 1fr))` }}>
    <button class=${n === bankOf(me) ? "on" : null} title="show this bank" onclick=${() => showBank(n)}>${n + 1}</button>
    ${name}
    ${places}
  </div>`;
}
function gallery(me, inBanks) {
  const { scenes: scenes2, groups } = currentState();
  const stock = (groups ?? []).flatMap((group, g) => {
    const inGroup = columns(g);
    if (!inGroup.length) return [];
    return [html2`<h5>${group.name}</h5>`, ...inGroup.map((i) => tile2(me, scenes2[i], null, inBanks.has(i) && "placed"))];
  });
  const reset = ui.resetAsked ? html2`<button class="resetall sure" onclick=${() => pressReset(me)}>REALLY RESET?<small>the banks of ${me.name} are arranged anew, group by group</small></button>` : html2`<button class="resetall" onclick=${() => pressReset(me)}>RESET<small>put ALL patches into the banks</small></button>`;
  return html2`<div class="gallery"><div class="stock">${stock}</div>${reset}</div>`;
}
function buildArrange(me) {
  const banks = banksOf(me);
  const rows = banks.map((bank, n) => bankRow(me, bank, n));
  morphChildren(byId("arrange"), [tools(me), ...rows, gallery(me, new Set(banks.flat()))]);
}

// src/ui/operate/settings.ts
var CAPS = [0, 30, 15, 10, 5, 2, 1];
function setField(scene, field, value) {
  const look = { ...lookOf(scene) };
  if (value === void 0) delete look[field];
  else look[field] = value;
  saveLook(scene, look);
}
function rename(scene, name) {
  setField(scene, "name", name && name !== scene.name ? name : void 0);
}
function choice(edit, title, options, current, pick, hint) {
  if (!edit) {
    const label = options.find(([v]) => v === current)?.[1] ?? `${current}`;
    return html2`<span title=${hint ?? null}>${title}<b>${label}</b></span>`;
  }
  const chosen = options.findIndex(([v]) => v === current);
  const changed = (ev) => pick(options[ev.target.selectedIndex][0]);
  return html2`<label title=${hint ?? null}>${title}<select onchange=${changed}>${options.map(([, label], k) => html2`<option selected=${k === chosen}>${label}</option>`)}</select></label>`;
}
function settings(scene, edit) {
  const look = lookOf(scene);
  const restarts = restartOf(scene);
  const cap = look.frameRateCap;
  const scale = look.renderScale;
  const toggle = () => {
    ui.settingsOpen = !ui.settingsOpen;
    redraw();
  };
  const me = currentState().mes[currentState().activeMe];
  const restartHint = restarts ? "runs on preview; at the take a fresh copy starts from its first frame" : "goes on air as it runs on preview";
  const rates = CAPS.includes(cap?.fps ?? 0) ? CAPS : [...CAPS, cap.fps];
  const rateOptions = rates.map((fps) => [fps, fps ? `${fps}/s` : "every frame"]);
  const resolutions = [[1, "full"], [2, "half"], [4, "quarter"]];
  const setRestart = (restart) => setField(scene, "autoRestart", restart);
  const setAutomix2 = (picks) => setField(scene, "automix", picks ? void 0 : false);
  const setRate = (fps) => setField(scene, "frameRateCap", fps ? { fps, blend: cap?.blend ?? true } : void 0);
  const setResolution = (div) => setField(scene, "renderScale", div > 1 ? { div, dither: scale?.dither ?? false } : void 0);
  const ditherHint = "a fine noise, so soft gradients show no steps";
  return html2`<div class=${edit ? "sets panel" : "sets"}>
    ${edit ? null : html2`<button class=${classes("gearb", ui.settingsOpen && "on")} title="change its name, the rows it is on, restart on take, automix, frame rate, resolution" onclick=${toggle}>⚙</button>`}
    ${edit ? html2`<label>name${nameField("pname", look.name ?? "", scene.name, (name) => rename(scene, name))}</label>` : null}
    ${edit ? html2`<span>on ${me.name} as${rowButtons(me, scene)}</span>` : null}
    ${choice(edit, "on take", [[true, "restart"], [false, "keep running"]], restarts, setRestart, restartHint)}
    ${look.role === "key" ? null : choice(edit, "automix", [[true, "may pick it"], [false, "leaves it out"]], look.automix ?? true, setAutomix2, "whether automix may put it on air by itself")}
    ${choice(edit, "frame rate", rateOptions, cap?.fps ?? 0, setRate)}
    ${cap ? choice(edit, "between renders", [[true, "crossfade"], [false, "hold"]], cap.blend, (blend) => setField(scene, "frameRateCap", { ...cap, blend })) : null}
    ${choice(edit, "resolution", resolutions, scale?.div ?? 1, setResolution, "a change reloads the patch")}
    ${scale ? choice(edit, "dither", [[false, "off"], [true, "noise"]], scale.dither, (dither) => setField(scene, "renderScale", { ...scale, dither }), ditherHint) : null}
  </div>`;
}

// src/ui/operate/divider.ts
var LOWEST = 0.45;
var HIGHEST = 2.5;
var shown2 = 0;
function clamp(scale) {
  return Math.min(HIGHEST, Math.max(LOWEST, scale));
}
function show3(rows) {
  if (Math.abs(rows - shown2) < 2e-3) return;
  shown2 = rows;
  document.documentElement.style.setProperty("--rows", shown2.toFixed(3));
}
function setRows(scale) {
  ui.rows = Math.min(clamp(scale), highest());
  show3(ui.rows);
  keep("cn-rows", ui.rows.toFixed(3));
}
function stretchable() {
  const heights = getComputedStyle(byId("labels")).gridTemplateRows.split(" ").map((h) => parseFloat(h) || 0);
  const fixed = 34 + 5 + 42 + heights.filter((h) => h === 4).length * 4;
  return Math.max(1, (heights.reduce((a, b) => a + b, 0) - fixed) / shown2);
}
var LOWEST_FADER = 64;
function deskNeeds() {
  const strip = byId("strip");
  const box = strip.hidden ? byId("brightness") : strip.querySelector(".vert");
  const fader2 = box?.querySelector(".vf");
  if (!box || !fader2) return 0;
  const head2 = strip.hidden ? 0 : strip.querySelector(".shead").offsetHeight;
  return head2 + box.offsetHeight - fader2.offsetHeight + LOWEST_FADER + 24;
}
function highest() {
  const desk = byId("desk");
  if (desk.hidden || matchMedia("(max-height: 560px)").matches) return HIGHEST;
  return clamp(shown2 + (desk.clientHeight - deskNeeds()) / stretchable());
}
function fitRows() {
  if (!byId("desk").hidden) show3(Math.min(ui.rows, highest()));
}
show3(clamp(ui.rows));
new ResizeObserver(fitRows).observe(byId("desk"));
var bar = byId("divider");
var from = null;
bar.addEventListener("pointerdown", (ev) => {
  bar.setPointerCapture(ev.pointerId);
  from = { y: ev.clientY, rows: shown2, per: stretchable() };
  bar.classList.add("on");
});
bar.addEventListener("pointermove", (ev) => {
  if (from) setRows(from.rows + (ev.clientY - from.y) / from.per);
});
var end2 = () => {
  from = null;
  bar.classList.remove("on");
};
bar.addEventListener("pointerup", end2);
bar.addEventListener("pointercancel", end2);
bar.addEventListener("dblclick", () => setRows(1));

// src/ui/operate/strip.ts
var PRESET_SLOTS2 = 14;
var HOLD_MS3 = 600;
function presetSlot(scene, slot2) {
  let holdTimer = null;
  let stored2 = false;
  const stopHolding = () => {
    if (holdTimer !== null) clearTimeout(holdTimer);
    holdTimer = null;
    button.classList.remove("holding");
  };
  const store = () => {
    stopHolding();
    stored2 = true;
    send(onScene(scene.id, { do: "storePreset", slot: slot2 }));
    button.classList.add("flash");
    setTimeout(() => button.classList.remove("flash"), 300);
  };
  const press = (ev) => {
    ev.preventDefault();
    stored2 = false;
    button.classList.add("holding");
    holdTimer = setTimeout(store, HOLD_MS3);
  };
  const release = () => {
    const wasHeld = holdTimer !== null;
    stopHolding();
    if (wasHeld && !stored2) send(onScene(scene.id, { do: "recallPreset", slot: slot2 }));
  };
  const noMenu = (ev) => ev.preventDefault();
  const button = html2`<button class="slot" title="tap: recall · hold: store" onpointerdown=${press} onpointerup=${release} onpointerleave=${stopHolding} onpointercancel=${stopHolding} oncontextmenu=${noMenu}>${slot2}</button>`;
  return button;
}
function stripHead(scene) {
  const randomize = () => send(onScene(scene.id, { do: "randomize" }));
  const reset = () => send(onScene(scene.id, { do: "reset" }));
  const slots = [];
  for (let k = 1; k <= PRESET_SLOTS2; k++) {
    slots.push(presetSlot(scene, k));
    if (k === 7) slots.push(html2`<button class="rnd" title="new floats, colours and points within their ranges" onclick=${randomize}>🎲</button>`);
  }
  return html2`<div class="shead">
    <div class="sname">
      <div class="sline"><b>${nameOf(scene.id)}</b><span class="skind">${scene.kind}</span>${settings(scene, false)}</div>
      <div class="scost"></div>
    </div>
    <div class="slots">${slots}<button class="reset" title="the patch's own values, nothing follows the beat" onclick=${reset}>reset</button></div>
    ${scene.edit ? html2`<a class="sbtn" href=${scene.edit} target="_blank">edit ↗</a>` : null}
    ${ui.settingsOpen ? settings(scene, true) : null}
  </div>`;
}
var driven2 = null;
function noControls(scene) {
  if (scene.kind !== "cables") return "No controls.";
  if (!scene.paramsKnown) return "Its variables show here once it has loaded (cue it).";
  return "No controls: this patch has no variables. Add them in the editor (Ops.Vars.VarSetNumber / Bool / String) and read them where needed.";
}
function buildStrip(box, scene) {
  stopEditing();
  const params = scene.params ?? [];
  const faders = params.filter(hasFader).map((param) => control(scene, param));
  const others = params.filter((param) => !hasFader(param)).map((param) => control(scene, param));
  const empty = !params.some((param) => param.name !== AUDIO);
  box.replaceChildren(stripHead(scene), html2`<div class="faders">${faders}${others}</div>`);
  driven2 = scene.kind === "timeline" ? transport(scene.id) : null;
  if (driven2) box.append(driven2);
  else if (empty) box.append(html2`<p class="dim">${noControls(scene)}</p>`);
}
function builtFromOf(s, scene) {
  const animations = (scene.params ?? []).map((param) => animationText(scene.controls.animations?.[param.name]));
  const own = [scene.id, lookOf(scene), ui.settingsOpen, restartOf(scene), arrangement().buttons, s.activeMe];
  const controls = [scene.params, scene.paramsKnown, scene.images ?? null, s.mes[s.activeMe]?.size ?? ""];
  return JSON.stringify([animations, own, controls]);
}
function renderStrip(s) {
  const box = byId("strip");
  const scene = s.scenes.find((x) => x.id === selected());
  renderPicker(scene, s);
  for (const b of byId("grid").querySelectorAll(".selb")) b.classList.toggle("on", b.dataset.sel === scene?.id);
  if (!scene) {
    box.hidden = true;
    ui.stripFrom = "";
    if (!byId("flyanimation").hidden) closeFlyout();
    return;
  }
  box.hidden = false;
  const from2 = builtFromOf(s, scene);
  if (from2 !== ui.stripFrom) {
    ui.stripFrom = from2;
    buildStrip(box, scene);
    fitRows();
  }
  driven2?.sync();
  const cost = box.querySelector(".scost");
  cost.textContent = cost.title = costText(scene);
  const valueOf2 = (param) => scene.animationValues?.[param.name] ?? scene.controls.values?.[param.name] ?? param.default;
  for (const c of box.querySelectorAll(".ctrl")) {
    const param = (scene.params ?? []).find((q) => q.name === c.dataset.name);
    if (!param || c.dataset.name === editing) continue;
    c.sync(valueOf2(param), scene.hues?.[param.name]);
  }
  box.querySelectorAll(".slots .slot").forEach((b, k) => b.classList.toggle("full", !!scene.controls.presets?.[k + 1]));
}

// src/ui/operate/beat.ts
var BANDS2 = ["bass", "mid", "high", "all"];
var beatAt = null;
var updateBeat = null;
function setOptions(menu, options, value) {
  menu.replaceChildren(...options.map(([v, label]) => html2`<option value=${v}>${label}</option>`));
  menu.value = value;
}
function beatDots() {
  const dots = html2`<span class="dots"><i></i><i></i><i></i><i></i></span>`;
  const tick2 = () => {
    const now = beatAt && beatAt.beat != null && beatAt.bpm != null ? beatAt.beat + (performance.now() - beatAt.t) / 6e4 * beatAt.bpm : null;
    [...dots.children].forEach((dot, k) => {
      const lit = now != null && Math.floor((now % 4 + 4) % 4) === k && now - Math.floor(now) < 0.6;
      dot.classList.toggle("lit", lit);
    });
    requestAnimationFrame(tick2);
  };
  tick2();
  return dots;
}
function sayButton(text, title, beat) {
  return html2`<button title=${title} onclick=${() => send(beat())}>${text}</button>`;
}
function timeSlider(name, title, max) {
  const seconds = () => Math.max(1e-3, max * Number(range.value) ** 3);
  const milliseconds = (s) => `${Math.round(s * 1e3)} ms`;
  const slide = () => {
    value.textContent = milliseconds(seconds());
    send(name === "attack" ? { do: "sound", attack: seconds() } : { do: "sound", release: seconds() });
  };
  const range = html2`<input type="range" min="0" max="1" step="0.005" title=${title} oninput=${slide}>`;
  const value = html2`<b></b>`;
  const show4 = (s) => {
    if (document.activeElement !== range) {
      range.value = String(Math.cbrt(s / max));
      fillTrack(range);
    }
    value.textContent = milliseconds(s);
  };
  return { parts: fragment`${name}${range}${value}`, show: show4 };
}
function levelSlider() {
  const decibels = (level) => `${level > 0 ? "+" : ""}${Math.round(level)} dB`;
  const slide = () => {
    value.textContent = decibels(Number(range.value));
    send({ do: "sound", level: Number(range.value) });
  };
  const hint = "how loud every scene hears the input: set it once at the sound check (a scene's own “audio” is how strongly that scene reacts)";
  const range = html2`<input type="range" min="-20" max="40" step="1" title=${hint} oninput=${slide}>`;
  const value = html2`<b></b>`;
  const auto = html2`<button title="evens out the loudness of the input: a quiet microphone and a loud desk look alike; the slider then corrects it">auto</button>`;
  auto.onclick = () => {
    range.blur();
    send({ do: "sound", autoLevel: !auto.classList.contains("on") });
  };
  const bar2 = html2`<i></i>`;
  const heard = html2`<b></b>`;
  const show4 = (b) => {
    auto.classList.toggle("on", b.autoLevel);
    if (document.activeElement !== range) {
      [range.min, range.max] = b.autoLevel ? ["-12", "12"] : ["-20", "40"];
      range.value = String(b.level);
      fillTrack(range);
    }
    value.textContent = decibels(b.level);
    const loud = b.loudness;
    bar2.style.width = `${loud ? 100 * (loud.peak + 60) / 60 : 0}%`;
    bar2.className = loud?.clipping ? "clip" : loud && loud.peak > -3 ? "hot" : "";
    heard.textContent = !loud ? "–" : loud.clipping ? "too loud" : `${Math.round(loud.peak)} dB`;
    meter.title = "how loud the scenes hear the input" + (b.autoLevel && loud ? ` (evened out: ${decibels(loud.gain)})` : "");
  };
  const meter = html2`<span class="meter">${bar2}</span>`;
  return { parts: fragment`level<span class="levelrow">${range}${auto}</span>${value}<span>heard</span>${meter}${heard}`, show: show4 };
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
  const openPanel = () => {
    if (openFlyout(panel, opener)) send({ do: "findInputs" });
  };
  const tapAlong = (ev) => {
    ev.preventDefault();
    send({ do: "tap" });
  };
  const tempo = html2`<span class="bpm">–</span>`;
  const comesIn = html2`<span class="in"><i></i><i></i><i></i></span>`;
  const opener = html2`<button class="opens" title="tempo, sound input, level, attack and release" onclick=${openPanel}>${comesIn}${beatDots()}${tempo}<small>BPM</small></button>`;
  byId("beat").replaceChildren(opener);
  byId("tap").onpointerdown = tapAlong;
  const typeTempo = () => {
    if (Number(bpm.value) >= 20) send({ do: "bpm", bpm: Number(bpm.value) });
    bpm.blur();
  };
  const chooseInput = () => send({ do: "sound", input: input2.value, channels: "" });
  const chooseChannels = () => send({ do: "sound", channels: channels.value });
  const bpm = html2`<input type="number" min="20" max="400" step="any" inputmode="decimal"
    title="the tempo, beats a minute (a typed one turns auto off)" onchange=${typeTempo}>`;
  const auto = sayButton("auto", "the tempo follows the sound", () => ({ do: "autoTempo", on: !auto.classList.contains("on") }));
  const levels = html2`<div class="levels">${BANDS2.map((band) => html2`<span><i></i><b>${band}</b></span>`)}</div>`;
  const input2 = html2`<select onchange=${chooseInput}></select>`;
  const channels = html2`<select onchange=${chooseChannels}></select>`;
  const level = levelSlider();
  const attack = timeSlider("attack", "how fast animated values go up", 1);
  const release = timeSlider("release", "how fast they go down again", 3);
  const error = html2`<div class="err"></div>`;
  const says = html2`<div class="says"></div>`;
  panel.replaceChildren(fragment`
    <h4>Tempo</h4>
    <div class="tempo">
      ${bpm}
      ${sayButton("÷2", "half the tempo", () => ({ do: "scale", scale: "half" }))}
      ${sayButton("×2", "twice the tempo", () => ({ do: "scale", scale: "double" }))}
      ${sayButton("1 = now", "now is the one (beat 1)", () => ({ do: "resync" }))}
      ${auto}
    </div>
    ${says}
    <h4>Sound</h4>
    ${levels}
    <div class="listen">input${input2}channels${channels}${level.parts}${attack.parts}${release.parts}</div>
    ${error}
  `);
  let offered = "";
  return (b) => {
    tempo.textContent = b.bpm == null ? "–" : b.bpm.toFixed(1);
    [...comesIn.children].forEach((bar2, k) => bar2.style.height = `${Math.round(b.levels[k] * 100)}%`);
    const deaf = b.auto && b.input && (b.error || b.silent);
    tempo.className = classes("bpm", !!deaf && "deaf");
    if (panel.hidden) return;
    if (document.activeElement !== bpm) bpm.value = b.bpm == null ? "" : b.bpm.toFixed(1);
    auto.classList.toggle("on", b.auto);
    [...levels.children].forEach((level2, k) => {
      level2.children[0].style.height = `${Math.round(b.levels[k] * 100)}%`;
    });
    level.show(b);
    attack.show(b.attack);
    release.show(b.release);
    const silentText = `“${b.input}” is silent: is something playing into it? macOS must also allow the terminal the microphone (System Settings › Privacy & Security › Microphone).`;
    error.textContent = b.error ?? (b.silent ? silentText : "");
    says.textContent = tempoSays(b);
    const devicesNow = JSON.stringify([b.devices, b.input, b.channels]);
    if (devicesNow === offered) return;
    offered = devicesNow;
    const known = b.devices.some((d) => d.name === b.input);
    const inputs = [["", "none"], ...b.devices.map((d) => [d.name, d.name])];
    if (b.input && !known) inputs.push([b.input, b.input + " (not there)"]);
    setOptions(input2, inputs, b.input);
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

// src/ui/operate/brightness.ts
var SEND_EVERY_MS = 50;
var dragging2 = false;
var draggedTo = 1;
var sentAt = 0;
var sendTimer;
function sendBrightness() {
  sentAt = Date.now();
  send(onActiveMe({ do: "brightness", brightness: draggedTo }));
}
function dragBrightness(value) {
  draggedTo = value;
  renderBrightness(value);
  clearTimeout(sendTimer);
  const wait = SEND_EVERY_MS - (Date.now() - sentAt);
  if (wait <= 0) sendBrightness();
  else sendTimer = setTimeout(sendBrightness, wait);
}
var brightness = fader(0, 1, 1, dragBrightness, (held3) => dragging2 = held3);
byId("brightness").append(brightness, html2`<span class="fn"></span>`);
function renderBrightness(value) {
  const shown3 = dragging2 ? draggedTo : value;
  if (!dragging2) brightness.show(value);
  byId("brightval").textContent = `${Math.round(shown3 * 100)}%`;
  byId("brightness").classList.toggle("low", shown3 < 0.995);
}
function renderSurface(surface) {
  byId("apc").hidden = !surface?.device;
  if (surface?.device) byId("apcinfo").textContent = `· ${surface.me} · bank ${surface.bank + 1}`;
}
function markFader(box, apcFader, n) {
  const hardware = box.querySelector(".hw");
  const number = box.querySelector(".fn");
  hardware.hidden = apcFader?.hardware == null || apcFader.pickedUp;
  hardware.style.setProperty("--hw", String(apcFader?.hardware ?? 0));
  number.textContent = apcFader ? `fader ${n}` : "";
  number.classList.toggle("picked-up", !!apcFader?.pickedUp);
}
function renderFaders(surface) {
  const playsThisScene = surface?.device && surface.selected === selected();
  byId("strip").querySelectorAll(".vert").forEach((box, k) => markFader(box, playsThisScene && k < 8 ? surface.faders[k] : null, k + 1));
  markFader(byId("brightness"), surface?.device ? surface.faders[8] : null, 9);
}

// src/ui/operate/automix.ts
var GAPS = [
  ["off", null],
  ["4", { every: 4 }],
  ["8", { every: 8 }],
  ["16", { every: 16 }],
  ["32", { every: 32 }],
  ["4–16 random", { random: { min: 4, max: 16 } }]
];
var TAKES = [
  ["cut", "CUT"],
  ["auto", "AUTO"],
  ["random", "CUT or AUTO"]
];
function setAutomix(automix) {
  send(onActiveMe({ do: "automix", automix }));
}
function automixNow() {
  const state2 = currentState();
  return state2.mes[state2.activeMe]?.automix ?? null;
}
var lastAutomix = /* @__PURE__ */ new Map();
function renderAutomixButton(automix) {
  const gap = JSON.stringify(automix?.gap ?? null);
  const label = GAPS.find(([, choice2]) => JSON.stringify(choice2) === gap)?.[0] ?? "";
  byId("automixon").classList.toggle("on", !!automix);
  byId("automixgap").textContent = automix ? `${label.replace(" random", "")} beats` : "off";
}
function renderAutomix(state2, me) {
  if (me.automix) lastAutomix.set(state2.activeMe, me.automix);
  renderAutomixButton(me.automix ?? null);
  const gap = JSON.stringify(me.automix?.gap ?? null);
  for (const button of byId("automix").querySelectorAll("button")) button.classList.toggle("on", button.dataset.gap === gap);
  for (const button of byId("automixtake").querySelectorAll("button")) {
    button.classList.toggle("on", button.dataset.take === me.automix?.take);
    button.disabled = !me.automix;
  }
}
function openAutomix() {
  openFlyout(byId("flyautomix"), byId("automixon"));
}
byId("automixon").onclick = openAutomix;
byId("automix").append(
  ...GAPS.map(([label, gap]) => {
    const choose2 = () => setAutomix(gap && { gap, take: (automixNow() ?? lastAutomix.get(currentState().activeMe))?.take ?? "auto" });
    return html2`<button data-gap=${JSON.stringify(gap)} onclick=${choose2}>${label}</button>`;
  })
);
byId("automixtake").append(
  ...TAKES.map(([take2, label]) => {
    const choose2 = () => {
      const now = automixNow();
      if (now) setAutomix({ ...now, take: take2 });
    };
    return html2`<button data-take=${take2} onclick=${choose2}>${label}</button>`;
  })
);

// src/ui/operate/more.ts
function toggleOutputWindow() {
  const state2 = currentState();
  return { do: "showWindow", me: state2.activeMe, open: !state2.mes[state2.activeMe]?.windowOpen, display: null };
}
function fullscreen() {
  return { do: "fullscreen", me: currentState().activeMe };
}
function dskLayer(dsk, index) {
  const status = dsk.level > 0 ? html2`<span class="state air">ON AIR</span>` : dsk.tie ? html2`<span class="state armed">ARMED</span>` : null;
  return html2`<div class="keylayer">
    <div class="title">DSK ${index + 1} · <b>${dsk.source ? nameOf(dsk.source) : "no source"}</b>${status}</div>
    <div class="bar"><div style=${{ width: `${dsk.level * 100}%` }}></div></div>
    <div class="rate">
      <button onclick=${() => send(onDsk(index, { do: "rateDown" }))}>−</button>
      <div class="val">${dsk.rate.toFixed(2)} s</div>
      <button onclick=${() => send(onDsk(index, { do: "rateUp" }))}>+</button>
    </div>
  </div>`;
}
function renderKeepColors(me) {
  byId("keepcolors").classList.toggle("on", me.keepsColors !== "off");
  byId("keepcolorswait").textContent = me.keepsColors === "waiting" ? "waits for colours" : "";
}
function renderKeys(me) {
  morphChildren(byId("keylayers"), (me.dsks ?? []).map(dskLayer));
}
function renderMore(state2, me) {
  byId("rate").textContent = byId("autorate").textContent = `${me.transitionRate.toFixed(2)} s`;
  renderKeepColors(me);
  byId("editorreload").classList.toggle("on", state2.editorReload === "program");
  byId("editorreload").hidden = !state2.editor && !state2.scenes.some((scene) => scene.kind !== "cables");
  byId("alwaysontop").classList.toggle("on", state2.alwaysOnTop);
  byId("alwaysontop").hidden = state2.windowMode === "headless";
  const log = byId("log");
  const atEnd = log.scrollTop + log.clientHeight >= log.scrollHeight - 4;
  const text = state2.log.join("\n");
  if (log.textContent === text) return;
  log.textContent = text;
  if (atEnd) log.scrollTop = log.scrollHeight;
}
byId("keepcolors").onclick = () => send(onActiveMe({ do: "keepColors", on: currentState().mes[currentState().activeMe].keepsColors === "off" }));
byId("ratedn").onclick = () => send(onActiveMe({ do: "rateDown" }));
byId("rateup").onclick = () => send(onActiveMe({ do: "rateUp" }));
byId("editorreload").onclick = () => send({ do: "setEditorReload", reload: currentState().editorReload === "program" ? "preview" : "program" });
byId("alwaysontop").onclick = () => send({ do: "setAlwaysOnTop", on: !currentState().alwaysOnTop });
byId("output").onclick = () => send(toggleOutputWindow());
byId("fullscreen").onclick = () => send(fullscreen());
byId("rescan").onclick = () => send({ do: "rescan" });
function openMore() {
  if (state) renderHealth(state);
  openFlyout(byId("flymore"), byId("more"));
}
byId("more").onclick = openMore;

// src/ui/operate/awake.ts
var SILENT_VIDEO = "data:video/mp4;base64,AAAAIGZ0eXBpc29tAAACAGlzb21pc28yYXZjMW1wNDEAAAjBbW9vdgAAAGxtdmhkAAAAAAAAAAAAAAAAAAAfQAACcQAAAQAAAQAAAAAAAAAAAAAAAAEAAAAAAAAAAAAAAAAAAAABAAAAAAAAAAAAAAAAAABAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAwAAAtN0cmFrAAAAXHRraGQAAAADAAAAAAAAAAAAAAABAAAAAAACcQAAAAAAAAAAAAAAAAAAAAAAAAEAAAAAAAAAAAAAAAAAAAABAAAAAAAAAAAAAAAAAABAAAAAAEAAAABAAAAAAAAkZWR0cwAAABxlbHN0AAAAAAAAAAEAAnEAAAAAAAABAAAAAAJLbWRpYQAAACBtZGhkAAAAAAAAAAAAAAAAAABAAAAFAABVxAAAAAAALWhkbHIAAAAAAAAAAHZpZGUAAAAAAAAAAAAAAABWaWRlb0hhbmRsZXIAAAAB9m1pbmYAAAAUdm1oZAAAAAEAAAAAAAAAAAAAACRkaW5mAAAAHGRyZWYAAAAAAAAAAQAAAAx1cmwgAAAAAQAAAbZzdGJsAAAAunN0c2QAAAAAAAAAAQAAAKphdmMxAAAAAAAAAAEAAAAAAAAAAAAAAAAAAAAAAEAAQABIAAAASAAAAAAAAAABFExhdmM2My4xLjEwMSBsaWJ4MjY0AAAAAAAAAAAAAAAAGP//AAAAMGF2Y0MBQsAK/+EAF2dCwArZBCbARAAAAwAEAAADAAg8SJkgAQAGaMuAZSyAAAAAEHBhc3AAAAABAAAAAQAAABRidHJ0AAAAAAAAAVIAAAAAAAAAGHN0dHMAAAAAAAAAAQAAABQAAEAAAAAAFHN0c3MAAAAAAAAAAQAAAAEAAAAoc3RzYwAAAAAAAAACAAAAAQAAAAoAAAABAAAAAgAAAAEAAAABAAAAZHN0c3oAAAAAAAAAAAAAABQAAAKPAAAACgAAAAsAAAAKAAAACgAAAAoAAAAKAAAACgAAAAoAAAAKAAAACgAAAAoAAAAKAAAACgAAAAoAAAAKAAAACgAAAAoAAAAKAAAACgAAADxzdGNvAAAAAAAAAAsAAAo8AAANKgAADVAAAA16AAANpAAADc4AAA34AAAOHgAADkgAAA5yAAAOnAAABRl0cmFrAAAAXHRraGQAAAADAAAAAAAAAAAAAAACAAAAAAACcQAAAAAAAAAAAAAAAAEBAAAAAAEAAAAAAAAAAAAAAAAAAAABAAAAAAAAAAAAAAAAAABAAAAAAAAAAAAAAAAAAAAkZWR0cwAAABxlbHN0AAAAAAAAAAEAAnEAAAAEAAABAAAAAASRbWRpYQAAACBtZGhkAAAAAAAAAAAAAAAAAAAfQAACdQBVxAAAAAAALWhkbHIAAAAAAAAAAHNvdW4AAAAAAAAAAAAAAABTb3VuZEhhbmRsZXIAAAAEPG1pbmYAAAAQc21oZAAAAAAAAAAAAAAAJGRpbmYAAAAcZHJlZgAAAAAAAAABAAAADHVybCAAAAABAAAEAHN0YmwAAAB+c3RzZAAAAAAAAAABAAAAbm1wNGEAAAAAAAAAAQAAAAAAAAAAAAEAEAAAAAAfQAAAAAAANmVzZHMAAAAAA4CAgCUAAgAEgICAF0AVAAAAAAAfQAAAAQEFgICABRWIVuUABoCAgAECAAAAFGJ0cnQAAAAAAAAfQAAAAQEAAAAgc3R0cwAAAAAAAAACAAAAnQAABAAAAAABAAABAAAAAFhzdHNjAAAAAAAAAAYAAAABAAAATwAAAAEAAAACAAAAAQAAAAEAAAADAAAABwAAAAEAAAAEAAAACAAAAAEAAAAIAAAABwAAAAEAAAAJAAAACAAAAAEAAAKMc3RzegAAAAAAAAAAAAAAngAAABMAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAAQHN0Y28AAAAAAAAADAAACPEAAA0mAAANNAAADVoAAA2EAAANrgAADdgAAA4CAAAOKAAADlIAAA58AAAOpgAAABpzZ3BkAQAAAHJvbGwAAAACAAAAAf//AAAAHHNiZ3AAAAAAcm9sbAAAAAEAAACeAAAAAQAAAGF1ZHRhAAAAWW1ldGEAAAAAAAAAIWhkbHIAAAAAAAAAAG1kaXJhcHBsAAAAAAAAAAAAAAAALGlsc3QAAAAkqXRvbwAAABxkYXRhAAAAAQAAAABMYXZmNjMuMS4xMDEAAAAIZnJlZQAABd1tZGF03ABMYXZjNjMuMS4xMDEAAjBADgEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwAAAnAGBf//bNxF6b3m2Ui3lizYINkj7u94MjY0IC0gY29yZSAxNjUgcjMyMjIgYjM1NjA1YSAtIEguMjY0L01QRUctNCBBVkMgY29kZWMgLSBDb3B5bGVmdCAyMDAzLTIwMjUgLSBodHRwOi8vd3d3LnZpZGVvbGFuLm9yZy94MjY0Lmh0bWwgLSBvcHRpb25zOiBjYWJhYz0wIHJlZj0zIGRlYmxvY2s9MTowOjAgYW5hbHlzZT0weDE6MHgxMTEgbWU9aGV4IHN1Ym1lPTcgcHN5PTEgcHN5X3JkPTEuMDA6MC4wMCBtaXhlZF9yZWY9MSBtZV9yYW5nZT0xNiBjaHJvbWFfbWU9MSB0cmVsbGlzPTEgOHg4ZGN0PTAgY3FtPTAgZGVhZHpvbmU9MjEsMTEgZmFzdF9wc2tpcD0xIGNocm9tYV9xcF9vZmZzZXQ9LTIgdGhyZWFkcz0yIGxvb2thaGVhZF90aHJlYWRzPTEgc2xpY2VkX3RocmVhZHM9MCBucj0wIGRlY2ltYXRlPTEgaW50ZXJsYWNlZD0wIGJsdXJheV9jb21wYXQ9MCBjb25zdHJhaW5lZF9pbnRyYT0wIGJmcmFtZXM9MCB3ZWlnaHRwPTAga2V5aW50PTI1MCBrZXlpbnRfbWluPTEgc2NlbmVjdXQ9NDAgaW50cmFfcmVmcmVzaD0wIHJjX2xvb2thaGVhZD00MCByYz1jcmYgbWJ0cmVlPTEgY3JmPTUxLjAgcWNvbXA9MC42MCBxcG1pbj0wIHFwbWF4PTY5IHFwc3RlcD00IGlwX3JhdGlvPTEuNDAgYXE9MToxLjAwAIAAAAAXZYiEBfyYoAAhfycnJ1111111111114AAAAAGQZo4C/hGAAAAB0GaVAL+EYAAAAAGQZpgF/CMAAAABkGagBfwjAAAAAZBmqAX8IwAAAAGQZrAF/CMAAAABkGa4BfwjAAAAAZBmwAX8IwAAAAGQZsgF/CMARggBwAAAAZBm0AX8IwBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHAAAABkGbYBfwjAEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHAAAABkGbgBfwjAEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHAAAABkGboBfwjAEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHAAAABkGbwBfwjAEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHAAAABkGb4BfwjAEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcAAAAGQZoAF/CMARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcAAAAGQZogF/CMARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcAAAAGQZpAFvCMARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcAAAAGQZpgFfCMARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAc=";
var wakeLock = null;
var video = null;
function silentVideo() {
  const silent = html2`<video playsinline loop disableremoteplayback src=${SILENT_VIDEO}
    style="position:fixed;left:0;bottom:0;width:1px;height:1px;opacity:.01;pointer-events:none"></video>`;
  document.body.append(silent);
  return silent;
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
var TABS = [
  ["showlive", "live"],
  ["showarrange", "edit"],
  ["showtimelines", "timelines"]
];
function gridBuiltFrom(state2, me) {
  const scenes2 = state2.scenes.map((scene) => scene.id + (scene.thumbnail ?? "") + (scene.note ?? "") + scene.autoRestart + JSON.stringify(lookOf(scene))).join("|");
  const arranging = ui.screen === "edit";
  const parts = [state2.activeMe, arranging, ...arranging ? [selected(), bankOf(me), ui.resetAsked] : [], sortedJson(arrangement()), (me.dsks ?? []).length, JSON.stringify(state2.groups), scenes2];
  return parts.join("#");
}
function buildView(state2, me) {
  const from2 = gridBuiltFrom(state2, me);
  const renaming = document.activeElement?.classList.contains("bname");
  if (from2 === ui.viewFrom || drag || renaming) return;
  ui.viewFrom = from2;
  if (ui.screen === "edit") buildArrange(me);
  else {
    buildGrid(me);
    byId("hint").textContent = "";
  }
}
function render(state2) {
  settle(state2);
  keepSelection(state2);
  renderMes(state2);
  const me = state2.mes[state2.activeMe];
  if (!me) return;
  byId("editall").hidden = !state2.editor;
  byId("arrange").hidden = ui.screen !== "edit";
  byId("timelines").hidden = ui.screen !== "timelines";
  byId("deck").hidden = byId("desk").hidden = ui.screen !== "live";
  buildView(state2, me);
  const mixing = me.transitionPosition != null;
  tally(state2, me);
  renderKeys(me);
  renderBeat(state2.beat);
  renderStrip(state2);
  for (const [button, screen] of TABS) byId(button).classList.toggle("on", ui.screen === screen);
  if (ui.screen === "timelines") renderTimelines(state2);
  byId("auto").classList.toggle("lit", mixing);
  byId("autobar").style.width = mixing ? `${me.transitionPosition * 100}%` : "0";
  renderBrightness(me.brightness ?? 1);
  renderSurface(state2.surface);
  renderFaders(state2.surface);
  renderMore(state2, me);
  renderAutomix(state2, me);
  syncPages();
}
onPress(byId("cut"), () => send(onActiveMe({ do: "cut" })));
onPress(byId("auto"), () => send(onActiveMe({ do: "auto" })));
document.addEventListener("focusout", () => scrollTo(0, 0));
function showScreen(screen) {
  if (ui.screen === screen) return;
  ui.screen = screen;
  closeFlyout();
  if (state) render(state);
}
for (const [button, screen] of TABS) byId(button).onclick = () => showScreen(screen);
if (location.hash === "#edit") ui.screen = "edit";
if (location.hash === "#timelines") ui.screen = "timelines";
var KEY_COMMANDS = {
  " ": () => onActiveMe({ do: "auto" }),
  c: () => onActiveMe({ do: "cut" }),
  "+": () => onActiveMe({ do: "rateUp" }),
  "=": () => onActiveMe({ do: "rateUp" }),
  "-": () => onActiveMe({ do: "rateDown" }),
  s: () => ({ do: "rescan" }),
  o: toggleOutputWindow,
  f: fullscreen
};
function onKey(ev, state2) {
  if (ui.screen === "timelines") return timelineKey(ev);
  const key = ev.key;
  if (key === "Escape" && ui.flyoutButton) return closeFlyout();
  if (key === "Escape" && selected()) return select(null);
  if (key === "PageDown" || key === "PageUp") {
    ev.preventDefault();
    showBank(bankOf(state2.mes[state2.activeMe]) + (key === "PageDown" ? 1 : -1));
    return;
  }
  if (key === "Tab") {
    ev.preventDefault();
    send({ do: "activeMe", me: (state2.activeMe + 1) % state2.mes.length });
    return;
  }
  if (/^[1-9]$/.test(key)) {
    const i = sceneOrder(state2.mes[state2.activeMe])[Number(key) - 1];
    const scene = i !== void 0 ? state2.scenes[i].id : void 0;
    if (scene !== void 0) send(onActiveMe(ev.ctrlKey || ev.metaKey ? { do: "program", scene } : { do: "cue", scene }));
    ev.preventDefault();
    return;
  }
  if (key.toLowerCase() === "d" && !ev.ctrlKey && !ev.metaKey) {
    openAutomix();
    return;
  }
  const command2 = KEY_COMMANDS[key.toLowerCase()];
  if (command2 && !ev.ctrlKey && !ev.metaKey) {
    ev.preventDefault();
    send(command2());
  }
}
document.addEventListener("keydown", (ev) => {
  const typing = ["INPUT", "SELECT"].includes(ev.target.tagName);
  if (state && !typing) onKey(ev, state);
});
if (location.search.includes("pin=")) history.replaceState(null, "", "/" + location.hash);
start(render);
