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

- **VB-Cable routes.** Assign Spotify to the Music input and open **Apps → Audio Flow**. Check that
  the regular **CABLE-A Input** is shown when Music listens to the regular Cable A output.
  Explicit assignments to **CABLE-A In 16ch** can still be selected in **Apps → Volumes**.
- **Discord voice routing.** With Discord's output on **Windows Default**, drag Discord from the
  Apps tray to its mixer input during a call. Check the input meter or **Apps → Audio Flow**
  to verify that the voice stream moved to the selected input.
- **App assignment feedback.** Drag an app to another input and use **Undo** in the notification.
  Open the app chip’s **Check audio route** action to compare its saved destination and live
  playback. If an input’s device changes, open **Apps → Saved assignments** to move its apps
  to the new device.

1. **Settings, reorganised.** Open each category and check nothing is missing or hard to find:
   - **Microphone** starts with **Your mic** and **Talking while muted** (it used to be under
     Streaming → Going live).
   - **Appearance & layout → Mixer layout** holds Focused mixer, output names on routing buttons,
     hiding Solo/Mono, A4/A5 (Potato), lock arrangement, Show / hide all device names,
     Reset channel order and Reset the layout. Turn **Focused mixer** on here, then check the
     ⋯ menu shows it ticked, and the other way round.
   - **System & backup** now has **Language**, and **Backups** (was Backup and layout).
   - Try **Search settings…** for "mic", "layout", "language" and "backup".
2. **Level history** has no Settings section any more: open **⋯ → Level history** and use the
   switch at the top of the window. With it off, the window says how to turn it on.
3. **Clear all solos** is now a header button next to Undo. Solo an input: the button should
   appear (with a Solo-coloured dot); click it and it should go away. It's no longer in the ⋯ menu,
   and Ctrl+K finds it.
4. **Themes.** Switch through them in Settings → Appearance:
   - In Neon, Riso, Block, Arcade and Terminal, *Headphones* and *Stream mix* should show in full.
     Rename a channel to something long and check it shrinks slightly before "…" cuts it.
   - Arcade: B1/B2 should read clearly (not D1/D2).
   - Block: the 0 dB mark is a black line. Riso: **Show hidden** sits on a paper chip.
   - Nordic: Mute is red, not the orange used for routes that are on.
   - Abyss: meters glow in each channel's colour. Halo: one blue-to-violet light. Neon: warm pink,
     orange and yellow meters. Push a channel near 0 dB to see the top colours.
5. **Stream Deck.** Sleekmeeter should offer the updated plugin (0.22.0.0); accept it, or install it
   from Settings → Controls & remote → Stream Deck. Then try the new actions:
   - **Discord mute** (mute or deafen), with Discord linked in Settings → Connected apps.
   - **Go-live check**: press it; it shows ALL GOOD, what to check or how many problems for two
     minutes, and ON AIR while OBS is streaming.
   - **Stream loudness**: turn on Stream loudness in Settings → Streaming → Going live first.
   - **Theme** (pick one, or Next theme): the main window should change straight away.
   - **Fix my audio**, or set it to just restart the audio engine.
   - **Load scene** set to **Next scene** / **Previous scene**; a fixed scene key lights up while
     its scene is loaded.
   - **Ducking dial**: turn to change how far ducking goes down, press to turn ducking on or off.
   - **Channel dial**: hold it down while turning for 0.1 dB steps. A plain press still mutes, but
     now on release, and not if you turned while holding.
   - **Mute mic** key: with "You're muted" on, mute the mic and talk; the key should flash.

## What still needs hands-on testing

Automated checks passed: 146 Rust tests, 28 Stream Deck plugin tests and the headless UI check.
The new Stream Deck actions have not been tried on a real Stream Deck yet, so the feel of the
dial press-on-release, the key artwork at real size and Discord/OBS states need a look on hardware.
To return to the normal version, quit this beta and start your installed Sleekmeeter;
restore a Voicemeeter backup if you want to undo mixer changes.

Build from source again with npm run package:dev (output in dist\release).
