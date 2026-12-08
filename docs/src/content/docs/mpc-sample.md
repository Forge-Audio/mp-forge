---
title: Make things for the MPC Sample
description: Apps and Knob FX for the MPC Sample. What each is, what it needs, and how it gets onto the device.
---

MP Forge makes two things for the MPC Sample. Both are **experimental**.

| | What it is | What it needs |
| --- | --- | --- |
| **An app** | Your own OS for the MPC Sample. It takes over the whole device: the screen, 16 pads, 3 knobs, fader, dial and buttons, and all the sound. | The boot menu SampleBoot on the SD card. Tried on firmware 1.3.0.12 only. |
| **A Knob FX** | An effect for the MPC Sample's own OS. You play it with the three knobs, and three more with SHIFT. It runs on the touch-screen MPCs too. | Firmware 1.4.0 or later. Not yet tried on a device. |

Apps have been tried on firmware 1.3.0.12 and Knob FX need 1.4.0, so no single MPC Sample has yet been shown
to run both.

## Make an app

1. Press **+ New plugin** and choose **MPC SAMPLE APP**.
2. Give it a name and your name as its maker.
3. Describe it in the message box and press **BUILD IT**.

Tick **OS architect** to be asked a few questions about your idea first.

What an app can do:

- It makes its sound in code, and can play sound files you add with **+** or pick from the SD card.
- It can listen. On the device it hears the jacks at the back and the built-in microphone. In MP Forge your
  computer's own sound input stands in for them.
- The level lights beside the screen show how loud it is by themselves. An app can show levels of its own
  on them instead.
- It cannot be played with a game controller. The MPC Sample's one USB socket gives no power, so a
  controller plugged into it never switches on.

### Try it on your computer

A finished app runs under **HOW IT LOOKS ON YOUR MPC SAMPLE**, on a drawing of the device. Press its pads
and buttons and drag its knobs, fader and dial with the mouse.

### Use your own MPC Sample as its screen and controls

**MP Forge Link** makes a real MPC Sample, on its USB-C cable, the screen and controls of an app running in
MP Forge. It also takes an app you send onto the card in the device.

1. Put the MPC Sample's card in your computer.
2. Open **Settings → SEND SETTINGS → Your MPC Sample**, press **PUT MP FORGE LINK ON THE CARD** and choose
   the card.
3. Put the card back in the MPC Sample and pick **MP Forge Link** in the boot menu.

MP Forge Link needs the boot menu SampleBoot on the card. SampleBoot is made by the MPC community, not by
Forge Audio or Akai, and MP Forge does not install it. When MP Forge finds no boot menu on the card it says
so, and tells you which folder to copy onto a card that has one.

### Send an app to your MPC Sample

Once the app has passed its safety check, the send button offers two ways:

- **By cable.** Start MP Forge Link on your MPC Sample, then send. The card stays in the device. If the MPC
  Sample asks, push its dial to allow it. The app then runs there by itself and is in the boot menu from
  then on.
- **To a card.** Put the card in your computer and choose it. Put the card back in the MPC Sample and pick
  the app in the boot menu.

On the MPC Sample, hold **SHIFT** and **STOP** to leave an app.

> **An app runs with every right the device has.** Its safety check reads its code and stops what it knows
> to be harmful, but it cannot catch everything. Send only apps you made or that come from people you trust.

MP Forge writes only to the card. It never writes to the MPC Sample's built-in storage and never changes
its firmware.

## Make a Knob FX

Every effect MP Forge makes can be played on an MPC Sample as a Knob FX. An instrument cannot: the MPC
Sample takes effects only.

- **Start one for the MPC Sample.** Press **+ New plugin** and choose **MPC SAMPLE KNOB FX**. It is designed
  around its six knobs first.
- **Or use an effect you have.** Open it, press **⋯** and choose **Six knobs for MPC Sample…**. Pick which
  control sits on each of the three knobs, and on the same three with SHIFT.

### Try it on your computer

Open the effect and press the button **Try it as an MPC Sample plays it** above its screen. The effect shows
on the drawing of the MPC Sample. Press play, then drag K1 to K3. SHIFT swaps to the other three.

### Put it on the MPC Sample's card

1. Connect the MPC Sample by USB and enter **SD Card Access** mode from its Project screen, or put its card
   in your computer.
2. Open the effect, press **⋯** and choose **Export to MPC Sample…**, then choose the card.
3. MP Forge runs the safety check once more and copies the effect into the folder `VST2 Plugins` on the
   card. Nothing else on the card is touched.
4. Eject the card on your computer first. Then leave SD Card Access mode on the MPC Sample, or put the card
   back in it.

On the MPC Sample, open **MIDI Config** and switch on **Dev Enhancements (Beta)**, then **Custom Plug-In
Support**. The effect is at the bottom of its **FX Select** list.

## Share an app

An app is exported, brought in, reviewed and commented on the way a plugin is.
[Share a plugin](./sharing-plugins.md) says how. An app cannot be listed on Open MPC.
