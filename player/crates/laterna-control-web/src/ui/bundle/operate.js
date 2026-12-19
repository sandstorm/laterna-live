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
            morphChildren(ctx2, oldElt, newNode);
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
    morphChildren(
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
  const morphChildren = /* @__PURE__ */ (function() {
    function morphChildren2(ctx, oldParent, newParent, insertionPoint = null, endPoint = null) {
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
    return morphChildren2;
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
          morphChildren(ctx, oldNode, newContent);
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
function post(url, body) {
  return fetch(url, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });
}
var $ = byId;
function el(tag, cls, text) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== void 0) e.textContent = text;
  return e;
}

// src/ui/operate/link.js
var html = document.documentElement.dataset;
var BUILD = html.build;
var WS_PORT = html.wsPort;
var state = null;
var draw = () => {
};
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
  if (s.build && s.build !== BUILD) return location.reload();
  state = s;
  draw(s);
}
var ws = null;
var wsFails = 0;
var cookiePin = () => (document.cookie.match(/(?:^|; )cnpin=([^;]*)/) ?? [])[1] ?? "";
function connect() {
  let sock;
  try {
    sock = new WebSocket(`ws://${location.hostname}:${WS_PORT}/?pin=${encodeURIComponent(cookiePin())}`);
  } catch (e) {
    return setTimeout(connect, 2e3);
  }
  sock.onopen = () => {
    ws = sock;
    wsFails = 0;
    $("offline").style.display = "none";
  };
  sock.onmessage = (m) => {
    const v = JSON.parse(m.data);
    if (v.mes) take(v);
    else if (v.error) $("hint").textContent = v.error;
  };
  sock.onclose = () => {
    if (ws === sock) ws = null;
    if (++wsFails >= 3) fetch("/", { cache: "no-store" }).then((r) => {
      if (r.ok) location.reload();
    }).catch(() => {
    });
    setTimeout(connect, 1e3);
  };
}
function send(msg, url, body) {
  if (ws && ws.readyState === 1) ws.send(JSON.stringify(msg));
  else post(url, body).then(() => poll()).catch(() => {
  });
}
function message(msg) {
  send(msg, "/api/message", msg);
}
function act(action, extra) {
  const body = { action, me: state?.active ?? 0, ...extra };
  send({ act: body }, "/api/act", body);
}
function sendLayout(layout2) {
  send({ layout: layout2 }, "/api/layout", { layout: layout2 });
}
var inflight = false;
function poll() {
  if (inflight || ws && ws.readyState === 1) return;
  inflight = true;
  fetch("/api/state", { cache: "no-store" }).then((r) => {
    if (r.status === 403) location.reload();
    return r.json();
  }).then((s) => {
    $("offline").style.display = "none";
    take(s);
  }).catch(() => {
    $("offline").style.display = "block";
  }).finally(() => {
    inflight = false;
  });
}

// src/ui/operate/view.js
var arranging = false;
function toggleArrange() {
  arranging = !arranging;
}
var built = "";
var needsBuild = (key) => key !== built;
function builtFor(key) {
  built = key;
}
function rebuild() {
  built = "";
}

// src/ui/operate/layout.js
var pendingLayout = null;
var pendingAt = 0;
function layout() {
  const l = pendingLayout ?? state.layout ?? {};
  return { order: l.order ?? [], restart: l.restart ?? {}, cap: l.cap ?? {}, scale: l.scale ?? {}, vis: l.vis ?? {}, banks: l.banks ?? {}, names: l.names ?? {} };
}
function nameOf(id) {
  return state && layout().names[id] || (state?.entries.find((e) => e.id === id)?.name ?? id);
}
var keyRow = (row) => row.startsWith("key");
var rowsOf = (b) => [...(b.keys ?? []).map((_, k) => "key" + (k + 1)), "pgm", "pvw"];
var rowLabel = (row) => keyRow(row) ? "KEY " + row.slice(3) : row.toUpperCase();
var visRow = (row) => row === "pgm" ? "pvw" : row;
function visible(l, b, row, e) {
  row = visRow(row);
  const own = l.vis[b.name]?.[row]?.[e.id], all = l.vis["*"]?.[row]?.[e.id];
  return own ?? all ?? keyRow(row) === (e.role === "key");
}
var restartOf = (l, e) => e.id in l.restart ? l.restart[e.id] : e.restart;
function columns(group) {
  const l = layout();
  const es = state.entries;
  const idx = new Map(es.map((e, i) => [e.id, i]));
  const cols = l.order.filter((id) => idx.has(id)).map((id) => idx.get(id));
  es.forEach((e, i) => {
    if (!cols.includes(i)) cols.push(i);
  });
  return cols.filter((i) => group === void 0 || es[i].group === group);
}
var layoutText = (l) => {
  const sorted = (v) => v && typeof v === "object" && !Array.isArray(v) ? Object.fromEntries(Object.keys(v).sort().map((k) => [k, sorted(v[k])])) : v;
  return JSON.stringify(["order", "restart", "cap", "scale", "vis", "banks", "names"].map((k) => sorted(l?.[k] ?? {})));
};
var sameLayout = (a, b) => layoutText(a) === layoutText(b);
function saveLayout(l) {
  const out = { order: l.order.length ? l.order : columns().map((i) => state.entries[i].id), restart: l.restart, cap: l.cap, scale: l.scale, vis: l.vis, banks: l.banks, names: l.names };
  pendingLayout = out;
  pendingAt = Date.now();
  rebuild();
  redraw();
  sendLayout(out);
}
function settleLayout(s) {
  if (pendingLayout && (sameLayout(s.layout, pendingLayout) || Date.now() - pendingAt > 3e3)) pendingLayout = null;
}

// src/ui/operate/banks.js
var BANKS = 8;
var colsOf = (b) => layout().banks[b.name]?.cols ?? 8;
function banksOf(b) {
  const l = layout(), es = state.entries, cols = colsOf(b), own = l.banks[b.name]?.slots;
  let ls;
  if (own) {
    const idx = new Map(es.map((e, i) => [e.id, i]));
    ls = own.map((x) => x.map((id) => idx.get(id) ?? null));
  } else {
    const rows = rowsOf(b), all = (state.groups ?? []).flatMap((_, g) => columns(g)).filter((i) => rows.some((r) => visible(l, b, r, es[i])));
    ls = Array.from({ length: BANKS }, (_, k) => all.slice(k * cols, (k + 1) * cols));
  }
  return Array.from({ length: BANKS }, (_, k) => Array.from({ length: cols }, (_2, c) => ls[k]?.[c] ?? null));
}
var slotIds = (b) => banksOf(b).map((l) => l.map((i) => i == null ? null : state.entries[i].id));
var bankSet = null;
function bankOf(b) {
  if (bankSet && (bankSet.me !== b.name || b.bank === bankSet.n || Date.now() - bankSet.at > 600)) bankSet = null;
  return bankSet?.n ?? b.bank ?? 0;
}
function showBank(n) {
  const b = state.mes[state.active];
  if (n < 0 || n >= BANKS) return;
  bankSet = { me: b.name, n, at: Date.now() };
  message({ bank: { me: b.name, n } });
  redraw();
}
var bankName = (b, n, l) => layout().banks[b.name]?.names?.[n] || groupsOf(l);
var groupsOf = (l) => [...new Set(l.filter((i) => i != null).map((i) => state.groups?.[state.entries[i].group]?.name))].join(", ");
function rowButtons(b, e) {
  return ["pvw", ...rowsOf(b).filter(keyRow)].map((row) => {
    const on = visible(layout(), b, row, e), x = el("button", "rowb" + (on ? " on" : ""), row === "pvw" ? "PGM / PVW" : rowLabel(row));
    x.onclick = () => setVisible(b, row, e, !on);
    return x;
  });
}
function setVisible(b, row, e, on) {
  const l = layout(), own = l.banks[b.name];
  const banks = own?.slots ? l.banks : { ...l.banks, [b.name]: { ...own, cols: colsOf(b), slots: slotIds(b) } };
  const me = { ...l.vis[b.name] ?? {} };
  for (const r of keyRow(row) ? [row] : ["pvw", "pgm"]) me[r] = { ...me[r] ?? {}, [e.id]: on };
  saveLayout({ ...l, banks, vis: { ...l.vis, [b.name]: me } });
}

// src/ui/operate/widgets.js
var percent = (x) => `${Math.round(x * 100)} %`;
var clamp01 = (x) => Math.min(1, Math.max(0, x));
var toHex = (c) => "#" + [0, 1, 2].map((k) => Math.round(clamp01(c?.[k] ?? 0) * 255).toString(16).padStart(2, "0")).join("");
var fromHex = (h, a) => [1, 3, 5].map((k) => parseInt(h.slice(k, k + 2), 16) / 255).concat([a ?? 1]);
var fmt = (v) => Math.abs(v) >= 100 ? v.toFixed(0) : Math.abs(v) >= 10 ? v.toFixed(1) : v.toFixed(2);
function fillTrack(r) {
  if (r.type === "range") r.style.setProperty("--p", Math.max(0, Math.min(1, (r.value - r.min) / (r.max - r.min))) || 0);
}
document.addEventListener("input", (ev) => fillTrack(ev.target), true);
function numberInput(min, max, value, onValue) {
  const slides = min != null && max != null && max > min;
  const inp = el("input");
  inp.type = slides ? "range" : "number";
  if (slides) {
    inp.min = min;
    inp.max = max;
    inp.step = (max - min) / 1e3;
  } else inp.step = "any";
  inp.value = value;
  fillTrack(inp);
  inp.oninput = () => {
    const v = parseFloat(inp.value);
    if (Number.isFinite(v)) onValue(v);
  };
  return inp;
}
function fader(min, max, value, onValue, onHold = () => {
}) {
  const f = el("div", "vf"), hw = el("i", "hw");
  hw.hidden = true;
  f.append(el("i", "fill"), hw, el("i", "cap"));
  f.tabIndex = 0;
  f.setAttribute("role", "slider");
  let p = 0, from = null;
  f.show = (v) => {
    p = clamp01((v - min) / (max - min)) || 0;
    f.style.setProperty("--p", p);
  };
  const move = (to) => {
    f.show(min + clamp01(to) * (max - min));
    onValue(min + p * (max - min));
  };
  f.onpointerdown = (ev) => {
    if (f.classList.contains("off")) return;
    f.setPointerCapture(ev.pointerId);
    from = { y: ev.clientY, p };
    onHold(true);
  };
  f.onpointermove = (ev) => {
    if (from && ev.clientY !== from.y) move(from.p + (from.y - ev.clientY) / (f.clientHeight - 24));
  };
  f.onpointerup = f.onpointercancel = () => {
    if (from) {
      from = null;
      onHold(false);
    }
  };
  f.onkeydown = (ev) => {
    const d = { ArrowUp: 0.01, ArrowDown: -0.01 }[ev.key];
    if (d && !f.classList.contains("off")) {
      ev.preventDefault();
      move(p + d);
    }
  };
  f.show(value);
  return f;
}
function nameField(cls, value, usual, save) {
  const inp = el("input", "nm " + cls);
  inp.type = "text";
  inp.maxLength = 60;
  inp.value = value;
  inp.placeholder = usual;
  inp.enterKeyHint = "done";
  inp.onkeydown = (ev) => {
    ev.stopPropagation();
    if (ev.key === "Enter") inp.blur();
  };
  inp.onchange = () => setTimeout(() => save(inp.value.trim()), 250);
  return inp;
}

