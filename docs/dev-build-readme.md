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

1. **The 21 themes.** Open **Settings → Appearance & layout → Appearance** and use **Show all 21
   themes** to switch through them. The mixer, mini mode, the tray volume panel and the volume
   overlay should all follow.
   - **Lacquer** (new, next to Neon): candy-paint channels with metal flake and a clear coat,
     chrome keys, chrome-ringed meters and chrome caps with a dot of each channel’s colour.
     Set **Theme motion** to Subtle or Full and a highlight glides across the paint now and then.
   - **Ceramic** (new, just before Block): glossy white porcelain, with each channel’s colour as
     a glaze on its icon, lit keys, meter and fader cap. Lit keys should be easy to read on every
     channel colour, light or dark.
   - **Overclock and Outrun are retired.** If you used one, this build moves you to Glitch
     (from Overclock) or Neon (from Outrun) on its first start and says so once, with a button to
     choose another theme.
2. **Stream Deck.** Sleekmeeter should offer the updated plugin (0.24.0.1); accept it, or install it
   from Settings → Controls & remote → Stream Deck. The **Theme** key should list Lacquer and
   Ceramic and no longer offer Overclock or Outrun, and **Random theme** can land on the new ones.

## What still needs hands-on testing

Automated checks passed: the layout check for all 21 themes, the contrast check for Lacquer and
Ceramic, and the Rust test for retired themes.
The new themes haven’t been seen on a real high-DPI screen or with Windows reduced motion on,
and the Stream Deck Theme key hasn’t been pressed on hardware with this plugin.
To return to the normal version, quit this beta and start your installed Sleekmeeter;
restore a Voicemeeter backup if you want to undo mixer changes.

Build from source again with npm run package:dev (output in dist\release).
