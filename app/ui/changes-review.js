// A copy of a plugin that came back from somebody, told part by part, with the parts to take ticked.
//
// A plugin goes out as a file and comes back changed. MP Forge sets the copy beside the musician's own and
// tells what differs in the few parts that can be taken one without the other. Where it remembers the file
// both started from, each part says who changed it. The musician ticks the parts they want. Nothing is taken
// here: the sheet only answers with what was ticked.

(function () {
  "use strict";

  const { ask } = window.backend;
  const { element } = window.helpers;
  const { asked, button } = window.sheets;

  const REVIEW = "review";
  const AS_A_NEW_PLUGIN = "new";
  const THEM = "them";
  const TITLES = { "how-it-works": "HOW IT WORKS", look: "THE LOOK YOU ARRANGED", sounds: "SOUND FILES", words: "WORDS", "name-card": "NAME CARD", comments: "COMMENTS" };
  const TITLE_OF_AN_APPS_WORKINGS = "THE APP";
  const WHAT_A_PART_HOLDS = {
    "how-it-works": "The code, the controls and pages, the drawn pictures, the six knobs, and whether it goes online.",
    look: "Where things sit, the colours and the artwork.",
    sounds: "A sound file is added or replaced, never taken away. The ones replaced can be put back.",
    words: "The README and the guide.",
    "name-card": "Version, category, description, author, address and licence.",
    comments: "Comments they left on a spot. Taking them adds theirs to yours.",
  };
  const WHO_CHANGED_IT = {
    them: "Only they changed this.",
    you: "Only you changed this. It stays yours unless you tick it.",
    both: "You both changed this. Taking it puts theirs in place of yours.",
    notKnown: "MP Forge does not know which of you changed this.",
  };
  const HOW_IT_DIFFERS = { new: "new in theirs", gone: "not in theirs", changed: "differs" };
  const HOW_A_COMMENT_DIFFERS = "";
  const HALVES_OF_THE_MANIFEST = { "plugin.json: name card": "What the plugin says of itself", "plugin.json: channels": "Sound channels in and out" };
  const NOTHING_DIFFERS = "Nothing differs. Their copy and yours are alike in everything that can be taken.";
  const WHAT_TAKING_DOES = "MP Forge keeps a version first, takes what you tick, then runs the safety check.";
  const MARKS = { added: "+ ", gone: "- ", stayed: "  " };

  function titleOf(part, isSampleApp) {
    return isSampleApp && part === "how-it-works" ? TITLE_OF_AN_APPS_WORKINGS : TITLES[part];
  }

  // The plugins a copy can be reviewed against, to pick one from. Most copies have only the one.
  function pickerOf(pluginNames) {
    const picker = element("select", "item-input");
    picker.setAttribute("aria-label", "Review it against");
    pluginNames.forEach((pluginName) => picker.append(element("option", "", pluginName)));
    return picker;
  }

  // Asks what to do with a file that is a copy of plugins the musician has, the likeliest first: review it
  // against one of them, bring it in as a plugin of its own, or nothing. Answers with what is `wanted` and
  // the plugin to review it `against`.
  function askWhatToDoWith(sheet, copiesOf) {
    const [likeliest] = copiesOf;
    const picker = pickerOf(copiesOf);
    const whichOne = copiesOf.length > 1 ? [element("div", "field-label", "Review it against"), picker] : [];
    const holds = [
      element("div", "", `This is a copy of ${likeliest}, which you already have.`),
      element("div", "soft small", "Review what changed in it and take the parts you want. Or bring it in as a plugin of its own."),
      ...whichOne,
    ];
    const asANewPlugin = { words: "BRING IN AS A NEW PLUGIN", answerOf: () => ({ wanted: AS_A_NEW_PLUGIN }) };
    return asked(sheet, { title: `A COPY OF ${likeliest.toUpperCase()}`, confirmWords: "REVIEW THE CHANGES", alsoOffers: [asANewPlugin], holds, wide: true }, () => ({ wanted: REVIEW, against: picker.value }));
  }

  function linesWord(thing) {
    if (!thing.canBeRead) return "";
    const counted = [thing.linesAdded ? `${thing.linesAdded} more` : "", thing.linesGone ? `${thing.linesGone} fewer` : ""].filter(Boolean).join(", ");
    return counted ? ` (${counted} lines)` : "";
  }

  function lineShown(stretch) {
    if (stretch.leftOut) return element("div", "changed-line left-out", `… ${stretch.leftOut} lines alike …`);
    return element("div", `changed-line ${stretch.fared}`, `${MARKS[stretch.fared]}${stretch.text}`);
  }

  // The button that shows a file's changed lines under its row, and hides them again.
  function linesOpener(file, thing, row) {
    const opener = button("item-button small-button", "SEE THE LINES");
    const lines = element("div", "changed-lines");
    lines.hidden = true;
    opener.addEventListener("click", async () => {
      lines.hidden = !lines.hidden;
      opener.textContent = lines.hidden ? "SEE THE LINES" : "HIDE THE LINES";
      if (lines.hidden || lines.childElementCount) return;
      const shown = await ask("changed_lines", { name: file.pluginName, from: file.from, thing }).catch((problem) => [{ fared: "stayed", text: String(problem) }]);
      lines.replaceChildren(...shown.map(lineShown));
    });
    row.append(opener);
    return lines;
  }

  function thingShown(file, thing) {
    const row = element("div", "changed-thing");
    row.append(element("span", "", HALVES_OF_THE_MANIFEST[thing.thing] || thing.thing), element("span", "soft small", ` ${file.isOfComments ? HOW_A_COMMENT_DIFFERS : HOW_IT_DIFFERS[thing.how]}${linesWord(thing)}`));
    const isReadBesideMine = thing.canBeRead && (thing.linesAdded || thing.linesGone);
    return isReadBesideMine ? [row, linesOpener(file, thing.thing, row)] : [row];
  }

  // One part: a box to tick, what it is, who changed it and every thing of it that differs.
  function partShown(file, changed, isSampleApp, onTicked) {
    const tick = element("input", "");
    tick.type = "checkbox";
    tick.checked = changed.changedBy === THEM;
    tick.addEventListener("change", onTicked);
    const heading = element("label", "changed-part-heading");
    heading.append(tick, element("span", "field-label", titleOf(changed.part, isSampleApp)));
    const shown = element("div", "changed-part");
    const online = changed.goesOnlineAt.length ? [element("div", "sheet-problem", `Their copy brings sound in from: ${changed.goesOnlineAt.join(", ")}`)] : [];
    const partOfTheFile = { ...file, isOfComments: changed.part === "comments" };
    shown.append(heading, element("div", "soft small", WHAT_A_PART_HOLDS[changed.part]), element("div", "small", WHO_CHANGED_IT[changed.changedBy]), ...online, ...changed.things.flatMap((thing) => thingShown(partOfTheFile, thing)));
    return { shown, isTicked: () => tick.checked, part: changed.part };
  }

  function tellNothingDiffers(sheet, pluginName) {
    return asked(sheet, { title: `CHANGES TO ${pluginName.toUpperCase()}`, confirmWords: "OK", holds: [element("div", "", NOTHING_DIFFERS)] }, () => []);
  }

  // Shows what differs in the copy at `from` and answers with the parts the musician ticked, by their words.
  // Nothing when they decided against it, and none when nothing differs.
  async function chooseParts(sheet, pluginName, from) {
    const review = await ask("changes_brought_back", { name: pluginName, from });
    if (!review.parts.length) return tellNothingDiffers(sheet, pluginName);
    let take = null;
    const file = { pluginName, from };
    const parts = review.parts.map((changed) => partShown(file, changed, review.isSampleApp, () => { take.disabled = !parts.some((part) => part.isTicked()); }));
    const calledOtherwise = review.theirName === pluginName ? [] : [element("div", "soft small", `Their copy is called ${review.theirName}. Yours keeps its name.`)];
    const holds = [element("div", "soft small", WHAT_TAKING_DOES), ...calledOtherwise, ...review.warnings.map((warning) => element("div", "sheet-problem", warning)), ...parts.map((part) => part.shown)];
    const whenMade = (confirm) => {
      take = confirm;
      take.disabled = !parts.some((part) => part.isTicked());
    };
    return asked(sheet, { title: `CHANGES TO ${pluginName.toUpperCase()}`, confirmWords: "TAKE THESE", holds, roomy: true, onMade: whenMade }, () => parts.filter((part) => part.isTicked()).map((part) => part.part));
  }

  // The parts as they are named on the sheet, for saying afterwards what was taken.
  function namesOf(parts, isSampleApp) {
    return parts.map((part) => titleOf(part, isSampleApp));
  }

  window.changesReview = { REVIEW, AS_A_NEW_PLUGIN, askWhatToDoWith, chooseParts, namesOf };
})();