// src/ui/operate/health.js
var SVG = "http://www.w3.org/2000/svg";
var ON_AIR = "#d63a2e";
var PREVIEW = "#3fa34d";
var REST = "#8a8a8a";
var WARN = "#e8c547";
var BAD = "#ff6a60";
var loads = /* @__PURE__ */ new Map();
function spark(title, hint, marks, value, note) {
  const box = el("div", "spark"), svg = document.createElementNS(SVG, "svg");
  svg.setAttribute("viewBox", "0 0 240 30");
  for (const [tag, attrs, tip] of marks) {
    const m = document.createElementNS(SVG, tag);
    for (const [k, v] of Object.entries(attrs)) m.setAttribute(k, v);
    if (tip) {
      const t = document.createElementNS(SVG, "title");
      t.textContent = tip;
      m.append(t);
    }
    svg.append(m);
  }
  const val = el("span", "val", value);
  const small = el("small");
  small.append(...[note].flat());
  val.append(small);
  box.title = hint;
  box.append(el("span", "cap", title), svg, val);
  return box;
}
function recordLoad(b) {
  const now = Math.floor(Date.now() / 1e3), h = b.health;
  const past = (loads.get(b.name) ?? []).filter(([s]) => now - s < 60);
  if (h?.headroom != null && past.at(-1)?.[0] !== now) {
    const g = b.gpuParts ?? { air: 0, preview: 0 };
    past.push([now, 1 - h.headroom, g.air, g.preview, Math.max(0, (h.load?.gpu ?? 0) - g.air - g.preview)]);
  }
  loads.set(b.name, past);
}
function healthLine(b) {
  const h = b.health, box = el("div", "health");
  const ago = (s) => s ? `${s} s ago` : "now";
  const full = Math.max(1, 200 / (h.paceMs || 20));
  const bars = [["line", { x1: 0, x2: 240, y1: 29, y2: 29, stroke: "#3a3a3a" }]];
  h.recent.forEach((n, i) => {
    if (!n) return;
    const y2 = Math.max(6, Math.min(1, n / full) * 28);
    bars.push(["rect", { x: i * 4, width: 3, y: 30 - y2, height: y2, rx: 1, fill: n < full / 2 ? WARN : BAD }, `${ago(59 - i)}: ${n} dropped`]);
  });
  const uneven = h.unevenHz && !h.recent.slice(-10).some((n) => n);
  box.append(spark(
    "Dropped frames · last minute",
    "a dropped frame: the display had no new picture, the one before it stayed for one more. Smooth: none in the last 10 seconds",
    bars,
    b.error ? "✕ stopped" : h.smooth ? "✓ smooth" : uneven ? "✕ uneven" : "✕ stutters",
    h.dropped ? `${h.dropped} dropped` : "none dropped"
  ));
  const now = Math.floor(Date.now() / 1e3), used = h.headroom != null ? 1 - h.headroom : null;
  const past = (loads.get(b.name) ?? []).filter(([s]) => now - s < 60);
  const x = (s) => 238 - (now - s) * 4, y = (u) => 28 - Math.min(1, u) * 26;
  const line = [["line", { x1: 0, x2: 240, y1: 2, y2: 2, stroke: "#5a5a5a", "stroke-dasharray": "2 3" }]];
  for (const [s, , ...parts2] of past) {
    let top = 28;
    parts2.forEach((u, k) => {
      const hgt = Math.min(u * 26, top - 2);
      if (hgt <= 0) return;
      top -= hgt;
      line.push(["rect", { x: x(s) - 2, width: 4, y: top.toFixed(1), height: hgt.toFixed(1), fill: [ON_AIR, PREVIEW, REST][k] }, `${ago(now - s)}: ${["on air", "preview", "mixer and the rest"][k]} ${percent(u)}`]);
    });
  }
  let path = "";
  past.forEach(([s, u, ...parts2], i) => {
    if (u > parts2.reduce((a, c) => a + c, 0) + 0.02) path += `${path && s - past[i - 1][0] < 4 ? "L" : "M"}${x(s)} ${y(u).toFixed(1)}`;
  });
  const last = past.slice(-5), over = (k) => last.reduce((a, v) => a + v[k], 0) / (last.length || 1), mean = over(1);
  if (path) line.push(["path", { d: path, fill: "none", stroke: "#e6e6e6", "stroke-width": 1.5, "stroke-linejoin": "round", "stroke-linecap": "round" }]);
  const l = h.load;
  const parts = l ? `

GPU ${l.gpu != null ? percent(l.gpu) + " (all patches and MEs)" : "not measured"}
patch ${percent(l.patch)} (computing ${percent(l.patchWork)}, waiting ${percent(Math.max(0, l.patch - l.patchWork))})
mixer CPU ${percent(l.mixer)}` : "";
  box.append(spark(
    "Load · last minute",
    "how much of a frame's time is used; at the dashed line (100 %) frames drop. Red: the patches on air, green: preview, grey: the mixer and the rest (all GPU); a white line: the CPU, where it is the limit. With little to do the Mac slows its GPU down, so a light patch can show 30 % too" + parts,
    line,
    used == null ? "–" : (mean >= 0.9 ? "⚠ " : "") + percent(mean),
    used == null ? b.pgm ? "measuring" : "nothing on air" : h.limit !== "GPU" ? `limit: ${h.limit}` : [[ON_AIR, 2, "PGM"], [PREVIEW, 3, "PVW"], [REST, 4, "rest"]].map(([c, k, n]) => {
      const sp = el("span", "", "■");
      sp.style.color = c;
      const part = el("span");
      part.append(sp, `${n} ${Math.round(over(k) * 100)} `);
      return part;
    })
  ));
  const why = [];
  if (h.unevenHz) why.push(`uneven motion: the display refreshes at ${Math.round(h.unevenHz)} Hz, this ME sends ${Math.round(1e3 / h.paceMs)} frames a second`);
  const cap = b.pgm && layout().cap[b.pgm.name];
  if (cap) why.push(`${nameOf(b.pgm.name)} is set to ${cap.fps} renders a second`);
  if (h.cause) why.push(`last drop: ${h.cause}`);
  const text = el("span", "why", why.join(" · ") || " ");
  text.title = why.join("\n");
  box.append(text);
  return box;
}
function renderHealth(s) {
  $("health").replaceChildren(...s.mes.filter((b) => b.health).flatMap((b) => [el("h4", "", `${b.name} · ${b.size[0]}×${b.size[1]} · ${b.fps.toFixed(0)} fps`), healthLine(b)]));
}
function showCost(d, e, periodMs, cap) {
  const c = e?.cost?.live ? e.cost : null;
  const bar = d.querySelector(".cost > span"), txt = d.querySelector(".ms");
  if (!bar || !txt) return;
  const frac = c ? Math.max(c.ms, c.gpuMs ?? 0) / periodMs : 0;
  bar.style.width = `${Math.min(100, frac * 100)}%`;
  bar.parentElement.className = "cost" + (frac > 0.75 ? " hot" : frac > 0.4 ? " warm" : "");
  txt.textContent = !c ? "" : `${Math.max(c.ms, c.gpuMs ?? 0).toFixed(1)}${cap || c.fps < 0.9 * (1e3 / periodMs) ? ` · ${c.fps.toFixed(0)}/s` : ""}`;
  txt.title = c ? `per frame ${c.ms.toFixed(2)} ms (max ${c.maxMs.toFixed(1)}; ${c.cpuMs.toFixed(2)} computing, the rest waiting), GPU ${c.gpuMs != null ? c.gpuMs.toFixed(2) + " ms" : "not measured"}, ${c.fps.toFixed(1)} frames/s, waited for the GPU turn ${c.turnMs.toFixed(1)} ms` : "";
}
function costText(e) {
  const c = e.cost?.live ? e.cost : null;
  return c ? `${c.ms.toFixed(2)} ms per frame (max ${c.maxMs.toFixed(1)}; ${c.cpuMs.toFixed(2)} computing, the rest waiting), GPU ${c.gpuMs != null ? c.gpuMs.toFixed(2) + " ms" : "not measured"}, ${c.fps.toFixed(1)} frames a second` : "Not running: the cost shows while it runs.";
}

// src/ui/operate/mes.js
var alarmShown = "";
function renderAlarm(s) {
  const lines = s.mes.flatMap((b) => [...b.error ? ["stopped: " + b.error] : [], ...b.warnings ?? []].map((w) => `${b.name}: ${w}`));
  if (s.setupOffAir) lines.unshift("the DeckLink wizard is running (Setup): the DeckLink outputs are off air until it ends");
  const black = s.mes.findIndex((b) => b.ftbOn || b.ftb > 0);
  if (black >= 0) lines.unshift(`${s.mes[black].name} is faded to black (FTB)`);
  const down = s.mes.some((b) => b.down?.length);
  const rate = s.mes.findIndex((b) => b.wrongHz);
  const key = JSON.stringify([lines, down, rate, s.mes[rate]?.wrongHz, s.mes[rate]?.targetFps]);
  if (key === alarmShown) return renderRetry(s);
  alarmShown = key;
  const box = $("alarm");
  box.hidden = lines.length === 0;
  const what = el("div", "what");
  what.append(...lines.map((l) => el("div", "", l)));
  box.replaceChildren(what);
  if (black >= 0) {
    const up = el("button", "", "fade up");
    up.onclick = () => act("ftb", { me: black });
    box.append(up);
  }
  if (rate >= 0) {
    const b = s.mes[rate], fps = +b.targetFps.toFixed(2), hz = Math.round(b.wrongHz);
    const display = el("button", "", `display → ${fps} Hz`), show = el("button", "", `show → ${hz} fps`);
    display.title = "the output display goes black for a moment";
    show.title = 'until the switcher ends; for good: "fps" in show.json';
    display.onclick = () => act("displayrate", { me: rate });
    show.onclick = () => act("showrate", { me: rate });
    box.append(display, show);
  }
  if (!down) return;
  const when = el("span", "");
  when.id = "retryin";
  const again = el("button", "", "try now");
  again.title = "an ME's DeckLink outputs restart together: black for about a second";
  again.onclick = () => {
    again.disabled = true;
    post("/api/outputs", { retry: true }).then((r) => r.json()).then((r) => {
      if (!r.ok) $("hint").textContent = "not tried: " + r.error;
    }).catch(() => {
      $("hint").textContent = "switcher not reachable";
    }).finally(() => {
      again.disabled = false;
    });
  };
  box.append(when, again);
  renderRetry(s);
}
function renderRetry(s) {
  const t = s.mes.filter((b) => b.down?.length).map((b) => b.retryIn ?? 0);
  if (t.length) $("retryin").textContent = Math.min(...t) > 0 ? `trying again in ${Math.min(...t)} s` : "trying again now…";
}
function renderMes(s) {
  renderAlarm(s);
  const box = $("mebar");
  while (box.children.length > s.mes.length) box.children[box.children.length - 1].remove();
  while (box.children.length < s.mes.length) {
    const i = box.children.length, d = el("div", "me"), b = el("button", "mename");
    b.onclick = () => act("me", { me: i });
    const h = el("button", "hb");
    h.title = "dropped frames in the last minute (red: it stutters now) · load. Tap: the last minute";
    h.onclick = () => $("more").onclick();
    d.append(b, h);
    box.append(d);
  }
  s.mes.forEach((b, i) => {
    const d = box.children[i], mixing = b.mix != null;
    d.classList.toggle("active", i === s.active);
    const on = (cls, tag, p) => {
      const x = el("span", "on");
      x.append(el("span", "tag " + cls, tag), " " + (p ? nameOf(p.name) : "black"));
      return x;
    };
    const t = [el("span", "name", b.name), on("pgm", mixing ? `${Math.round(b.mix * 100)}%` : "PGM", b.pgm), on(mixing ? "pgm" : "pvw", "PVW", b.pvw)];
    (b.keys ?? []).forEach((k, n) => {
      if (k.level > 0) t.push(el("span", "tag pgm", `KEY ${n + 1}`));
    });
    if (b.automix) t.push(el("span", "tag warn", "AUTOMIX"));
    if (b.loading?.length) t.push(el("span", "tag warn", "loading"));
    d.children[0].replaceChildren(...t);
    recordLoad(b);
    const hb = d.children[1], h = b.health, lost = h?.dropped ?? 0;
    hb.className = "hb" + (h && !h.smooth ? " bad" : lost ? " had" : "");
    hb.replaceChildren(el("b", "", `${lost} dropped`), " · " + (h?.headroom != null ? percent(1 - h.headroom) : "–"));
  });
  const mes = $("mes");
  if (mes.children.length !== s.mes.length) mes.replaceChildren(...s.mes.map((b, i) => {
    const x = el("button", "", b.name);
    x.title = b.name;
    x.onclick = () => act("me", { me: i });
    return x;
  }));
  [...mes.children].forEach((x, i) => x.classList.toggle("on", i === s.active));
  if (!$("flymore").hidden) renderHealth(s);
}

