# Sleekmeeter local test build

See the changelog in the source repository for the changes in this build.

## Run safely alongside your normal installation

Quit the normal Sleekmeeter from its tray menu first (closing its window leaves it running).
Run Sleekmeeter.exe from this folder. Beta settings and scenes stay in this folder;
your normal installation's settings are separate. Both copies control the same
Voicemeeter, so audio changes still affect your current Voicemeeter setup.
This build's version ends in `-dev`. The updater can offer the corresponding
published version when it becomes available.

## What to try

This build is for 0.24.0-beta.6: auto upmix and bus modes from anywhere. You need Voicemeeter
Banana or Potato, and speakers or a 5.1/7.1 output help.

1. **Shortcuts and MIDI.** In **Settings → Controls & remote**, add a shortcut for **Auto upmix on
   or off** and one for **Switch an output's bus mode** (pick an output and a mode, such as
   Up mix 4.1). Pressing them should show **Auto upmix** or **Bus mode** on the volume overlay, and
   the output's strip in the mixer should follow at once. A second press of the bus mode shortcut
   goes back to Normal. With auto upmix on for one output, the auto upmix shortcut for another
   output should move it there.
2. **Scenes.** Save a scene with auto upmix on, switch it off and load the scene again: auto upmix
   and the output's bus mode should come back, and the scene preview should list both changes.
   Try a partial scene too, with **Save selected controls only** and **Bus modes and auto upmix**
   ticked.
3. **Stream Deck.** Sleekmeeter should offer plugin 0.24.0.2; accept it, or install it from
   **Settings → Controls & remote → Stream Deck**. Add a **Bus mode** key set to **Auto upmix on or
   off**: it should show **AUTO · UP MIX 4.1** or **AUTO · NORMAL** as the sound changes. A key set
   to one bus mode lights up while the output is in it.
4. **Phone and Twitch.** On the Sleekmeeter Remote page, each output has a bus mode picker with
   **Auto upmix** at the top. Twitch chat commands and channel point rewards can use both actions.

## What still needs hands-on testing

Automated checks passed: the Rust tests for auto upmix, bus mode targets and scene bus modes, the
Stream Deck key and request tests, the layout and contrast checks, and the translation check.
Not yet seen with real 5.1 or 7.1 sound, and the Bus mode key hasn't been pressed on hardware.
To return to the normal version, quit this beta and start your installed Sleekmeeter;
restore a Voicemeeter backup if you want to undo mixer changes.

Build from source again with npm run package:dev (output in dist\release).
