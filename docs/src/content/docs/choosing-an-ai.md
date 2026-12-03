---
title: Choosing an AI
description: The AI services MP Forge can use, how each one is connected, and where your keys are kept.
---

MP Forge does not come with an AI of its own. It uses one of yours: an account you have with an AI service,
or a model that runs on your own computer. MP Forge is free and charges nothing for any of this. What a
service charges, it charges to your own account with it.

## Picking a model

The button in the top bar names the model that builds your plugins. Open it to see every service and the
models each offers. You can search across all of them. Each service's list is asked of the service itself,
so it is always today's list.

![The model menu open under the top bar: a search box, Claude models listed under Anthropic, the other services each with an ADD KEY or SIGN IN button, and the settings Effort, Connection and Web lookups.](../../assets/screenshots/choose-an-ai.png)

Only models that can do MP Forge's work are listed: ones that hold a conversation and can use tools. Not
every model can look at pictures you add.

The first time you pick a model from a service you have not connected, MP Forge asks you to sign in or to
add a key. You can also do that beforehand under **Settings → AI accounts**.

### A model for each plugin

Each plugin keeps the model you picked for it, and the button shows the model of the plugin that is open. So
one plugin can be built by Claude while another is built by a model of another service, and you can give a
plugin a different model at any time: the next change you ask for is made by that one.

A new plugin starts with the model you picked last. So does a plugin that has not been given one yet.
Effort, Connection and Web lookups are the same for every plugin.

## The services

| In the menu | How you connect it |
| --- | --- |
| **Anthropic** (Claude), through **Claude Code** | Press **SET UP CLAUDE CODE** in the menu. MP Forge installs Claude Code for you and opens its own sign-in. No key. This is what MP Forge starts on. [More below](#set-up-claude-code). |
| **Anthropic** (Claude), through the **Claude API** | Paste a key made at console.anthropic.com/settings/keys. |
| **OpenAI** | Paste a key made at platform.openai.com/api-keys. |
| **ChatGPT (your plan)** | Press **CONTINUE WITH CHATGPT** and sign in on OpenAI's own page in your browser. This needs a paid ChatGPT plan, Plus or Pro. |
| **ChatGPT (Codex sign-in)** | For those who already have Codex, OpenAI's own tool. Press **SIGN IN** and Codex's own sign-in opens in a window. Without Codex, use **ChatGPT (your plan)** above: it needs nothing installed. |
| **Google** | Paste a key made at aistudio.google.com/apikey. |
| **xAI** | Paste a key made at console.x.ai. |
| **Mistral** | Paste a key made at console.mistral.ai/api-keys. |
| **DeepSeek** | Paste a key made at platform.deepseek.com/api_keys. |
| **OpenRouter** | Press **SIGN IN IN YOUR BROWSER** and approve MP Forge on OpenRouter's page, or press **PASTE A KEY INSTEAD**. |
| **Ollama (on this computer)** | No account and no key. See below. |

For Claude, the menu's **Connection** setting switches between Claude Code and the Claude API.

### Set up Claude Code

Claude Code is Anthropic's own program. Through it, Claude works on your plugins under your own Claude
account, with no key. MP Forge sets it up on one sheet, **SET UP CLAUDE CODE**, which opens from the model
menu, from **Settings → AI accounts**, and when you press **BUILD IT** while Claude Code is not ready.

1. **INSTALL** downloads Claude Code from Anthropic, about 400 MB, checks that what arrived is Anthropic's,
   and has it install itself. It needs no administrator rights, and on Windows no Git for Windows. **STOP**
   ends the download.
2. **SIGN IN** opens Claude Code's own sign-in: a console window on Windows, the Terminal on a Mac, your
   desktop's terminal on Linux, and then your browser. Sign in there. MP Forge waits and ticks the line when
   Claude Code says it is signed in. **USE AN ANTHROPIC CONSOLE ACCOUNT INSTEAD** signs in to a Console
   account, which pays for what it uses, in place of a Claude plan.

What MP Forge does and does not do:

- Claude Code comes only from Anthropic, on your say-so, and is never changed. It lands where Anthropic's own
  installer puts it: `.local/bin` in your home folder. It keeps itself up to date from then on.
- The sign-in is between you and Claude Code. MP Forge never sees your password and never holds your
  sign-in. It only asks Claude Code whether it is signed in.
- A Claude Code you installed yourself is found too, whether with Anthropic's installer, npm or WinGet. One
  older than version 2.1.259 shows **UPDATE** on the sheet.

### Models on your own computer

With Ollama, the model runs on your computer and nothing you make is sent anywhere.

- Ollama has to be running. If it is not, the list says so: open Ollama, then open the list again.
- The model has to be one that can use tools. MP Forge lists only those.
- In Ollama's settings, give models a context length of 64000 or more. With less, they lose track of what
  they were asked.

## The other settings in the menu

Which of these the menu shows depends on the model you picked.

- **Effort** is how hard the model thinks. More is slower and uses more of your allowance.
- **Web lookups** lets the model look things up online while it works. Through OpenRouter each lookup is
  charged, about a cent, on top of what the model costs, so there it starts switched off.

### Web lookups for models that have none of their own

Claude, the ChatGPT sign-in through Codex, and OpenRouter look things up for their models themselves. For
every other model, MP Forge can do it: switch **Web lookups** on in the menu and the model can ask MP Forge
to read a web page or to search the web. It starts switched off.

- **Reading a page needs no key.** MP Forge fetches the page on your own internet line and hands the model
  the words on it. The conversation shows the address of every page it reads.
- **Searching goes through [Tavily](https://app.tavily.com).** A few searches work with no key and no
  account. The words searched for go to Tavily, and the conversation shows them.
- **A Tavily key of your own gives more searches.** Make a key at Tavily and add it in **Settings**, under
  **Web search**. Every search is then counted against your own Tavily account. When the searches without a
  key run out, the model is told, and it can still read a page whose address it knows.

MP Forge only reads, and only from the open web. It never reads from your computer, your home network or
your MPC, it sends no sign-in or key to any page, and one request is given a limited number of pages and
searches.

## Where your keys are kept

A key is kept in your computer's own store for secrets: the keychain on a Mac, the Credential Manager on
Windows, the desktop's Secret Service on Linux. It is never written into a plugin's files, and the AI is
never shown it. When you sign in on a service's own page, you never type your password into MP Forge.

If a key for a service is already set in your computer's environment, such as `OPENAI_API_KEY`, MP Forge
uses it when you have not given it one.

**Settings → AI accounts** shows which services are connected, and takes a key away or signs you out again.

![The AI accounts in Settings: Claude Code first, then each service on a line of its own with whether a key is kept or you are signed in, and a button to add a key or sign in.](../../assets/screenshots/settings-ai-accounts.png)

## What is sent to the AI

With any service that is not on your own computer, what you type, the plugin's files and any pictures you
add go to that service, under your account. With Ollama, nothing leaves your computer.

**Settings → AI context** sets how much the AI may hold in mind for one request before older material is
dropped to make room. A lower limit costs less. A higher one lets it hold more at once.
