---
title: Where MP Forge stands
description: Where MP Forge stands today, said plainly.
---

This page says what works and where MP Forge has been tested.

It is free and open source, under the GNU General Public License, version 3 or later.

## What works

- Describing a plugin and having an AI build it, as an effect or an instrument.
- The twelve safety checks, run on every plugin before it can be sent.
- Seeing the plugin's screen as it will look on the MPC, and playing the real plugin on your computer.
- Asking for changes, going back to an earlier version, and editing the look by hand.
- Sending a plugin over the network to a USB drive or SD card in an MPC.
- Handing a plugin to another musician as one file, with a one-page guide to it, and getting one ready to be
  listed in the Open MPC catalog. [Share a plugin](./sharing-plugins.md) has all three.
- Leaving comments pinned to a spot or an area of a plugin's screen, which travel with the file. When a copy
  comes back changed, reviewing it against yours and taking the parts you want.
- Signing in to Codex from inside MP Forge, with a button that opens Codex's own sign-in. This is new, and
  has not yet been tried on a musician's computer.
- Setting up Claude Code from inside MP Forge: it is installed from Anthropic with one button, and its own
  sign-in opens with another. This is new, and has not yet been tried from start to finish on a musician's
  computer.
- Web lookups for every model. Where a model's service has none, MP Forge reads web pages and searches for
  it. [Choosing an AI](./choosing-an-ai.md#web-lookups-for-models-that-have-none-of-their-own) says how.
- Experimental: apps and Knob FX for the MPC Sample. Apps have been tried on firmware 1.3.0.12 only, and
  Knob FX have not yet been tried on a device. [Make things for the MPC Sample](./mpc-sample.md) has both.
- Experimental, and off until you switch it on: [plugins that bring in sound from the internet](./online-plugins.md).
- Installers for macOS, Windows and Linux, on the [download page](/mp-forge/download/). They are not signed
  yet, so macOS and Windows each warn the first time MP Forge is opened.
  [Getting started](./getting-started.md#the-first-time-you-open-it) says what to do.

## Where it has been tested

- **On a Mac**, MP Forge is written, installed and used by hand.
- **On Windows**, it is installed and used by hand as well.
- **On Linux**, it is built and tested by automated tests every time the code changes. It has not yet been
  tested by hand there.

## Who makes it

MP Forge is made by Forge Audio. It is an independent tool for making plugins for Akai MPC hardware. It is
not affiliated with, sponsored by or endorsed by Akai Professional or inMusic Brands. MPC and Akai are
trademarks of their owners.

Developers who want to build MP Forge themselves will find how in
[Building from source](./building-from-source.md).
