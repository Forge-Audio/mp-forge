// Comments left on a spot or an area of a plugin's screen, or of the drawing of the MPC Sample, shown as pins.
//
// A pin sits where its comment points, on the page it belongs to, at the corner of the area it is about when
// it is about one. Pointing at a pin opens its bubble: who wrote it, what it says, and what to do with it.
// The COMMENT tool lets the next click on the screen leave a new one on that spot, and the next drag leave
// one on the area dragged over.
//
// The pins are a layer inside the page or the drawing, measured the way the page is, so they stay put however
// big it is shown. The page is drawn afresh often, and the layer is laid over it again each time. The layer
// lets clicks through to the controls under it, except on a pin, and while a comment is being placed.

(function () {
  "use strict";

  const { ask } = window.backend;
  const { element } = window.helpers;
  const { asked, button } = window.sheets;

  const PAGE = { width: 1280, height: 628 };
  const DRAWING = { width: 1000, height: 1000 };
  const LONGEST_COMMENT = 600;
  const LONGEST_NAME = 32;
  const BUBBLE_STAYS_FOR = 250;
  const BUBBLE_STANDS_OFF = 6;
  const KEPT_FROM_THE_EDGE = 8;
  // A press that moves less than this many pixels before it is let go is a click on a single spot.
  const SHORTEST_DRAG = 6;
  const MOST_NAMES_SAID = 5;
  const WHERE_PINS_GO = { screen: ".mpc-stage", drawing: ".sample-body" };

  let surfaces = null;
  // What is shown now: the plugin's name and comments, the page of its screen that is up, and whether it is
  // shown on the drawing of the MPC Sample.
  let shown = null;
  let listeners = null;
  let isPlacing = false;
  let bubble = null;
  let bubbleCloses = null;
  // The press being dragged over the view, with the box that shows the area it has covered so far.
  let drag = null;
  // The area a comment is being written about, shown until its words are kept or given up.
  let areaBeingWrittenAbout = null;

  function isOnThisView(comment) {
    return shown.onTheDrawing ? Boolean(comment.on.drawing) : comment.on.page === shown.pageName;
  }

  function boundsOfTheView() {
    return shown.onTheDrawing ? DRAWING : PAGE;
  }

  function whereThePinsGo() {
    return shown.onTheDrawing ? surfaces.drawing.querySelector(WHERE_PINS_GO.drawing) : surfaces.screen.querySelector(WHERE_PINS_GO.screen);
  }

  function whenWritten(comment) {
    return comment.at ? new Date(comment.at * 1000).toLocaleDateString() : "";
  }

  function isAnArea(place) {
    return Boolean(place.width || place.height);
  }

  function aSpotAsSaid({ on, about }) {
    const named = about ? `"${about}"` : "the spot";
    return on.drawing ? `${named} on the MPC Sample` : `${named} at ${on.x}, ${on.y} on the ${on.page} page`;
  }

  function anAreaAsSaid({ on, about }) {
    if (on.drawing) return about ? `the area of the MPC Sample with ${about}` : "an area of the MPC Sample";
    const holding = about ? ` (${about})` : "";
    return `the area from ${on.x}, ${on.y} to ${on.x + on.width}, ${on.y + on.height} on the ${on.page} page${holding}`;
  }

  // The request the AI is handed for a comment: what it is about, where, and what it says.
  function asARequest(comment) {
    const where = isAnArea(comment.on) ? anAreaAsSaid(comment) : aSpotAsSaid(comment);
    return `About ${where}: ${comment.text}`;
  }

  // Puts a box over a place of the view, measured the way the view is.
  function putOver(box, place) {
    const bounds = boundsOfTheView();
    const share = (length, whole) => `${(length / whole) * 100}%`;
    box.style.left = share(place.x, bounds.width);
    box.style.top = share(place.y, bounds.height);
    box.style.width = share(place.width || 0, bounds.width);
    box.style.height = share(place.height || 0, bounds.height);
  }

  // Makes the area of the comment pointed at stand out from the others. None does for no comment.
  function pointAtTheAreaOf(comment) {
    document.querySelectorAll(".comment-area").forEach((area) => area.classList.toggle("is-pointed-at", Boolean(comment) && area.dataset.comment === comment.id));
  }

  function closeBubble() {
    clearTimeout(bubbleCloses);
    if (bubble) bubble.remove();
    bubble = null;
    pointAtTheAreaOf(null);
  }

  function closeBubbleSoon() {
    clearTimeout(bubbleCloses);
    bubbleCloses = setTimeout(closeBubble, BUBBLE_STAYS_FOR);
  }

  function keepBubbleOpen() {
    clearTimeout(bubbleCloses);
  }

  async function changeComments(command, details) {
    const pluginName = shown.pluginName;
    closeBubble();
    try {
      listeners.onChanged(pluginName, await ask(command, { name: pluginName, ...details }));
    } catch (problem) {
      listeners.onProblem(pluginName, problem);
    }
  }

  function choicesFor(comment) {
    const done = button("item-button small-button", comment.done ? "NOT DONE" : "DONE");
    const remove = button("item-button small-button", "DELETE");
    const hand = button("item-button small-button done", "ASK MP FORGE TO DO IT");
    done.addEventListener("click", () => changeComments("mark_comment", { id: comment.id, done: !comment.done }));
    remove.addEventListener("click", () => changeComments("delete_comment", { id: comment.id }));
    hand.addEventListener("click", () => {
      const pluginName = shown.pluginName;
      closeBubble();
      listeners.onAskedOfTheAi(pluginName, asARequest(comment));
    });
    const choices = element("div", "comment-choices");
    choices.append(done, remove, hand);
    return choices;
  }

  // Where the bubble may go, the likeliest first. Beside its pin covers what is right of the pin, which for
  // an area is the area itself, so there it goes above the pin or left of it when it fits.
  function placesForTheBubble(pin, comment) {
    const at = pin.getBoundingClientRect();
    const beside = { left: at.right + BUBBLE_STANDS_OFF, top: at.top };
    const above = { left: at.left, top: at.top - bubble.offsetHeight - BUBBLE_STANDS_OFF };
    const toTheLeft = { left: at.left - bubble.offsetWidth - BUBBLE_STANDS_OFF, top: at.top };
    return isAnArea(comment.on) ? [above, toTheLeft, beside] : [beside];
  }

  function roomForTheBubble() {
    return { across: window.innerWidth - bubble.offsetWidth - KEPT_FROM_THE_EDGE, down: window.innerHeight - bubble.offsetHeight - KEPT_FROM_THE_EDGE };
  }

  // The bubble is put by its pin and kept inside the window, above everything else.
  function placeBy(pin, comment) {
    const room = roomForTheBubble();
    const fits = (place) => place.left >= KEPT_FROM_THE_EDGE && place.top >= KEPT_FROM_THE_EDGE && place.left <= room.across && place.top <= room.down;
    const places = placesForTheBubble(pin, comment);
    const place = places.find(fits) || places[places.length - 1];
    bubble.style.left = `${Math.max(KEPT_FROM_THE_EDGE, Math.min(place.left, room.across))}px`;
    bubble.style.top = `${Math.max(KEPT_FROM_THE_EDGE, Math.min(place.top, room.down))}px`;
  }

  function openBubble(comment, pin) {
    closeBubble();
    bubble = element("div", "comment-bubble");
    const who = [comment.by, whenWritten(comment), comment.about ? `about ${comment.about}` : ""].filter(Boolean).join(" · ");
    bubble.append(element("div", "soft small", who), element("div", "comment-words", comment.text), choicesFor(comment));
    bubble.addEventListener("pointerenter", keepBubbleOpen);
    bubble.addEventListener("pointerleave", closeBubbleSoon);
    document.body.append(bubble);
    placeBy(pin, comment);
    pointAtTheAreaOf(comment);
  }

  function areaFor(comment) {
    const area = element("div", `comment-area ${comment.done ? "is-done" : ""}`);
    area.dataset.comment = comment.id;
    putOver(area, comment.on);
    return area;
  }

  function pinFor(comment, number) {
    const bounds = boundsOfTheView();
    const pin = button(`comment-pin ${comment.done ? "is-done" : ""}`, String(number));
    pin.style.left = `${(comment.on.x / bounds.width) * 100}%`;
    pin.style.top = `${(comment.on.y / bounds.height) * 100}%`;
    pin.setAttribute("aria-label", `Comment ${number}${comment.by ? ` by ${comment.by}` : ""}: ${comment.text}`);
    ["pointerenter", "focus", "click"].forEach((heard) => pin.addEventListener(heard, () => openBubble(comment, pin)));
    ["pointerleave", "blur"].forEach((heard) => pin.addEventListener(heard, closeBubbleSoon));
    return pin;
  }

  // Where the pointer is on the view, measured the way the view is.
  function placeOf(layer, pointer) {
    const box = layer.getBoundingClientRect();
    const bounds = boundsOfTheView();
    const along = (pressed, start, length, most) => Math.max(0, Math.min(most, Math.round(((pressed - start) / length) * most)));
    return { x: along(pointer.clientX, box.left, box.width, bounds.width), y: along(pointer.clientY, box.top, box.height, bounds.height) };
  }

  // The area between two corners, whichever way it was dragged.
  function areaBetween(one, other) {
    return { x: Math.min(one.x, other.x), y: Math.min(one.y, other.y), width: Math.abs(one.x - other.x), height: Math.abs(one.y - other.y) };
  }

  function wasDragged({ from, to }) {
    return Math.hypot(to.clientX - from.clientX, to.clientY - from.clientY) >= SHORTEST_DRAG;
  }

  // What a press chose: the area it was dragged over, or the single spot it went down on.
  function chosenBy(layer, press) {
    const wentDownAt = placeOf(layer, press.from);
    return wasDragged(press) ? areaBetween(wentDownAt, placeOf(layer, press.to)) : wentDownAt;
  }

  function touch(one, other) {
    const reachOf = (place) => ({ right: place.x + (place.width || 0), bottom: place.y + (place.height || 0) });
    const [ends, otherEnds] = [reachOf(one), reachOf(other)];
    return one.x <= otherEnds.right && other.x <= ends.right && one.y <= otherEnds.bottom && other.y <= ends.bottom;
  }

  // A few names said as words: "Time", "Time and Mix", "Time, Mix and Output", and past the fifth "and 2 more".
  function saidTogether(names) {
    const told = [...new Set(names.filter(Boolean))];
    const first = told.slice(0, MOST_NAMES_SAID);
    if (told.length > first.length) return `${first.join(", ")} and ${told.length - first.length} more`;
    return first.length > 1 ? `${first.slice(0, -1).join(", ")} and ${first[first.length - 1]}` : first.join("");
  }

  function isAPartOfTheDevice(under) {
    return under.classList.contains("sample-part");
  }

  function placeOfAPart(layer, part) {
    const box = part.getBoundingClientRect();
    return areaBetween(placeOf(layer, { clientX: box.left, clientY: box.top }), placeOf(layer, { clientX: box.right, clientY: box.bottom }));
  }

  // The parts of the drawn device a comment is about: every part its area touches, or the one on top where
  // the single spot was pressed.
  function partsUnder(layer, on, pressed) {
    if (!isAnArea(on)) return document.elementsFromPoint(pressed.clientX, pressed.clientY).filter(isAPartOfTheDevice).slice(0, 1);
    return [...surfaces.drawing.querySelectorAll(".sample-part")].filter((part) => touch(on, placeOfAPart(layer, part)));
  }

  function controlsUnder(on) {
    const touched = shown.itemsOnThePage.filter((item) => item.area && touch(on, item.area));
    return isAnArea(on) ? touched : touched.slice(0, 1);
  }

  // What a comment is about, for it to say: the controls on the page, or the parts of the drawn device.
  function whatIsUnder(layer, on, pressed) {
    if (!shown.onTheDrawing) return saidTogether(controlsUnder(on).map((item) => item.shownName || item.name));
    return saidTogether(partsUnder(layer, on, pressed).map((part) => (part.getAttribute("aria-label") || "").split(".")[0]));
  }

  // Asks for the comment's words, and once for the name they go under when the musician has given none yet.
  function askForWords(on, about) {
    const words = element("textarea", "item-input comment-box");
    words.maxLength = LONGEST_COMMENT;
    words.rows = 4;
    words.setAttribute("aria-label", "Your comment");
    const name = element("input", "item-input");
    name.type = "text";
    name.maxLength = LONGEST_NAME;
    name.placeholder = "Your name or brand";
    name.setAttribute("aria-label", "Your name, shown on your comments");
    const known = listeners.who.name();
    const asksWho = known ? [] : [element("div", "field-label", "Your name, shown on your comments"), name];
    const holds = [element("div", "soft small", about ? `About ${about}.` : `About this ${isAnArea(on) ? "area" : "spot"}.`), words, ...asksWho, element("div", "soft small", "It travels with the plugin when you export it.")];
    let keep = null;
    const whenMade = (confirm) => {
      keep = confirm;
      keep.disabled = true;
    };
    words.addEventListener("input", () => { keep.disabled = !words.value.trim(); });
    return asked(surfaces.sheet, { title: "COMMENT", confirmWords: "KEEP IT", holds, focusOn: words, onMade: whenMade }, () => ({ text: words.value.trim(), by: known || name.value.trim() }));
  }

  // Asks for the words while the area they are about stays shown.
  async function askForWordsAbout(on, about) {
    areaBeingWrittenAbout = isAnArea(on) ? on : null;
    stopPlacing();
    const written = await askForWords(on, about);
    areaBeingWrittenAbout = null;
    layPins();
    return written;
  }

  async function leaveACommentOn(layer, press) {
    const pluginName = shown.pluginName;
    const chosen = chosenBy(layer, press);
    const on = shown.onTheDrawing ? { drawing: true, ...chosen } : { page: shown.pageName, ...chosen };
    const about = whatIsUnder(layer, on, press.from);
    const written = await askForWordsAbout(on, about);
    if (!written || !written.text) return;
    if (written.by) listeners.who.keep(written.by);
    try {
      listeners.onChanged(pluginName, await ask("add_comment", { name: pluginName, comment: { ...written, on, about } }));
    } catch (problem) {
      listeners.onProblem(pluginName, problem);
    }
  }

  function boxOfTheAreaBeing(state, place) {
    const box = element("div", `comment-area ${state}`);
    putOver(box, place);
    return box;
  }

  function startDragging(layer, pressed) {
    if (!isPlacing || pressed.target !== layer) return;
    pressed.preventDefault();
    layer.setPointerCapture(pressed.pointerId);
    drag = { from: pressed, box: boxOfTheAreaBeing("is-being-drawn", placeOf(layer, pressed)) };
    layer.append(drag.box);
  }

  function stretchTheBox(layer, moved) {
    if (drag) putOver(drag.box, areaBetween(placeOf(layer, drag.from), placeOf(layer, moved)));
  }

  function stopDragging(layer, letGo) {
    if (!drag) return;
    const press = { from: drag.from, to: letGo };
    drag = null;
    leaveACommentOn(layer, press);
  }

  // While the COMMENT tool is on, a press on the layer leaves a comment where it is let go: on the spot, or
  // on the area it was dragged over.
  function followPressesOn(layer) {
    layer.addEventListener("pointerdown", (pressed) => startDragging(layer, pressed));
    layer.addEventListener("pointermove", (moved) => stretchTheBox(layer, moved));
    layer.addEventListener("pointerup", (letGo) => stopDragging(layer, letGo));
    layer.addEventListener("pointercancel", layPins);
  }

  // Lays the areas and the pins over the page or the drawing as it is drawn now. The areas go under the pins.
  function layPins() {
    drag = null;
    document.querySelectorAll(".comment-pins").forEach((layer) => layer.remove());
    const under = shown && whereThePinsGo();
    if (!under) return;
    const layer = element("div", `comment-pins ${isPlacing ? "is-placing" : ""}`);
    const onThisView = shown.comments.filter(isOnThisView);
    const beingWrittenAbout = areaBeingWrittenAbout ? [boxOfTheAreaBeing("is-being-written-about", areaBeingWrittenAbout)] : [];
    layer.append(...onThisView.filter((comment) => isAnArea(comment.on)).map(areaFor), ...beingWrittenAbout, ...onThisView.map((comment) => pinFor(comment, shown.comments.indexOf(comment) + 1)));
    followPressesOn(layer);
    under.append(layer);
  }

  function stopPlacing() {
    isPlacing = false;
    listeners.onPlacing(false);
    layPins();
  }

  // Switches the COMMENT tool: while it is on, the next click or drag on the screen leaves a comment there.
  function togglePlacing() {
    isPlacing = !isPlacing && Boolean(shown);
    listeners.onPlacing(isPlacing);
    layPins();
  }

  // Shows the comments of what is open. `view` says the plugin's name, its comments, the page that is up with
  // what sits on it, and whether it is shown on the drawing. Nothing is shown for nothing.
  function show(view) {
    closeBubble();
    if (!view || !shown || shown.pluginName !== view.pluginName) isPlacing = false;
    shown = view;
    listeners.onPlacing(isPlacing);
    layPins();
  }

  // `given.screen` and `given.drawing` are where the page and the drawn device are put, and `given.sheet` where
  // a question is asked. `heard` is told what changed: the comments, a problem, a request for the AI, and
  // whether the tool is on. `heard.who` gives and keeps the name comments go under.
  function start(given, heard) {
    surfaces = given;
    listeners = heard;
    [surfaces.screen, surfaces.drawing].forEach((drawnIn) => new MutationObserver(layPins).observe(drawnIn, { childList: true }));
    document.addEventListener("keydown", (pressed) => {
      if (pressed.key !== "Escape") return;
      closeBubble();
      if (isPlacing) stopPlacing();
    });
  }

  window.comments = { start, show, togglePlacing };
})();