// src/ui/operate/flyout.js
var flyFor = null;
function fly(panel, anchor) {
  const again = !panel.hidden && flyFor === anchor;
  closeFly();
  if (again) return false;
  flyFor = anchor;
  panel.hidden = false;
  const r = anchor.getBoundingClientRect(), w = panel.offsetWidth;
  panel.style.left = Math.max(8, Math.min(innerWidth - w - 8, r.right - w)) + "px";
  placeFly(panel, r);
  return true;
}
function placeFly(panel, r) {
  const h = panel.offsetHeight, below = r.bottom + 6;
  panel.style.top = (below + h <= innerHeight - 8 ? below : r.top - 6 - h >= 8 ? r.top - 6 - h : Math.max(8, innerHeight - 8 - h)) + "px";
}
function closeFly() {
  for (const p of document.querySelectorAll(".fly")) p.hidden = true;
  flyFor = null;
}
document.addEventListener("pointerdown", (ev) => {
  if (flyFor && !ev.target.closest(".fly") && !flyFor.contains(ev.target)) closeFly();
}, true);

// src/ui/operate/follow.js
var CURVE_NAMES = [["sine", "sine"], ["triangle", "triangle"], ["square", "on / off"], ["up", "ramp up"], ["down", "ramp down"], ["hit", "hit"], ["random", "random value"], ["randomCurve", "random curve"]];
var BEAT_STEPS = [[0.25, "1/4"], [0.5, "1/2"], [1, "1"], [2, "2"], [4, "4"], [8, "8"], [16, "16"]];
var BAND_NAMES = [["bass", "bass"], ["mid", "mid"], ["high", "high"], ["all", "all"]];
var pendingAnims = /* @__PURE__ */ new Map();
var animFrame = 0;
function setAnim(id, name, anim) {
  pendingAnims.set(id + "\n" + name, { id, name, anim });
  if (!animFrame) animFrame = requestAnimationFrame(() => {
    animFrame = 0;
    for (const a of pendingAnims.values()) message({ anim: a });
    pendingAnims.clear();
  });
}
function followText(a) {
  if (!a) return "♩";
  const name = (list, v) => list.find(([x]) => x === v)?.[1] ?? v;
  if (a.mode === "beat") return `♩ ${a.curve === "randomColor" ? "any colour" : name(CURVE_NAMES, a.curve)} · ${name(BEAT_STEPS, a.beats)}`;
  return `≋ ${a.band}${!a.each || a.each === "level" ? "" : a.each === "switch" ? " · switch" : " · random"}`;
}
function followButton(e, p) {
  const b = el("button", "fb", followText(e.anims?.[p.name]));
  b.title = "fixed, or follow the beat or the sound";
  b.onclick = () => {
    if (fly($("flyfollow"), b)) followEditor(e.id, p, b.getBoundingClientRect());
  };
  return b;
}
function followEditor(id, p, at) {
  const panel = $("flyfollow"), color = p.kind === "color";
  const entry = () => state.entries.find((x) => x.id === id);
  const a0 = entry()?.anims?.[p.name];
  let a = a0 ? { ...a0 } : null;
  const save = () => setAnim(id, p.name, a ? { ...a } : null);
  const seg = (list, value, pick) => {
    const d = el("div", "mseg");
    for (const [v, text] of list) {
      const b = el("button", v === value ? "on" : "", text);
      b.onclick = () => {
        pick(v);
        save();
        draw2();
      };
      d.append(b);
    }
    return d;
  };
  const ends = () => {
    const now = entry()?.values?.[p.name] ?? p.default;
    if (color) {
      const c = [0, 1, 2].map((k) => +(now?.[k] ?? 0)), alpha = now?.[3] ?? 1;
      return { from: [...c, alpha], to: [...c.map((x) => 1 - x), alpha] };
    }
    const cur = +now || 0, min = p.min ?? Math.min(0, cur), max = p.max ?? (Math.max(cur * 2, 0) || 1);
    return { from: cur, to: max - cur >= cur - min ? max : min };
  };
  const draw2 = () => {
    const title = (t) => el("h4", "", t);
    const parts = [title(p.label), seg([["fixed", "fixed"], ["beat", "♩ beat"], ["audio", "≋ audio"]], a?.mode ?? "fixed", (mode) => {
      const keep = a ? { from: a.from, to: a.to, soft: !!a.soft } : { ...ends(), soft: false };
      a = mode === "fixed" ? null : mode === "beat" ? { mode, curve: color ? "randomColor" : "sine", beats: color ? 1 : 4, ...keep } : { mode, band: "bass", each: color ? "randomColor" : "level", ...keep };
    })];
    if (a) {
      const any = color ? [["randomColor", "any colour"]] : [];
      let steps;
      if (a.mode === "beat") {
        steps = a.curve === "random" || a.curve === "randomColor";
        parts.push(
          title("curve"),
          seg([...CURVE_NAMES.map(([v, t]) => [v, v === "random" && color ? "random between" : t]), ...any], a.curve, (v) => {
            a.curve = v;
          }),
          title("beats"),
          seg(BEAT_STEPS, a.beats, (v) => {
            a.beats = v;
          })
        );
      } else {
        steps = !!a.each && a.each !== "level";
        parts.push(
          title("sound"),
          seg(BAND_NAMES, a.band, (v) => {
            a.band = v;
          }),
          title("it moves"),
          seg([["level", "with the level"], ["switch", "hit: switch"], ["random", color ? "hit: random between" : "hit: random"], ...color ? [["randomColor", "hit: any colour"]] : []], a.each ?? "level", (v) => {
            a.each = v;
          })
        );
      }
      if (steps) parts.push(title("change"), seg([[false, "hard"], [true, "soft"]], !!a.soft, (v) => {
        a.soft = v;
      }));
      if ((a.curve ?? a.each) !== "randomColor" || !steps) {
        const box = el("div", "ends");
        for (const k of ["from", "to"]) {
          const t = el("span");
          if (color) {
            const inp = el("input");
            inp.type = "color";
            inp.value = toHex(a[k]);
            t.textContent = k;
            inp.oninput = () => {
              a[k] = fromHex(inp.value, a[k][3]);
              save();
            };
            box.append(t, inp);
          } else {
            const name = (v) => {
              t.textContent = `${k} ${fmt(v)}`;
            };
            name(a[k]);
            box.append(t, numberInput(p.min, p.max, a[k], (v) => {
              name(v);
              a[k] = v;
              save();
            }));
          }
        }
        parts.push(title("between"), box);
      }
    }
    panel.replaceChildren(...parts);
    placeFly(panel, at);
  };
  draw2();
}

