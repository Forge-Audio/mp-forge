// Setting up Claude Code from inside MP Forge, on one sheet with two lines: getting it onto this computer, and
// signing in to it.
//
// MP Forge fetches Claude Code from Anthropic and has it install itself. The sign-in is Claude Code's own, in a
// window of its own: this page is only told when it is done. How Claude Code stands is kept here, for the model
// menu and the settings to read.

(function () {
  "use strict";

  const { ask, on } = window.backend;
  const { element } = window.helpers;
  const { asked, button } = window.sheets;

  const READY = "ready";
  const NOT_INSTALLED = "not-installed";
  const TOO_OLD = "too-old";
  const NOT_SIGNED_IN = "not-signed-in";
  // What stands between Claude Code and the work: the note beside it, and the same in a sentence.
  const NEEDS = {
    [TOO_OLD]: { note: "UPDATE NEEDED", words: "Your Claude Code is older than MP Forge needs." },
    [NOT_SIGNED_IN]: { note: "SIGN IN NEEDED", words: "Claude Code is not signed in." },
    [NOT_INSTALLED]: { note: "NOT INSTALLED", words: "Claude Code is not on this computer yet." },
  };
  const HOW_IT_IS_INSTALLED = { [NOT_INSTALLED]: "Not installed", [TOO_OLD]: "Too old" };
  const WORDS_TO_INSTALL = { [NOT_INSTALLED]: "INSTALL", [TOO_OLD]: "UPDATE" };
  const ABOUT_INSTALLING = "MP Forge downloads it from Anthropic, about 400 MB. Nothing else on this computer is changed.";
  const ABOUT_SIGNING_IN = "Claude Code's own sign-in opens in a window of its own and in your browser. MP Forge never sees your password.";
  const WAITING_FOR_THE_SIGN_IN = "Finish signing in in the window that opened. This is ticked by itself when you are done.";
  const ASKING_ANTHROPIC = "Asking Anthropic for the newest version…";
  const CHECKING = "Checking that it is Anthropic's…";
  const INSTALLING_ITSELF = "Claude Code is installing itself…";
  const HOW_A_SIGN_IN_ENDED = {
    "window-closed": "The sign-in window closed before you were signed in. Press SIGN IN to try again.",
    "took-too-long": "MP Forge stopped waiting for the sign-in. Press SIGN IN to try again.",
  };
  const INSTALLING = "installing";
  const SIGNING_IN = "signing-in";
  const CLAUDE_PLAN = "claude";
  const CONSOLE_ACCOUNT = "console";

  let sheet;
  let stands = READY;
  let underWay = null;
  let howFar = null;
  let problem = "";
  let shown = null;
  const listeners = [];

  function standing() {
    return stands;
  }

  function needs() {
    return NEEDS[stands];
  }

  function onChange(listener) {
    listeners.push(listener);
  }

  // Claude Code is asked how it stands. Everything that shows it is told when the answer is a new one.
  async function refresh() {
    const asked = await ask("claude_code_standing").catch(() => stands);
    if (asked === stands) return;
    stands = asked;
    listeners.forEach((tell) => tell());
  }

  function isInstalled() {
    return stands === READY || stands === NOT_SIGNED_IN;
  }

  // --- What the sheet says -----------------------------------------------------------------------

  function wordsOfHowFar() {
    if (!howFar) return ASKING_ANTHROPIC;
    if (howFar.checking) return CHECKING;
    if (howFar.puttingInPlace) return INSTALLING_ITSELF;
    return `${Math.round((howFar.megabytes * howFar.arrived) / 100)} of ${howFar.megabytes} MB`;
  }

  // The bar stays full once everything has arrived, while what arrived is checked and installs itself.
  function hundredthsArrived() {
    if (!howFar) return 0;
    return howFar.arrived === undefined ? 100 : howFar.arrived;
  }

  function canBeStopped() {
    return underWay === SIGNING_IN || (underWay === INSTALLING && Boolean(howFar) && howFar.arrived !== undefined);
  }

  function drawInstalling() {
    const isInstalling = underWay === INSTALLING;
    shown.installed.textContent = isInstalled() ? "Installed" : HOW_IT_IS_INSTALLED[stands];
    shown.install.textContent = isInstalling ? "STOP" : WORDS_TO_INSTALL[stands] || "";
    shown.install.hidden = isInstalling ? !canBeStopped() : isInstalled() || underWay === SIGNING_IN;
    shown.aboutInstalling.hidden = isInstalled() && !isInstalling;
    shown.aboutInstalling.textContent = isInstalling ? wordsOfHowFar() : ABOUT_INSTALLING;
    shown.bar.hidden = !isInstalling;
    shown.arrived.style.width = `${hundredthsArrived()}%`;
  }

  function drawSigningIn() {
    const isSigningIn = underWay === SIGNING_IN;
    const canSignIn = stands === NOT_SIGNED_IN && !underWay;
    shown.signedIn.textContent = stands === READY ? "Signed in" : isInstalled() ? "Not signed in" : "";
    shown.signIn.textContent = isSigningIn ? "STOP" : "SIGN IN";
    shown.signIn.hidden = !isSigningIn && !canSignIn;
    shown.aboutSigningIn.hidden = stands !== NOT_SIGNED_IN;
    shown.aboutSigningIn.textContent = isSigningIn ? WAITING_FOR_THE_SIGN_IN : ABOUT_SIGNING_IN;
    shown.otherWays.hidden = !canSignIn;
  }

  function draw() {
    if (!shown) return;
    drawInstalling();
    drawSigningIn();
    shown.problem.textContent = problem;
    shown.problem.hidden = !problem;
    shown.done.hidden = stands !== READY;
  }

  // --- What the sheet does -----------------------------------------------------------------------

  function stop() {
    ask("stop_setting_up_claude_code").catch(() => {});
  }

  async function carryOut(what, doing) {
    underWay = what;
    howFar = null;
    problem = "";
    draw();
    problem = await doing();
    underWay = null;
    await refresh();
    draw();
  }

  function install() {
    return carryOut(INSTALLING, () => ask("install_claude_code").then(() => "", String));
  }

  function signIn(account) {
    return carryOut(SIGNING_IN, () => ask("sign_in_to_claude_code", { account }).then((ended) => HOW_A_SIGN_IN_ENDED[ended] || "", String));
  }

  async function checkAgain() {
    problem = "";
    await refresh();
    draw();
  }

  function progressed(progress) {
    howFar = progress;
    draw();
  }

  // --- The sheet ---------------------------------------------------------------------------------

  function line(name, state, does) {
    const row = element("div", "account");
    row.append(element("span", "account-name", name), state, does);
    return row;
  }

  function madeToShow() {
    const made = {
      installed: element("span", "soft"), install: button("item-button", ""), aboutInstalling: element("div", "soft small"),
      bar: element("div", "setup-bar"), arrived: element("div", "setup-bar-arrived"),
      signedIn: element("span", "soft"), signIn: button("item-button", ""), aboutSigningIn: element("div", "soft small"),
      otherWays: element("div", "setup-other-ways"), problem: element("div", "sheet-problem"),
    };
    const withConsole = button("item-button", "USE AN ANTHROPIC CONSOLE ACCOUNT INSTEAD");
    const again = button("item-button", "CHECK AGAIN");
    made.bar.append(made.arrived);
    made.otherWays.append(withConsole, again);
    made.install.addEventListener("click", () => (underWay ? stop() : install()));
    made.signIn.addEventListener("click", () => (underWay ? stop() : signIn(CLAUDE_PLAN)));
    withConsole.addEventListener("click", () => signIn(CONSOLE_ACCOUNT));
    again.addEventListener("click", checkAgain);
    return made;
  }

  function whatTheSheetHolds() {
    const installing = line("1. Claude Code on this computer", shown.installed, shown.install);
    const signingIn = line("2. Signed in", shown.signedIn, shown.signIn);
    return [installing, shown.bar, shown.aboutInstalling, signingIn, shown.aboutSigningIn, shown.otherWays, shown.problem];
  }

  // Shows the sheet until the musician closes it. What is under way goes on behind a closed sheet, and is
  // shown again when the sheet is opened again. Says whether Claude Code is ready by the end.
  async function setUp() {
    await refresh();
    shown = madeToShow();
    const details = { title: "SET UP CLAUDE CODE", cancelWords: "CLOSE", confirmWords: "DONE", wide: true, holds: whatTheSheetHolds(), onMade: (done) => { shown.done = done; draw(); } };
    await asked(sheet, details, () => true);
    shown = null;
    return stands === READY;
  }

  // Lets work that needs Claude Code go ahead when it is ready, and offers to set it up when it is not. Says
  // whether it is ready by the end.
  async function makeSureItIsReady() {
    if (needs()) await refresh();
    return needs() ? setUp() : true;
  }

  function start(sheetToAskOn) {
    sheet = sheetToAskOn;
    on("claude-code-progress", progressed);
    return refresh();
  }

  window.claudeCode = { start, standing, needs, onChange, refresh, setUp, makeSureItIsReady };
})();