// src/ui/operate/controls.js
var editing = null;
function stopEditing() {
  editing = null;
}
var pendingParams = /* @__PURE__ */ new Map();
var paramFrame = 0;
function setParam(id, name, value) {
  sendSoon(id + "\n" + name, { param: { id, name, value } });
}
function sendSoon(key, m) {
  pendingParams.set(key, m);
  if (!paramFrame) paramFrame = requestAnimationFrame(() => {
    paramFrame = 0;
    for (const m2 of pendingParams.values()) message(m2);
    pendingParams.clear();
  });
}
var AUDIO = "@audio";
var ranged = (p) => p.kind === "float" && p.min != null && p.max != null && p.max > p.min;
var hasFader = (p) => ranged(p) || p.kind === "color";
function pointRange(p) {
  if (Array.isArray(p.min) && Array.isArray(p.max) && p.max[0] > p.min[0] && p.max[1] > p.min[1]) return { min: p.min, max: p.max };
  const big = (p.default ?? []).some((v) => Math.abs(v) > 1);
  const size = state?.mes?.[state.active]?.size ?? [1920, 1080];
  return { min: [0, 0], max: big ? size : [1, 1] };
}
function onAir(id) {
  return (state?.mes ?? []).some((b) => b.pgm?.name === id || b.mix != null && b.pvw?.name === id || (b.keys ?? []).some((k) => k.src === id && k.level > 0));
}
function control(e, p) {
  const box = el("div", "ctrl");
  const head = el("div", "cl");
  const val = el("span");
  head.append(el("b", "", p.label), val);
  box.append(head);
  const send2 = (v) => setParam(e.id, p.name, v);
  const hold = (inp) => {
    inp.addEventListener("pointerdown", () => {
      editing = p.name;
    });
    inp.addEventListener("focus", () => {
      editing = p.name;
    });
    const done = () => {
      if (editing === p.name) editing = null;
    };
    inp.addEventListener("pointerup", done);
    inp.addEventListener("pointercancel", done);
    inp.addEventListener("blur", done);
  };
  let sync = () => {
  };
  switch (p.kind) {
    case "float": {
      const follows = !!e.anims?.[p.name];
      val.className = "v";
      if (ranged(p)) {
        const f = fader(p.min, p.max, p.default, (v) => {
          show(v);
          send2(v);
        }, (on) => {
          editing = on ? p.name : null;
        });
        f.classList.toggle("off", follows);
        box.className = "ctrl vert" + (follows ? " follows" : "");
        const name = el("b", "", p.label);
        name.title = p.label;
        const audio = p.name === AUDIO, beat = audio ? el("span", "nobeat", "intensity") : followButton(e, p);
        if (!audio) {
          beat.className = "fb beatb" + (follows ? " on" : "");
          if (!follows) beat.textContent = "♩ beat";
        }
        const show = (v) => {
          val.textContent = audio ? percent(v) : fmt(v);
        };
        box.replaceChildren(name, val, beat, f, el("span", "fn"));
        sync = (v) => {
          if (typeof v === "number") {
            f.show(v);
            show(v);
          }
        };
        break;
      }
      head.append(followButton(e, p));
      box.classList.toggle("follows", follows);
      const inp = numberInput(p.min, p.max, p.default, (v) => {
        val.textContent = fmt(v);
        send2(v);
      });
      hold(inp);
      inp.disabled = follows;
      box.append(inp);
      sync = (v) => {
        if (typeof v === "number") {
          inp.value = v;
          val.textContent = fmt(v);
        }
      };
      break;
    }
    case "bool": {
      const bt = el("button", "toggle");
      bt.onclick = () => {
        const on = !bt.classList.contains("on");
        sync(on);
        send2(on);
      };
      box.append(bt);
      sync = (v) => {
        bt.classList.toggle("on", !!v);
        bt.textContent = v ? "on" : "off";
      };
      break;
    }
    case "choice": {
      const seg = el("div", "mseg");
      const bts = p.values.map((v, k) => {
        const bt = el("button", "", p.labels[k] ?? String(v));
        bt.onclick = () => {
          sync(v);
          send2(v);
        };
        return bt;
      });
      seg.append(...bts);
      box.append(seg);
      sync = (v) => bts.forEach((bt, k) => bt.classList.toggle("on", p.values[k] === v));
      break;
    }
    case "color": {
      const follows = !!e.anims?.[p.name];
      const inp = el("input");
      inp.type = "color";
      inp.title = "any colour";
      inp.disabled = follows;
      val.className = "v";
      let alpha = 1, dragging = false;
      inp.oninput = () => {
        val.textContent = inp.value;
        send2(fromHex(inp.value, alpha));
      };
      hold(inp);
      const f = fader(0, 1, 0, (pos) => sendSoon(e.id + "\n" + p.name, { hue: { id: e.id, name: p.name, pos } }), (on) => {
        dragging = on;
      });
      f.classList.add("hue");
      f.classList.toggle("off", follows);
      box.className = "ctrl vert" + (follows ? " follows" : "");
      const name = el("b", "", p.label), beat = followButton(e, p);
      name.title = p.label;
      beat.className = "fb beatb" + (follows ? " on" : "");
      if (!follows) beat.textContent = "♩ beat";
      box.replaceChildren(name, val, beat, f, el("span", "fn"), inp);
      sync = (v, hue) => {
        if (!Array.isArray(v)) return;
        alpha = v[3] ?? 1;
        inp.value = toHex(v);
        val.textContent = inp.value;
        if (!dragging && hue != null) f.show(hue);
      };
      break;
    }
    case "point": {
      const range = pointRange(p);
      const pad = el("div", "pad");
      const size = state?.mes?.[state.active]?.size ?? [16, 9];
      pad.style.aspectRatio = `${size[0]} / ${size[1]}`;
      const hx = el("div", "hx"), hy = el("div", "hy"), dot = el("div", "dot");
      pad.append(hx, hy, dot);
      let cur = [0, 0];
      const show = () => {
        const fx = (cur[0] - range.min[0]) / (range.max[0] - range.min[0]), fy = (cur[1] - range.min[1]) / (range.max[1] - range.min[1]);
        const l = Math.max(0, Math.min(1, fx)) * 100 + "%", t = (1 - Math.max(0, Math.min(1, fy))) * 100 + "%";
        dot.style.left = hy.style.left = l;
        dot.style.top = hx.style.top = t;
        val.textContent = cur.map(fmt).join(", ");
      };
      const at = (ev) => {
        const r = pad.getBoundingClientRect();
        const fx = Math.max(0, Math.min(1, (ev.clientX - r.left) / r.width)), fy = Math.max(0, Math.min(1, 1 - (ev.clientY - r.top) / r.height));
        cur = [range.min[0] + fx * (range.max[0] - range.min[0]), range.min[1] + fy * (range.max[1] - range.min[1])];
        show();
        send2(cur);
      };
      pad.addEventListener("pointerdown", (ev) => {
        editing = p.name;
        pad.setPointerCapture(ev.pointerId);
        at(ev);
      });
      pad.addEventListener("pointermove", (ev) => {
        if (pad.hasPointerCapture(ev.pointerId)) at(ev);
      });
      const done = () => {
        if (editing === p.name) editing = null;
      };
      pad.addEventListener("pointerup", done);
      pad.addEventListener("pointercancel", done);
      pad.addEventListener("dblclick", () => {
        cur = [...p.default];
        show();
        send2(cur);
      });
      box.append(pad);
      sync = (v) => {
        if (Array.isArray(v)) {
          cur = [+v[0] || 0, +v[1] || 0];
          show();
        }
      };
      break;
    }
    case "image": {
      box.classList.add("wide");
      const row = el("div", "imgs");
      const name = (c) => c.replace(/^show:images\//, "");
      const bts = (e.images ?? []).map((c) => {
        const bt = el("button");
        bt.title = c;
        const img = el("img");
        img.loading = "lazy";
        img.src = `/api/image?id=${encodeURIComponent(e.id)}&f=${encodeURIComponent(c)}`;
        bt.append(img, el("span", "", name(c)));
        bt.onclick = () => {
          sync(c);
          send2(c);
        };
        bt.dataset.choice = c;
        return bt;
      });
      const up = el("label");
      const file = el("input");
      file.type = "file";
      file.accept = "image/png,image/jpeg,image/webp";
      up.append("＋ upload", file);
      file.onchange = () => {
        const f = file.files?.[0];
        if (!f) return;
        up.firstChild.textContent = "uploading…";
        fetch(`/api/upload?name=${encodeURIComponent(f.name)}`, { method: "POST", body: f }).then((r) => r.json()).then((r) => {
          if (r.ok) {
            sync(r.value);
            send2(r.value);
          } else $("hint").textContent = r.error;
        }).catch((err) => {
          $("hint").textContent = "upload: " + err;
        }).finally(() => {
          up.firstChild.textContent = "＋ upload";
          file.value = "";
        });
      };
      row.append(...bts, up);
      box.append(row);
      sync = (v) => {
        val.textContent = name(String(v ?? ""));
        bts.forEach((b) => b.classList.toggle("on", b.dataset.choice === v));
      };
      break;
    }
    case "text": {
      const inp = el("input");
      inp.type = "text";
      inp.oninput = () => {
        if (!onAir(e.id)) send2(inp.value);
      };
      inp.onchange = () => send2(inp.value);
      hold(inp);
      box.append(inp);
      sync = (v) => {
        inp.value = v ?? "";
      };
      break;
    }
    case "event": {
      const bt = el("button", "fire", "fire");
      bt.onclick = () => send2(true);
      box.append(bt);
      break;
    }
  }
  box.sync = sync;
  return box;
}

// src/ui/operate/settings.js
var CAPS = [0, 30, 15, 10, 5, 2, 1];
var setsOpen = false;
function settings(e, edit) {
  const l = layout();
  const rs = restartOf(l, e), cap = l.cap[e.id], sc = l.scale[e.id];
  const box = el("div", edit ? "sets panel" : "sets");
  const gear = el("button", "gearb" + (setsOpen ? " on" : ""), "⚙");
  gear.title = "change its name, the rows it is on, restart on take, frame rate, resolution";
  gear.onclick = () => {
    setsOpen = !setsOpen;
    redraw();
  };
  if (!edit) box.append(gear);
  const set = (field, v) => {
    const now = layout(), m = { ...now[field] };
    if (v === void 0) delete m[e.id];
    else m[e.id] = v;
    saveLayout({ ...now, [field]: m });
  };
  const choice = (title, options, cur, pick, hint) => {
    const item = el(edit ? "label" : "span", "", title);
    if (hint) item.title = hint;
    if (edit) {
      const s = el("select");
      for (const [, label] of options) s.append(el("option", "", label));
      s.selectedIndex = options.findIndex(([v]) => v === cur);
      s.onchange = () => pick(options[s.selectedIndex][0]);
      item.append(s);
    } else item.append(el("b", "", options.find(([v]) => v === cur)?.[1] ?? `${cur}`));
    box.append(item);
  };
  if (edit) {
    const item = el("label", "", "name");
    item.append(nameField("pname", l.names[e.id] ?? "", e.name, (v) => {
      const now = layout(), names = { ...now.names };
      if (v && v !== e.name) names[e.id] = v;
      else delete names[e.id];
      saveLayout({ ...now, names });
    }));
    box.append(item);
  }
  if (edit) {
    const b = state.mes[state.active], item = el("span", "", `on ${b.name} as`);
    item.append(...rowButtons(b, e));
    box.append(item);
  }
  choice(
    "on take",
    [[true, "restart"], [false, "keep running"]],
    rs,
    (v) => set("restart", v),
    rs ? "runs on preview; at the take a fresh copy starts from its first frame" : "goes on air as it runs on preview"
  );
  const rates = CAPS.includes(cap?.fps ?? 0) ? CAPS : [...CAPS, cap.fps];
  choice(
    "frame rate",
    rates.map((f) => [f, f ? `${f}/s` : "every frame"]),
    cap?.fps ?? 0,
    (fps) => set("cap", fps ? { fps, blend: cap?.blend ?? true } : void 0)
  );
  if (cap) choice("between renders", [[true, "crossfade"], [false, "hold"]], cap.blend, (blend) => set("cap", { ...cap, blend }));
  choice(
    "resolution",
    [[1, "full"], [2, "half"], [4, "quarter"]],
    sc?.div ?? 1,
    (div) => set("scale", div > 1 ? { div, dither: sc?.dither ?? false } : void 0),
    "a change reloads the patch"
  );
  if (sc) choice("dither", [[false, "off"], [true, "noise"]], sc.dither, (dither) => set("scale", { ...sc, dither }), "a fine noise, so soft gradients show no steps");
  return box;
}

// src/ui/operate/strip.js
var selected = (() => {
  try {
    return localStorage.getItem("cn-sel");
  } catch (e) {
    return null;
  }
})();
var stripShown = "";
var serverSel;
var selSentAt = 0;
function select(id) {
  serverSel = id;
  selSentAt = Date.now();
  message({ sel: id });
  keepSel(id);
  redraw();
}
function syncSel(s) {
  const now = s.sel ?? null;
  if (serverSel === void 0) {
    serverSel = now;
    if (now === null && selected) {
      serverSel = selected;
      message({ sel: selected });
    } else if (now !== selected) keepSel(now);
    return;
  }
  if (now === serverSel || Date.now() - selSentAt < 500) return;
  serverSel = now;
  keepSel(now);
}
function keepSel(id) {
  selected = id;
  try {
    id ? localStorage.setItem("cn-sel", id) : localStorage.removeItem("cn-sel");
  } catch (e) {
  }
  stripShown = "";
}
function slotButton(e, k) {
  const bt = el("button", "slot", String(k));
  let t = null, stored = false;
  const stop = () => {
    clearTimeout(t);
    t = null;
    bt.classList.remove("holding");
  };
  bt.onpointerdown = (ev) => {
    ev.preventDefault();
    stored = false;
    bt.classList.add("holding");
    t = setTimeout(() => {
      stop();
      stored = true;
      message({ preset: { id: e.id, slot: k, op: "store" } });
      bt.classList.add("flash");
      setTimeout(() => bt.classList.remove("flash"), 300);
    }, 600);
  };
  bt.onpointerup = () => {
    const was = t !== null;
    stop();
    if (was && !stored) message({ preset: { id: e.id, slot: k, op: "recall" } });
  };
  bt.onpointerleave = bt.onpointercancel = stop;
  bt.oncontextmenu = (ev) => ev.preventDefault();
  bt.title = "tap: recall · hold: store";
  return bt;
}
function renderStrip(s) {
  const box = $("strip");
  const e = s.entries.find((x) => x.id === selected);
  for (const b of $("grid").querySelectorAll(".selb")) {
    b.classList.toggle("on", b.dataset.sel === selected);
  }
  if (!e) {
    box.hidden = true;
    stripShown = "";
    if (!$("flyfollow").hidden) closeFly();
    return;
  }
  box.hidden = false;
  const l = layout();
  const key = JSON.stringify((e.params ?? []).map((p) => followText(e.anims?.[p.name]))) + JSON.stringify([e.id, l.names[e.id], setsOpen, restartOf(l, e), l.cap[e.id], l.scale[e.id], l.vis, s.active]) + JSON.stringify(e.params) + e.paramsKnown + JSON.stringify(e.images ?? null) + (s.mes[s.active]?.size ?? "");
  if (key !== stripShown) {
    stripShown = key;
    stopEditing();
    const head = el("div", "shead");
    const name = el("div", "sname"), line = el("div", "sline");
    line.append(el("b", "", nameOf(e.id)), el("span", "skind", e.kind), el("span", "scost"));
    name.append(line, settings(e, false));
    const slots = el("div", "slots");
    const reset = el("button", "reset", "reset");
    reset.title = "the patch's own values, nothing follows the beat";
    reset.onclick = () => message({ reset: e.id });
    const rnd = el("button", "rnd", "🎲");
    rnd.title = "new floats, colours and points within their ranges";
    rnd.onclick = () => message({ randomize: e.id });
    for (let k = 1; k <= 14; k++) {
      slots.append(slotButton(e, k));
      if (k === 7) slots.append(rnd);
    }
    slots.append(reset);
    const close = el("button", "sbtn", "✕");
    close.onclick = () => select(null);
    head.append(name, slots);
    if (e.edit) {
      const ed = el("a", "sbtn", "edit ↗");
      ed.href = e.edit;
      ed.target = "_blank";
      head.append(ed);
    }
    head.append(close);
    const faders = el("div", "faders"), others = [];
    for (const p of e.params ?? []) {
      const c = control(e, p);
      c.dataset.name = p.name;
      if (hasFader(p)) faders.append(c);
      else {
        c.classList.add("other", p.kind);
        others.push(c);
      }
    }
    faders.append(...others);
    if (setsOpen) head.append(settings(e, true));
    box.replaceChildren(head, faders);
    if (!(e.params ?? []).some((p) => p.name !== AUDIO)) {
      box.append(el("p", "dim", e.kind !== "cables" ? "No controls." : !e.paramsKnown ? "Its variables show here once it has loaded (cue it)." : "No controls: this patch has no variables. Add them in the editor (Ops.Vars.VarSetNumber / Bool / String) and read them where needed."));
    }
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

// src/ui/operate/grid.js
function follow(id) {
  if (selected !== id) select(id);
}
function sourceButton(e, i, row, num) {
  const d = el("button", "src " + (keyRow(row) ? "key" : row));
  if (e.thumb && row === "pvw") {
    d.style.backgroundImage = `url("${e.thumb}")`;
    d.classList.add("thumb");
  }
  const top = el("span", "num");
  if (num !== void 0) top.append(row === "pgm" ? `⌃${num}` : `${num}`);
  if (e.note) {
    const n = el("span", "note");
    n.title = e.note;
    top.append(n);
  }
  const cap = layout().cap[e.id];
  if (cap) top.append(el("span", "capb", `${cap.fps}/s${cap.blend ? " ⇢" : ""}`));
  const sc = layout().scale[e.id];
  if (sc) top.append(el("span", "capb", sc.div === 2 ? "½" : "¼"));
  d.title = nameOf(e.id);
  d.append(top, ...row !== "pgm" ? [el("span", "label", nameOf(e.id))] : [], el("span", "ms"), costBar());
  if (keyRow(row) && !arranging) {
    const k = +row.slice(3) - 1;
    const h = el("div", "halves");
    const left = el("span", "arm"), right = el("span", "go");
    left.onclick = (ev) => {
      ev.stopPropagation();
      act("keyarm", { key: k, id: e.id });
      follow(e.id);
    };
    right.onclick = (ev) => {
      ev.stopPropagation();
      act("keyauto", { key: k });
      follow(e.id);
    };
    h.append(left, right);
    d.append(h);
  }
  d.dataset.id = e.id;
  d.dataset.row = row;
  d.onclick = () => {
    if (keyRow(row)) act("keyarm", { key: +row.slice(3) - 1, id: e.id });
    else act(row === "pgm" ? "program" : "cue", { id: e.id });
    follow(e.id);
  };
  return d;
}
function costBar() {
  const c = el("div", "cost");
  c.append(el("span"));
  return c;
}
var sceneOrder = [];
function buildGrid(b) {
  const l = layout(), es = state.entries, rows = rowsOf(b), ls = banksOf(b), now = bankOf(b), cols = colsOf(b), all = ls[now];
  const scroll = document.querySelector(".gridwrap")?.scrollLeft ?? 0;
  const g = el("div", "grid");
  g.style.gridTemplateColumns = `repeat(${cols}, minmax(0, 1fr))`;
  g.style.minWidth = `${cols * 78 - 6}px`;
  $("strip").style.setProperty("--cols", cols);
  const tracks = ["34px", "5px", "42px"], labels = [el("div", "rl", "BANK"), el("div", "rule"), el("div", "rl sel", "SEL")], cells = [];
  for (let k = 0; k < cols; k++) {
    if (k >= BANKS) {
      cells.push(el("div"));
      continue;
    }
    const name = bankName(b, k, ls[k]);
    const bt = el("button", "bankb" + (k === now ? " on" : "") + (name ? "" : " none"), String(k + 1));
    if (name) bt.append(el("small", "", name));
    bt.title = name;
    bt.onclick = () => showBank(k);
    cells.push(bt);
  }
  cells.push(el("div", "rule all"));
  for (const i of all) {
    if (i == null) {
      cells.push(el("div"));
      continue;
    }
    const id = es[i].id, bt = el("button", "selb", "SEL");
    bt.title = nameOf(id);
    bt.dataset.sel = id;
    bt.onclick = () => select(selected === id ? null : id);
    cells.push(bt);
  }
  sceneOrder = all.filter((i) => i != null && visible(l, b, "pvw", es[i]));
  for (const row of rows) {
    if (row === "pgm" && rows[0] !== "pgm") {
      for (let k = 0; k < cols; k++) cells.push(el("div", "rowgap"));
      labels.push(el("div", "rowgap"));
      tracks.push("4px");
    }
    labels.push(el("div", "rl", rowLabel(row)));
    tracks.push(keyRow(row) ? "48px" : "76px");
    for (const i of all) {
      const cell = el("div", "cell");
      if (i == null || !visible(l, b, row, es[i])) cell.append(el("div", "empty"));
      else {
        const n = sceneOrder.indexOf(i) + 1;
        cell.append(sourceButton(es[i], i, row, !keyRow(row) && n > 0 && n <= 9 ? n : void 0));
      }
      cells.push(cell);
    }
  }
  g.replaceChildren(...cells);
  g.style.gridTemplateRows = $("labels").style.gridTemplateRows = tracks.join(" ");
  $("labels").replaceChildren(...labels);
  const gw = el("div", "gridwrap");
  gw.append(g);
  swipes(gw);
  $("grid").replaceChildren(gw);
  gw.scrollLeft = scroll;
}
function swipes(gw) {
  let from = null;
  gw.addEventListener("touchstart", (ev) => {
    const t = ev.touches[0];
    from = ev.touches.length === 1 && gw.scrollWidth <= gw.clientWidth + 2 ? { x: t.clientX, y: t.clientY } : null;
  }, { passive: true });
  gw.addEventListener("touchend", (ev) => {
    if (!from) return;
    const t = ev.changedTouches[0], dx = t.clientX - from.x, dy = t.clientY - from.y;
    from = null;
    if (Math.abs(dx) < 80 || Math.abs(dx) < 2 * Math.abs(dy)) return;
    ev.preventDefault();
    showBank(bankOf(state.mes[state.active]) + (dx < 0 ? 1 : -1));
  });
}
function tally(s, b) {
  const mixing = b.mix !== null && b.mix !== void 0;
  const byId2 = new Map(s.entries.map((e) => [e.id, e]));
  const periodMs = b.timing?.periodMs ?? 1e3 / 50;
  const caps = layout().cap;
  for (const d of $("grid").querySelectorAll(".src")) {
    const row = d.dataset.row, id = d.dataset.id;
    showCost(d, byId2.get(id), periodMs, caps[id]);
    if (row === "pgm") d.classList.toggle("on", id === b.pgm?.name);
    else if (row === "pvw") {
      d.classList.toggle("on", id === b.pvw?.name);
      d.classList.toggle("mixing", mixing);
    } else {
      const k = b.keys[+row.slice(3) - 1];
      const cur = k?.src === id && (k.tie || k.on || k.level > 0), air = cur && k.level > 0;
      d.classList.toggle("on", cur);
      d.classList.toggle("air", air);
      d.classList.toggle("armed", cur && k.tie);
      const h = d.querySelector(".halves");
      if (h && cur) {
        h.children[0].textContent = k.tie ? "✕ disarm" : "off with take";
        h.children[1].textContent = air ? "OFF" : "TO PGM";
        h.children[0].dataset.short = k.tie ? "✕" : "take";
        h.children[1].dataset.short = air ? "OFF" : "PGM";
      }
    }
  }
}

// src/ui/operate/arrange.js
var drag = null;
function saveSlots(b, slots, cols = colsOf(b)) {
  const l = layout(), me = l.banks[b.name];
  const all = slots.map((x, k) => [...x, ...(me?.slots?.[k] ?? []).slice(x.length)]);
  saveLayout({ ...l, banks: { ...l.banks, [b.name]: { cols, slots: all, ...me?.names && { names: me.names } } } });
}
var setCols = (b, cols) => saveSlots(b, slotIds(b), cols);
var beyond = (b) => (layout().banks[b.name]?.slots ?? []).flatMap((l) => l.slice(colsOf(b))).filter((id) => id != null && state.entries.some((e) => e.id === id)).length;
function nameBank(b, n, name) {
  const l = layout(), me = l.banks[b.name] ?? { cols: 8 };
  const names = Array.from({ length: BANKS }, (_, k) => k === n ? name : me.names?.[k] ?? "");
  saveLayout({ ...l, banks: { ...l.banks, [b.name]: { ...me, names } } });
}
function placed(old, id, from, to) {
  const slots = old.map((l2) => [...l2]);
  if (from) slots[from.l][from.k] = null;
  if (!to) return slots;
  const l = slots[to.l];
  if (l[to.k] != null) {
    let gap = from?.l === to.l ? from.k : l.indexOf(null, to.k);
    if (gap < 0) gap = l.lastIndexOf(null, to.k);
    if (gap < 0) {
      const next = [...slots.slice(to.l + 1), ...slots.slice(0, to.l)].find((x) => x.includes(null));
      if (!next) return null;
      gap = l.length - 1;
      next[next.indexOf(null)] = l[gap];
    }
    l.splice(gap, 1);
    l.splice(to.k, 0, null);
  }
  l[to.k] = id;
  return slots;
}
function putPatch(b, id, from, to) {
  const slots = placed(slotIds(b), id, from, to);
  if (slots) saveSlots(b, slots);
  else redraw();
}
function resetBanks(b) {
  const l = layout(), own = {};
  for (const [row, ids] of Object.entries(l.vis[b.name] ?? {})) own[row] = Object.fromEntries(Object.entries(ids).filter(([, on]) => on));
  const vis = { ...l.vis, [b.name]: own };
  for (const e of state.entries) {
    if (rowsOf(b).some((r) => visible({ ...l, vis }, b, r, e))) continue;
    for (const r of ["pvw", "pgm"]) (own[r] ??= {})[e.id] = true;
  }
  const { slots, ...rest } = l.banks[b.name] ?? {};
  rest.cols = [8, 10, 12, 16].find((n) => n >= colsOf(b) && n * BANKS >= state.entries.length) ?? 16;
  saveLayout({ ...l, vis, banks: { ...l.banks, [b.name]: rest } });
}
function buildArrange(b) {
  const es = state.entries, ls = banksOf(b), cols = colsOf(b), box = $("arrange"), scroll = box.scrollTop, stockScroll = box.querySelector(".stock")?.scrollTop ?? 0;
  const tools = el("div", "tools"), count = el("div", "mseg");
  for (const n of [8, 10, 12, 16]) {
    const x = el("button", n === cols ? "on" : "", String(n));
    x.onclick = () => setCols(b, n);
    count.append(x);
  }
  const title = el("span", "", "banks of ");
  title.append(el("b", "", b.name));
  const more = beyond(b);
  tools.append(title, el("span", "", "columns"), count, el("span", "", more ? `${more} ${more === 1 ? "patch" : "patches"} further right not shown: more columns bring them back` : cols > 8 ? "the APC has the first 8 (blue line)" : ""));
  const had = [...box.querySelectorAll(".tile")].filter((t) => t.dataset.id);
  const tile = (i, at) => {
    const e = es[i], here = (t2) => at ? +t2.dataset.l === at.l && +t2.dataset.k === at.k : t2.dataset.l === void 0;
    const same = had.filter((t2) => t2.dataset.id === e.id && t2.dataset.l === void 0 === !at), t = same.find(here) ?? same[0] ?? el("div");
    if (same.length) had.splice(had.indexOf(t), 1);
    t.className = "tile" + (e.id === selected ? " sel" : "");
    t.style.transform = t.style.opacity = "";
    const pic = e.thumb ? `url("${e.thumb}")` : "";
    if (t.dataset.pic !== pic) t.style.backgroundImage = t.dataset.pic = pic;
    t.dataset.id = e.id;
    t.title = nameOf(e.id);
    const l = layout(), on = ["pvw", ...rowsOf(b).filter(keyRow)].filter((r) => visible(l, b, r, e));
    const badge = on.length === 1 && on[0] === "pvw" ? "" : on.length ? on.map((r) => r === "pvw" ? "PGM" : "K" + r.slice(3)).join(" ") : "off";
    t.replaceChildren(el("span", "", nameOf(e.id)), ...badge ? [el("i", badge === "off" ? "off" : "", badge)] : []);
    t.onpointerdown = (ev) => dragTile(ev, b, e, at, t);
    return t;
  };
  const rows = ls.map((l, n) => {
    const r = el("div", "lrow");
    r.style.gridTemplateColumns = `34px minmax(90px, 1.4fr) repeat(${cols}, minmax(0, 1fr))`;
    const go = el("button", n === bankOf(b) ? "on" : "", String(n + 1));
    go.title = "show this bank";
    go.onclick = () => showBank(n);
    r.append(go, nameField("bname", layout().banks[b.name]?.names?.[n] ?? "", groupsOf(l) || "name", (v) => nameBank(b, n, v)));
    l.forEach((i, k) => {
      let t;
      if (i != null) t = tile(i, { l: n, k });
      else {
        t = el("div", "tile free");
        t.onclick = () => {
          if (selected) putPatch(b, selected, null, { l: n, k });
        };
      }
      t.dataset.l = n;
      t.dataset.k = k;
      if (k === 7 && cols > 8) t.classList.add("apcend");
      r.append(t);
    });
    return r;
  });
  const stock = el("div", "stock"), used = new Set(ls.flat());
  (state.groups ?? []).forEach((g, gi) => {
    const of = columns(gi);
    if (!of.length) return;
    stock.append(el("h5", "", g.name));
    for (const i of of) {
      const t = tile(i, null);
      t.classList.toggle("placed", used.has(i));
      stock.append(t);
    }
  });
  const picked = es.find((e) => e.id === selected);
  if (picked) {
    const on = el("div", "rowsof");
    on.append(el("b", "", nameOf(picked.id)), ...rowButtons(b, picked));
    tools.append(on);
  }
  const reset = el("button", "resetall", "RESET");
  reset.append(el("small", "", "put ALL patches into the banks"));
  reset.onclick = () => {
    if (reset.classList.contains("sure")) return resetBanks(b);
    reset.classList.add("sure");
    reset.replaceChildren("REALLY RESET?", el("small", "", `the banks of ${b.name} are arranged anew, group by group`));
    setTimeout(() => {
      if (reset.isConnected) buildArrange(b);
    }, 4e3);
  };
  const gallery = el("div", "gallery");
  gallery.append(stock, reset);
  box.replaceChildren(tools, ...rows, gallery);
  box.scrollTop = scroll;
  stock.scrollTop = stockScroll;
}
function dragTile(ev, b, e, from, tile) {
  ev.preventDefault();
  const x0 = ev.clientX, y0 = ev.clientY, r = tile.getBoundingClientRect(), box = $("arrange");
  const old = slotIds(b), stock = box.querySelector(".stock");
  const cells = [...box.querySelectorAll(".lrow .tile")].map((t) => ({ t, l: +t.dataset.l, k: +t.dataset.k, r: t.getBoundingClientRect() }));
  const cell = (l, k) => cells.find((c) => c.l === l && c.k === k);
  const top0 = box.scrollTop, scrolled = () => box.scrollTop - top0;
  let ghost = null, hole = null, to;
  drag = { id: e.id };
  const target = (m) => {
    const y = m.clientY + scrolled(), first = cells[0].r, last = cells.at(-1).r;
    if (y >= first.top - 8 && y <= last.bottom + 4 && m.clientX >= first.left - 8 && m.clientX <= last.right + 8) {
      const d = (c2) => Math.hypot(m.clientX - (c2.r.left + c2.r.right) / 2, 3 * (y - (c2.r.top + c2.r.bottom) / 2));
      const c = cells.reduce((a, c2) => d(c2) < d(a) ? c2 : a);
      return { l: c.l, k: c.k };
    }
    const s = stock.getBoundingClientRect();
    return from && m.clientX >= s.left && m.clientX <= s.right && m.clientY >= s.top && m.clientY <= s.bottom ? null : void 0;
  };
  const preview = () => {
    const now = to === void 0 ? old : placed(old, e.id, from, to);
    stock.classList.toggle("over", to === null);
    hole.hidden = !to || !now;
    if (to) {
      const c = cell(to.l, to.k).r;
      Object.assign(hole.style, { left: c.left + "px", top: c.top - scrolled() + "px", width: c.width + "px", height: c.height + "px" });
    }
    const free = [];
    (now ?? old).forEach((l, n) => l.forEach((id, k) => {
      if (id != null && !(to && now && n === to.l && k === to.k)) free.push({ id, l: n, k });
    }));
    const take2 = (id, c) => {
      const at = free.map((p, i) => [p, i]).filter(([p]) => p.id === id).sort(([p], [q]) => Math.abs(p.l - c.l) * 100 + Math.abs(p.k - c.k) - Math.abs(q.l - c.l) * 100 - Math.abs(q.k - c.k))[0];
      return at ? free.splice(at[1], 1)[0] : null;
    };
    for (const c of cells) {
      const id = old[c.l][c.k];
      if (id == null) continue;
      if (from && c.l === from.l && c.k === from.k) {
        c.t.style.opacity = to === void 0 ? "" : "0";
        continue;
      }
      const p = take2(id, c), n = p && cell(p.l, p.k).r;
      c.t.style.transform = n ? `translate(${n.left - c.r.left}px, ${n.top - c.r.top}px)` : "";
    }
  };
  const move = (m) => {
    if (!ghost) {
      if (Math.hypot(m.clientX - x0, m.clientY - y0) < 8) return;
      ghost = tile.cloneNode(true);
      ghost.classList.add("ghost");
      ghost.style.width = r.width + "px";
      hole = el("div", "hole");
      hole.hidden = true;
      document.body.append(hole, ghost);
      document.body.classList.add("dragging");
    }
    ghost.style.left = m.clientX - (x0 - r.left) + "px";
    ghost.style.top = m.clientY - (y0 - r.top) + "px";
    const t = target(m);
    if (JSON.stringify(t) === JSON.stringify(to)) return;
    to = t;
    preview();
  };
  const end = (m) => {
    for (const [n, h] of [["pointermove", move], ["pointerup", end], ["pointercancel", end]]) document.removeEventListener(n, h);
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
    if (m.type === "pointerup" && to !== void 0) putPatch(b, e.id, from, to);
    else redraw();
  };
  for (const [n, h] of [["pointermove", move], ["pointerup", end], ["pointercancel", end]]) document.addEventListener(n, h);
}

// src/ui/operate/beat.js
var beatAt = null;
var beatUi = null;
function beatBar() {
  const box = $("beat"), panel = $("flybeat"), say = (m) => message({ beat: m });
  const button = (text, title, m) => {
    const b = el("button", "", text);
    b.title = title;
    b.onclick = () => say(m());
    return b;
  };
  const dots = el("span", "dots");
  for (let k = 0; k < 4; k++) dots.append(el("i"));
  const shown = el("button", "bpm", "–");
  shown.title = "tempo, sound input, attack and release";
  shown.onclick = () => {
    if (fly(panel, shown)) say({ look: true });
  };
  const tap = el("button", "", "TAP");
  tap.title = "tap along: sets the tempo (from 4 taps on it turns auto off)";
  tap.onpointerdown = (ev) => {
    ev.preventDefault();
    say({ tap: true });
  };
  box.replaceChildren(dots, shown, tap);
  const bpm = el("input");
  bpm.type = "number";
  bpm.min = 20;
  bpm.max = 400;
  bpm.step = "any";
  bpm.inputMode = "decimal";
  bpm.title = "the tempo, beats a minute (a typed one turns auto off)";
  bpm.onchange = () => {
    if (+bpm.value >= 20) say({ bpm: +bpm.value });
    bpm.blur();
  };
  const auto = button("auto", "the tempo follows the sound", () => ({ auto: !auto.classList.contains("on") }));
  const tempo = el("div", "tempo");
  tempo.append(bpm, button("÷2", "half the tempo", () => ({ scale: 0.5 })), button("×2", "twice the tempo", () => ({ scale: 2 })), button("1 = now", "now is the one (beat 1)", () => ({ resync: true })), auto);
  const levels = el("div", "levels");
  for (const n of ["bass", "mid", "high", "all"]) {
    const s = el("span");
    s.append(el("i"), el("b", "", n));
    levels.append(s);
  }
  const more = el("div", "listen");
  const input = el("select"), channels = el("select");
  input.onchange = () => say({ input: input.value, channels: "" });
  channels.onchange = () => say({ channels: channels.value });
  more.append("input", input, "channels", channels);
  const slider = (name, title, max) => {
    const r = el("input"), b = el("b");
    r.type = "range";
    r.min = 0;
    r.max = 1;
    r.step = 5e-3;
    r.title = title;
    const secs = () => Math.max(1e-3, max * r.value ** 3);
    r.oninput = () => {
      b.textContent = `${Math.round(secs() * 1e3)} ms`;
      say({ [name]: secs() });
    };
    more.append(name, r, b);
    return (v) => {
      if (document.activeElement !== r) {
        r.value = Math.cbrt(v / max);
        fillTrack(r);
      }
      b.textContent = `${Math.round(v * 1e3)} ms`;
    };
  };
  const attack = slider("attack", "how fast animated values go up", 1), release = slider("release", "how fast they go down again", 3);
  const err = el("div", "err"), says = el("div", "says");
  panel.replaceChildren(el("h4", "", "Tempo"), tempo, says, el("h4", "", "Sound"), levels, more, err);
  let offered = "";
  const pick = (sel, options, value) => {
    sel.replaceChildren(...options.map(([v, t]) => {
      const o = el("option", "", t);
      o.value = v;
      return o;
    }));
    sel.value = value;
  };
  beatUi = (b) => {
    shown.textContent = b.bpm == null ? "– bpm" : b.bpm.toFixed(1);
    const deaf = b.auto && b.input && (b.error || b.silent);
    shown.classList.toggle("deaf", !!deaf);
    shown.classList.toggle("hand", !b.auto);
    if (panel.hidden) return;
    if (document.activeElement !== bpm) bpm.value = b.bpm == null ? "" : b.bpm.toFixed(1);
    auto.classList.toggle("on", b.auto);
    [...levels.children].forEach((s, k) => {
      s.children[0].style.height = `${Math.round(b.levels[k] * 100)}%`;
    });
    attack(b.attack);
    release(b.release);
    err.textContent = b.error ?? (b.silent ? `“${b.input}” is silent: is something playing into it? macOS must also allow the terminal the microphone (System Settings › Privacy & Security › Microphone).` : "");
    says.textContent = !b.auto ? "set by hand (TAP or typed): “auto” follows the sound again" : !b.input ? "choose a sound input below, or TAP" : b.error || b.silent ? "no sound to follow" : b.bpm == null ? "listening: the first tempo takes about 4 seconds of music" : b.confidence < 0.15 ? "keeps the tempo: no clear beat right now" : `follows the sound (${Math.round(b.confidence * 100)} % sure)`;
    const key = JSON.stringify([b.devices, b.input, b.channels]);
    if (key === offered) return;
    offered = key;
    const known = b.devices.some((d) => d.name === b.input);
    pick(input, [["", "none"], ...b.devices.map((d) => [d.name, d.name]), ...b.input && !known ? [[b.input, b.input + " (not there)"]] : []], b.input);
    const n = b.devices.find((d) => d.name === b.input)?.channels ?? 0, ch = [["", "all"]];
    for (let k = 1; k <= n; k++) ch.push([`${k}`, `${k}`]);
    for (let k = 1; k < n; k += 2) ch.push([`${k}-${k + 1}`, `${k} + ${k + 1}`]);
    if (!ch.some(([v]) => v === b.channels)) ch.push([b.channels, b.channels]);
    pick(channels, ch, b.channels);
  };
  const tick = () => {
    const now = beatAt && beatAt.beat != null ? beatAt.beat + (performance.now() - beatAt.t) / 6e4 * beatAt.bpm : null;
    [...dots.children].forEach((d, k) => d.classList.toggle("lit", now != null && Math.floor((now % 4 + 4) % 4) === k && now - Math.floor(now) < 0.6));
    requestAnimationFrame(tick);
  };
  tick();
}
function renderBeat(b) {
  if (!b) return;
  if (!beatUi) beatBar();
  beatAt = { beat: b.beat, bpm: b.bpm, t: performance.now() };
  beatUi(b);
}

// src/ui/operate/master.js
var brightDrag = false;
var brightNow = 1;
var brightSent = 0;
var brightTimer = null;
var bright = fader(0, 1, 1, (v) => {
  brightNow = v;
  renderBrightness(v);
  clearTimeout(brightTimer);
  const push = () => {
    brightSent = Date.now();
    act("brightness", { value: brightNow });
  };
  const wait = 50 - (Date.now() - brightSent);
  if (wait <= 0) push();
  else brightTimer = setTimeout(push, wait);
}, (on) => {
  brightDrag = on;
});
$("master").append(bright, el("span", "fn"));
function renderBrightness(v) {
  const shown = brightDrag ? brightNow : v;
  if (!brightDrag) bright.show(v);
  $("brightval").textContent = `${Math.round(shown * 100)}%`;
  $("master").classList.toggle("low", shown < 0.995);
}
function renderController(c) {
  $("apc").hidden = !c?.device;
  if (c?.device) $("apcinfo").textContent = `· ${c.me} · bank ${c.bank}`;
}
function renderFaders(c) {
  const mark = (box, f, n) => {
    const hw = box.querySelector(".hw"), fn = box.querySelector(".fn");
    hw.hidden = f?.hw == null || f.caught;
    hw.style.setProperty("--hw", f?.hw ?? 0);
    fn.textContent = f ? `fader ${n}` : "";
    fn.classList.toggle("caught", !!f?.caught);
  };
  const on = c?.device && c.sel === selected;
  [...$("strip").querySelectorAll(".vert")].forEach((d, k) => mark(d, on && k < 8 ? c.faders[k] : null, k + 1));
  mark($("master"), c?.device ? c.faders[8] : null, 9);
}

// src/ui/operate/more.js
function renderKeys(b) {
  const box = $("keylayers");
  const ds = b.keys ?? [];
  if (box.children.length !== ds.length) {
    box.replaceChildren(...ds.map((_, k) => {
      const d = el("div", "keylayer");
      const bar = el("div", "bar");
      bar.append(el("div"));
      const rate = el("div", "rate");
      const dn = el("button", "", "−"), up = el("button", "", "+");
      dn.onclick = () => act("keyrate-", { key: k });
      up.onclick = () => act("keyrate+", { key: k });
      rate.append(dn, el("div", "val"), up);
      d.append(el("div", "title"), bar, rate);
      return d;
    }));
  }
  ds.forEach((k, n) => {
    const d = box.children[n];
    const st = k.level > 0 ? el("span", "state air", "ON AIR") : k.tie ? el("span", "state armed", "ARMED") : "";
    d.querySelector(".title").replaceChildren(`KEY ${n + 1} · `, el("b", "", k.src ? nameOf(k.src) : "no source"), st);
    d.querySelector(".bar > div").style.width = `${k.level * 100}%`;
    d.querySelector(".rate .val").textContent = `${k.rate.toFixed(2)} s`;
  });
}
function renderMore(s, b) {
  $("rate").textContent = $("autorate").textContent = `${b.rate.toFixed(2)} s`;
  [...$("automix").children].forEach((x) => x.classList.toggle("on", +x.dataset.beats === b.automix));
  $("reloadpgm").classList.toggle("on", s.reloadPgm);
  $("reloadpgm").hidden = !s.editor && !s.entries.some((e) => e.kind !== "cables");
  $("ontop").classList.toggle("on", s.onTop);
  $("ontop").hidden = !s.multiview;
  const log = $("log");
  const atEnd = log.scrollTop + log.clientHeight >= log.scrollHeight - 4;
  const text = s.log.join("\n");
  if (log.textContent !== text) {
    log.textContent = text;
    if (atEnd) log.scrollTop = log.scrollHeight;
  }
}
$("ratedn").onclick = () => act("rate-");
$("rateup").onclick = () => act("rate+");
$("reloadpgm").onclick = () => act("reloadpgm");
$("ontop").onclick = () => act("ontop");
for (const n of [0, 8, 16, 32, 64]) {
  const x = el("button", "", n ? `${n} beats` : "off");
  x.dataset.beats = n;
  x.onclick = () => act("automix", { value: n });
  $("automix").append(x);
}
$("output").onclick = () => act("output");
$("fullscreen").onclick = () => act("fullscreen");
$("rescan").onclick = () => act("rescan");
$("more").onclick = () => {
  if (state) renderHealth(state);
  fly($("flymore"), $("more"));
};

// src/ui/operate/awake.js
var awake = { lock: null, video: null };
async function stayAwake() {
  if (document.visibilityState === "hidden") return;
  if (navigator.wakeLock) {
    if (awake.lock && !awake.lock.released) return;
    try {
      awake.lock = await navigator.wakeLock.request("screen");
      return;
    } catch {
    }
  }
  if (!matchMedia("(pointer: coarse)").matches) return;
  if (!awake.video) {
    const v = awake.video = document.createElement("video");
    v.setAttribute("playsinline", "");
    v.loop = true;
    v.disableRemotePlayback = true;
    v.style.cssText = "position:fixed;left:0;bottom:0;width:1px;height:1px;opacity:.01;pointer-events:none";
    v.src = "data:video/mp4;base64,AAAAIGZ0eXBpc29tAAACAGlzb21pc28yYXZjMW1wNDEAAAjBbW9vdgAAAGxtdmhkAAAAAAAAAAAAAAAAAAAfQAACcQAAAQAAAQAAAAAAAAAAAAAAAAEAAAAAAAAAAAAAAAAAAAABAAAAAAAAAAAAAAAAAABAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAwAAAtN0cmFrAAAAXHRraGQAAAADAAAAAAAAAAAAAAABAAAAAAACcQAAAAAAAAAAAAAAAAAAAAAAAAEAAAAAAAAAAAAAAAAAAAABAAAAAAAAAAAAAAAAAABAAAAAAEAAAABAAAAAAAAkZWR0cwAAABxlbHN0AAAAAAAAAAEAAnEAAAAAAAABAAAAAAJLbWRpYQAAACBtZGhkAAAAAAAAAAAAAAAAAABAAAAFAABVxAAAAAAALWhkbHIAAAAAAAAAAHZpZGUAAAAAAAAAAAAAAABWaWRlb0hhbmRsZXIAAAAB9m1pbmYAAAAUdm1oZAAAAAEAAAAAAAAAAAAAACRkaW5mAAAAHGRyZWYAAAAAAAAAAQAAAAx1cmwgAAAAAQAAAbZzdGJsAAAAunN0c2QAAAAAAAAAAQAAAKphdmMxAAAAAAAAAAEAAAAAAAAAAAAAAAAAAAAAAEAAQABIAAAASAAAAAAAAAABFExhdmM2My4xLjEwMSBsaWJ4MjY0AAAAAAAAAAAAAAAAGP//AAAAMGF2Y0MBQsAK/+EAF2dCwArZBCbARAAAAwAEAAADAAg8SJkgAQAGaMuAZSyAAAAAEHBhc3AAAAABAAAAAQAAABRidHJ0AAAAAAAAAVIAAAAAAAAAGHN0dHMAAAAAAAAAAQAAABQAAEAAAAAAFHN0c3MAAAAAAAAAAQAAAAEAAAAoc3RzYwAAAAAAAAACAAAAAQAAAAoAAAABAAAAAgAAAAEAAAABAAAAZHN0c3oAAAAAAAAAAAAAABQAAAKPAAAACgAAAAsAAAAKAAAACgAAAAoAAAAKAAAACgAAAAoAAAAKAAAACgAAAAoAAAAKAAAACgAAAAoAAAAKAAAACgAAAAoAAAAKAAAACgAAADxzdGNvAAAAAAAAAAsAAAo8AAANKgAADVAAAA16AAANpAAADc4AAA34AAAOHgAADkgAAA5yAAAOnAAABRl0cmFrAAAAXHRraGQAAAADAAAAAAAAAAAAAAACAAAAAAACcQAAAAAAAAAAAAAAAAEBAAAAAAEAAAAAAAAAAAAAAAAAAAABAAAAAAAAAAAAAAAAAABAAAAAAAAAAAAAAAAAAAAkZWR0cwAAABxlbHN0AAAAAAAAAAEAAnEAAAAEAAABAAAAAASRbWRpYQAAACBtZGhkAAAAAAAAAAAAAAAAAAAfQAACdQBVxAAAAAAALWhkbHIAAAAAAAAAAHNvdW4AAAAAAAAAAAAAAABTb3VuZEhhbmRsZXIAAAAEPG1pbmYAAAAQc21oZAAAAAAAAAAAAAAAJGRpbmYAAAAcZHJlZgAAAAAAAAABAAAADHVybCAAAAABAAAEAHN0YmwAAAB+c3RzZAAAAAAAAAABAAAAbm1wNGEAAAAAAAAAAQAAAAAAAAAAAAEAEAAAAAAfQAAAAAAANmVzZHMAAAAAA4CAgCUAAgAEgICAF0AVAAAAAAAfQAAAAQEFgICABRWIVuUABoCAgAECAAAAFGJ0cnQAAAAAAAAfQAAAAQEAAAAgc3R0cwAAAAAAAAACAAAAnQAABAAAAAABAAABAAAAAFhzdHNjAAAAAAAAAAYAAAABAAAATwAAAAEAAAACAAAAAQAAAAEAAAADAAAABwAAAAEAAAAEAAAACAAAAAEAAAAIAAAABwAAAAEAAAAJAAAACAAAAAEAAAKMc3RzegAAAAAAAAAAAAAAngAAABMAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAABAAAAAQAAAAEAAAAQHN0Y28AAAAAAAAADAAACPEAAA0mAAANNAAADVoAAA2EAAANrgAADdgAAA4CAAAOKAAADlIAAA58AAAOpgAAABpzZ3BkAQAAAHJvbGwAAAACAAAAAf//AAAAHHNiZ3AAAAAAcm9sbAAAAAEAAACeAAAAAQAAAGF1ZHRhAAAAWW1ldGEAAAAAAAAAIWhkbHIAAAAAAAAAAG1kaXJhcHBsAAAAAAAAAAAAAAAALGlsc3QAAAAkqXRvbwAAABxkYXRhAAAAAQAAAABMYXZmNjMuMS4xMDEAAAAIZnJlZQAABd1tZGF03ABMYXZjNjMuMS4xMDEAAjBADgEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwAAAnAGBf//bNxF6b3m2Ui3lizYINkj7u94MjY0IC0gY29yZSAxNjUgcjMyMjIgYjM1NjA1YSAtIEguMjY0L01QRUctNCBBVkMgY29kZWMgLSBDb3B5bGVmdCAyMDAzLTIwMjUgLSBodHRwOi8vd3d3LnZpZGVvbGFuLm9yZy94MjY0Lmh0bWwgLSBvcHRpb25zOiBjYWJhYz0wIHJlZj0zIGRlYmxvY2s9MTowOjAgYW5hbHlzZT0weDE6MHgxMTEgbWU9aGV4IHN1Ym1lPTcgcHN5PTEgcHN5X3JkPTEuMDA6MC4wMCBtaXhlZF9yZWY9MSBtZV9yYW5nZT0xNiBjaHJvbWFfbWU9MSB0cmVsbGlzPTEgOHg4ZGN0PTAgY3FtPTAgZGVhZHpvbmU9MjEsMTEgZmFzdF9wc2tpcD0xIGNocm9tYV9xcF9vZmZzZXQ9LTIgdGhyZWFkcz0yIGxvb2thaGVhZF90aHJlYWRzPTEgc2xpY2VkX3RocmVhZHM9MCBucj0wIGRlY2ltYXRlPTEgaW50ZXJsYWNlZD0wIGJsdXJheV9jb21wYXQ9MCBjb25zdHJhaW5lZF9pbnRyYT0wIGJmcmFtZXM9MCB3ZWlnaHRwPTAga2V5aW50PTI1MCBrZXlpbnRfbWluPTEgc2NlbmVjdXQ9NDAgaW50cmFfcmVmcmVzaD0wIHJjX2xvb2thaGVhZD00MCByYz1jcmYgbWJ0cmVlPTEgY3JmPTUxLjAgcWNvbXA9MC42MCBxcG1pbj0wIHFwbWF4PTY5IHFwc3RlcD00IGlwX3JhdGlvPTEuNDAgYXE9MToxLjAwAIAAAAAXZYiEBfyYoAAhfycnJ1111111111114AAAAAGQZo4C/hGAAAAB0GaVAL+EYAAAAAGQZpgF/CMAAAABkGagBfwjAAAAAZBmqAX8IwAAAAGQZrAF/CMAAAABkGa4BfwjAAAAAZBmwAX8IwAAAAGQZsgF/CMARggBwAAAAZBm0AX8IwBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHAAAABkGbYBfwjAEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHAAAABkGbgBfwjAEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHAAAABkGboBfwjAEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHAAAABkGbwBfwjAEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcBGCAHAAAABkGb4BfwjAEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcAAAAGQZoAF/CMARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcAAAAGQZogF/CMARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcAAAAGQZpAFvCMARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAcAAAAGQZpgFfCMARggBwEYIAcBGCAHARggBwEYIAcBGCAHARggBwEYIAc=";
    document.body.append(v);
  }
  if (awake.video.paused) awake.video.play().catch(() => {
  });
}
document.addEventListener("pointerup", stayAwake);
document.addEventListener("visibilitychange", stayAwake);

// src/ui/operate/main.js
function render(s) {
  syncSel(s);
  settleLayout(s);
  renderMes(s);
  const b = s.mes[s.active];
  if (!b) return;
  $("editall").hidden = !s.editor;
  const key = [
    s.active,
    arranging,
    arranging ? selected : "",
    bankOf(b),
    layoutText(layout()),
    (b.keys ?? []).length,
    JSON.stringify(s.groups),
    s.entries.map((e) => e.id + (e.thumb ?? "") + (e.note ?? "") + e.restart).join("|")
  ].join("#");
  $("arrange").hidden = !arranging;
  $("deck").hidden = $("desk").hidden = arranging;
  if (needsBuild(key) && !drag && !document.activeElement?.classList?.contains("bname")) {
    builtFor(key);
    if (arranging) buildArrange(b);
    else {
      buildGrid(b);
      $("hint").textContent = "";
    }
  }
  const mixing = b.mix !== null && b.mix !== void 0;
  tally(s, b);
  renderKeys(b);
  renderBeat(s.beat);
  renderStrip(s);
  $("arrangebtn").classList.toggle("on", arranging);
  $("auto").classList.toggle("lit", mixing);
  $("autobar").style.width = mixing ? `${b.mix * 100}%` : "0";
  renderBrightness(b.brightness ?? 1);
  renderController(s.controller);
  renderFaders(s.controller);
  renderMore(s, b);
}
$("cut").onclick = () => act("cut");
$("auto").onclick = () => act("auto");
document.addEventListener("focusout", () => scrollTo(0, 0));
$("arrangebtn").onclick = () => {
  toggleArrange();
  closeFly();
  if (state) render(state);
};
document.addEventListener("keydown", (ev) => {
  if (!state || ["INPUT", "SELECT"].includes(ev.target.tagName)) return;
  if (ev.key === "Escape" && flyFor) return closeFly();
  if (ev.key === "Escape" && selected) return select(null);
  if (ev.key === "PageDown" || ev.key === "PageUp") {
    ev.preventDefault();
    return showBank(bankOf(state.mes[state.active]) + (ev.key === "PageDown" ? 1 : -1));
  }
  const k = ev.key;
  const map = { " ": "auto", c: "cut", "+": "rate+", "=": "rate+", "-": "rate-", d: "automix", s: "rescan", o: "output", f: "fullscreen" };
  if (k === "Tab") {
    ev.preventDefault();
    const n = (state.active + 1) % state.mes.length;
    act("me", { me: n });
    return;
  }
  if (/^[1-9]$/.test(k)) {
    const i = sceneOrder[+k - 1];
    if (i !== void 0) act(ev.ctrlKey || ev.metaKey ? "program" : "cue", { id: state.entries[i].id });
    ev.preventDefault();
    return;
  }
  const a = map[k.toLowerCase()];
  if (a && !ev.ctrlKey && !ev.metaKey) {
    ev.preventDefault();
    act(a);
  }
});
if (location.search.includes("pin=")) history.replaceState(null, "", "/");
start(render);
