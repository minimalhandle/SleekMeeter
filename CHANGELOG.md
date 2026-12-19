# Changelog

## 0.24.0-beta.6
This test version lets you switch auto upmix and an output's bus mode from a shortcut, MIDI, Twitch chat, your phone or a Stream Deck key, and scenes now keep them. It's the last test version before 0.24.0. It comes with Stream Deck plugin 0.24.0.2.

- **Auto upmix from anywhere:** a new **Auto upmix on or off** action switches auto upmix for the output you pick. You can use it from a shortcut, a MIDI control, a Twitch chat command or channel point reward, or Sleekmeeter Remote. If you pick a different output from the one auto upmix is on, it moves there. The volume overlay says whether auto upmix is now on or off. Switching it off leaves the output in the mode it's playing. Banana and Potato only.
- **Bus mode from anywhere:** a new **Switch an output's bus mode** action puts an output in the mode you pick, such as **Up mix 4.1** or **TV mix**. The next press puts it back to **Normal**, and the volume overlay shows the mode. It works the same way as the **Sound** tab: if auto upmix is on for that output, picking any mode other than **Normal** or the up mix holds auto upmix until you pick **Normal** again. Banana and Potato only.
- **Scenes keep bus modes and auto upmix:** saving a scene now includes each output's bus mode and your auto upmix settings: on or off, its output, the input it watches and its up mix. Loading the scene puts them back, so a "Movie night" scene can switch your speakers to 5.1 in one go. The scene preview tells you when the bus mode or auto upmix will change. Scenes saved before this version leave auto upmix as it is.
- **Partial scenes too:** with **Save selected controls only**, tick **Bus modes and auto upmix** to save the bus mode of the outputs you selected, along with auto upmix. Banana and Potato only.
- **Bus mode on your phone:** on the Sleekmeeter Remote page, each output now has a bus mode picker, with **Auto upmix** at the top. With auto upmix on, it shows what the output is playing right now, such as **Auto upmix · Up mix 4.1**.
- **Voicemeeter Potato 3.1.3.4:** Sleekmeeter has been tested with Voicemeeter Potato 3.1.3.4, so **Check my setup** no longer says it's newer than the version Sleekmeeter was tested with.
- Fixed: if you deleted the scene you loaded last, its name stayed at the top of the window. It now disappears, and **Next scene** starts again from the first scene.

**Stream Deck (plugin 0.24.0.2)**
- **Bus mode** key: pick an **Output**, then under **When pressed** choose **Auto upmix on or off** or a bus mode. An auto upmix key shows what the output is playing right now, such as **AUTO · UP MIX 4.1**. A bus mode key lights up while the output is in that mode, and pressing it again puts the output back to **Normal**. Voicemeeter Banana and Potato only. Install the plugin again from **Settings → Controls & remote → Stream Deck** to get it. Your keys and dials stay as they are.

## 0.24.0-beta.5
This test version shows an output's bus mode on the mixer, so you can follow auto upmix with Voicemeeter's window closed. It also makes buttons easy to read while you point at them or press them, in all 21 themes.

- **Bus mode on the mixer:** an output's channel now shows its bus mode under **Mono** and **EQ** when it isn't **Normal**, for example **Up mix 4.1** or **Composite**. With auto upmix on (Banana and Potato), it always shows what the output is playing right now, such as **Auto: Up mix 4.1** or **Auto: Normal**, so you can follow it with Voicemeeter's window closed. Click it to open the output's **Sound** tab. It stays visible even if you've chosen to hide **Mono** and **EQ**.
- Fixed: in the Clay, Riso, Aero and Bricks themes, pointing at a main button such as **Got it** in What's new turned it pale, so its white text almost disappeared. Main buttons, the update button included, now keep their colour in every theme and only brighten or darken a little when you point at them.
- Fixed: more buttons were hard to read while you pointed at them or pressed them: the buttons along the top in Glass, the close button in Holo, the routing and **Mute** keys on dark channels in Bricks, lit keys such as **Outputs** in the Recorder in Arcade, and the level readout in Aero. Every button has now been checked in all 21 themes while you point at it, select it with the keyboard and press it, not only when nothing is happening.
- Fixed: in the light themes, **Hold to hear it without** in **Settings → Microphone** was hard to read while you held it down. It now lights up like any other key that's switched on, in each theme's own colours.

## 0.24.0-beta.4
This test version shows every channel of a 5.1 or 7.1 input or output, and can switch an output between an up mix for stereo and plain 5.1 or 7.1 by itself. It also fixes mic clean-up dropping in and out for hours when Voicemeeter runs at a rate other than 48 kHz.

- **Every channel's meter:** the **Sound** tab of a virtual input or an output now starts with **Channels**. It shows a meter for each of its 8 channels (**L**, **R**, **C**, **LFE**, **SL**, **SR**, **BL** and **BR**), so you can see 5.1 and 7.1 sound the way Voicemeeter shows it. Hover over a meter to see the speaker's full name. The mixer still shows these channels as a left/right pair. If only **L** and **R** light up on an input, set that input's Windows playback device to 5.1 or 7.1 speakers.
- **Auto upmix:** on Banana and Potato, an output can now switch its bus mode by itself. In its **Sound** tab, under **Bus mode**, tick **Switch automatically: up mix stereo, play 5.1 and 7.1 as they are** and pick the virtual input to **Watch**. Stereo and 2.1 sound gets Voicemeeter's up mix: **Up mix 4.1 (no center)** by default, or **Up mix 2.1** or **Up mix 6.1**. 5.1 and 7.1 sound plays as it is (**Normal**). After 8 seconds of stereo only, the up mix comes back, so a quiet stretch of a film doesn't make it flip back and forth. If you pick another mode yourself, it stays until you pick **Normal** again. Auto upmix works for one output at a time, and turning it on for another output moves it there. It keeps working while Sleekmeeter is in the tray.
- Fixed: with CPU noise removal on and Voicemeeter running at a rate other than 48 kHz, mic clean-up could leave and rejoin Voicemeeter's audio insert about once a second, for hours, and briefly cut the mic each time. This could happen at 44.1 kHz, for example, which a Bluetooth headset reconnecting can cause. Sleekmeeter now remembers Voicemeeter's rate after leaving the insert. It checks the rate again every 2 minutes or when you change it in Voicemeeter, and the log now says which rate Voicemeeter runs at.
- **Fewer retries:** if the server turns away the anonymous user count, Sleekmeeter now waits until the next day to try again. Before, it tried every 10 minutes all day.
- **Log goes back further:** "Discord isn't running" was written to the log every 10 seconds, so the log only reached back a few days. It's now written once and not again until something changes.

## 0.24.0-beta.3
This test version adds eight new themes and retires Halo, Overclock and Outrun, taking Sleekmeeter to 21 themes. It can pick a random theme each time it starts, makes text, buttons and switches easy to read in every theme, and shows the version, What's new and an update check when you click the Sleekmeeter logo. It comes with Stream Deck plugin 0.24.0.1.

- **Eight new themes:** pick them in **Settings → Appearance & layout → Appearance**. The mixer, mini mode, the tray volume panel and the volume overlay all follow them. Their motion follows **Theme motion** and pauses while Sleekmeeter isn't the window in front, like every theme.
- **Holo:** pearl-black cards with a rainbow foil edge, a light that sweeps across them like a tilted trading card, foil keys and pearly chrome fader caps. On **Full** motion the foil edge turns.
- **Snowfall:** a snowy winter night, with snow on top of every channel, a knitted band in each channel's colour, fairy lights that twinkle along the top, snowy hills and snowball fader caps. Snow falls while **Theme motion** is on.
- **Lacquer:** show-car paint. Each channel is a panel of deep candy lacquer in its own colour, with metal flake under a glossy clear coat, chrome keys, chrome-ringed meters and machined chrome fader caps. A highlight glides across the paint now and then while **Theme motion** is on.
- **Glitch:** a corrupted signal, with near-black screens and scanlines, magenta and cyan colour-split edges on the channels and their names, pixel-block meters and white block fader caps. A band rolls down the screen while **Theme motion** is on, and on **Full** a channel briefly tears now and then.
- **Ceramic:** glazed porcelain, with glossy white ceramic channels. Each channel's colour is a glaze on its icon, its lit keys and its meter, and the fader caps are glossy ceramic pebbles.
- **Sakura:** spring blossom, with washi-white cards, an ink cherry branch, names in a brush-style serif, a little red seal by the name and fader caps shaped like blossoms. Petals drift down while **Theme motion** is on.
- **Bricks:** toy building bricks. Each channel is a glossy plastic brick in its own colour with studs on top, standing on a studded baseplate, with stacked-brick meters and little brick fader caps. Text on each brick turns black or white so it stays easy to read.
- **Clay:** claymation. Each channel is a lumpy, hand-pressed slab of coloured clay with fingerprints in it, with rolled-clay keys and meters, and clay-ball fader caps that squish now and then on **Full** motion.
- **Halo, Overclock and Outrun retired:** Halo was too close to Holo, and Overclock and Outrun to Glitch and Neon. If you used one of them, Sleekmeeter switches you to the closest theme (Halo to Holo, Overclock to Glitch, Outrun to Neon). It tells you once, with a **Choose a theme** button.
- **Random theme on start:** **Theme on start** in **Settings → Appearance & layout → Appearance** can pick a random theme each time Sleekmeeter starts. Choose **A random theme** for any of the 21, or **A random one of those I tick** and tick the ones you like. It never picks the same theme twice in a row. **Surprise me**, under the themes, switches to a random one straight away.
- **About card:** click the Sleekmeeter logo in the top left to see the Sleekmeeter version, your Voicemeeter edition and version, the build ID and a link to the website. Click the build ID to copy it for a bug report. **What's new** and **Check for updates** are in the card too. Press Esc or click anywhere else to close it.
- **Easier to read:** text, icons and switches were checked in every theme, in every dialog, Settings section and menu, the tray panel and the volume overlay. Anything too faint was fixed. Settings switches that are off can now be seen in the light themes, links and the **Check my setup** marks are darker in light themes, and coloured channels in Bricks, Snowfall and Transit pick black or white text more reliably.
- **Small windows:** at the smallest window size, **Mono** and **Mute** no longer hang out of the bottom of a channel, and the Settings sections stay on one line in every theme, Arcade included.
- **Lighter themes:** Transit's little train is about 8 times less work with **Full** motion, and Abyss's drifting specks cost about a third less.
- Fixed: in Bricks, the Sleekmeeter logo showed a white box behind it when you hovered over it or clicked it. It now gets a faint tint in every theme. In Arcade, the About card no longer wraps the Voicemeeter version onto two lines.
- Fixed: with mic clean-up on, Sleekmeeter could hook back into Voicemeeter in the moment it was closing, leaving Voicemeeter waiting on a mic clean-up that was no longer there. It now lets go once and stays out while it quits.

**Stream Deck (plugin 0.24.0.1)**
- **Theme** key: can pick the eight new themes, or **Random theme**. Each press of **Random theme** switches to a random one, from the themes ticked for **Theme on start** if you ticked some. Install the plugin again from **Settings → Controls & remote → Stream Deck** to get it. Your keys and dials stay as they are.

## 0.24.0-beta.2
This test version adds a Driver check for VB-Audio's drivers, a Sleekmeeter button on Voicemeeter Potato's window and an option to lock Voicemeeter's window. It also makes translated text fit where it's shown, and leaves the names you typed as you typed them, in every language.

- **Translated labels fit:** in **Settings → Tools**, a long translated label that wraps onto two lines, as many do in French, now makes its button taller instead of spilling out of it. The column is also a little wider, so most labels stay on one line. The same check across the mixer, every Settings page and every tool, in each language and at the smallest window size, found and fixed more:
  - Channel names that are too long now shrink to fit in every language. Before, a translated name such as "Área de trabalho" was cut short with "…".
  - In a short window, the Settings categories on the left no longer spill out of their buttons.
  - Long labels in **Voicemeeter options**, such as the ASIO buffer, no longer run into the box beside them.
  - The steps in the setup guide and the app names in **Apps** can use two lines instead of being cut short.
- **Your names stay as you typed them:** Sleekmeeter translated any name that matched a word it knows. A channel you called "Desktop" showed as "Bureau" in French, while its rename box and Voicemeeter still said "Desktop". Names now show exactly as you typed them everywhere: in the mixer, menus, windows, messages and the volume overlay. This covers channel and device names, scenes, output profiles, soundboard sounds and tabs, fader groups, VBAN remotes and commands, Twitch rewards, plugins, OBS scenes and templates. Names that come from Windows or Discord stay as they are too: app names, your Discord voice channel, your name and the people talking. Sleekmeeter's own names, such as **Virtual output 3** or **System sounds**, are still translated.
- **Discord in your language:** Discord's status line in Settings, and the list of who's talking in the tray panel and on the volume overlay, were partly left in English. "Voice:", "Muted", "Deafened", "Talking:" and "You" are now translated.
- **Hardware inputs** in Voicemeeter that have no name of their own now show as **Hardware input 1**, **Hardware input 2** and so on in your language.
- **The setup guide can hide Voicemeeter's window:** its **How you use it** step now offers to hide Voicemeeter's own window, ticked by default. Voicemeeter keeps doing the audio in the background, Sleekmeeter is the only mixer you see, and **⋯ → Show Voicemeeter window** brings it back. The question only shows while the window isn't already hidden.
- **A Sleekmeeter button in Voicemeeter:** on Voicemeeter Potato 3.1.2.9 or newer, Voicemeeter's own window gets a **Sleekmeeter** button under **Menu**. Click it to bring the mixer forward. It goes away when Sleekmeeter closes, and you can turn it off in **Settings → System & backup → Startup**.
- **Lock Voicemeeter's window:** a new option in **Settings → System & backup → Startup** locks Voicemeeter's own window while Sleekmeeter runs, so nothing there gets changed by accident. Sleekmeeter unlocks it again when it quits.
- **Driver check:** a new tool in **⋯ → Audio troubleshooting** and **Settings → Tools** lists every VB-Audio driver on your PC, the way VB-Audio's Devices Checker does, in plain words. It shows each driver's version and date, whether Windows runs it, and how many sound devices it gives Windows. A driver turned off in Device Manager, one with a problem, or a Voicemeeter driver older than the one Voicemeeter's installer carries is flagged, with what to do. **Copy report** copies the list for a support thread, and **Check my setup** has a new **VB-Audio drivers** line.
- **Left only and Right only output modes:** an output's mode in the channel drawer now also offers **Left only** and **Right only**, the two Voicemeeter modes that were missing.
- **Output modes in your language:** the mode names in an output's drawer, such as **TV mix** and **Rear only**, were left in English. They're now translated.

## 0.24.0-beta.1
This test version translates the whole of Sleekmeeter, not just Settings, keeps Settings open under the tools you open from it, and stops warning about ASIO devices in Check my setup.

- **Everything in your language:** in German, French, Spanish, Portuguese (Brazil) and Japanese, the tools are now translated too: Mic Chain, Mic coach, Scenes, Apps, Audio Flow, Check my setup, Crackle doctor and the rest, along with the help text in Settings and the tools. So are the messages Sleekmeeter shows: the **Go-live check**, the mic's status in **Settings → Microphone**, GPU warnings, update messages, errors and the volume overlay. Before, only Settings was translated. Pick your language in **Settings → System & backup → Language**.
- **Tools open over Settings:** a tool you open from Settings, such as **Output profiles…** or **Device fallbacks…**, or one from the **Tools** page, now opens on top of Settings. Close it and you're back where you were in Settings, on the same page and scrolled to the same place. Before, the tool replaced Settings and you had to find your way back.
- **ASIO devices in Check my setup:** a device Voicemeeter uses through ASIO, such as **Focusrite USB ASIO**, was reported as one Windows doesn't list. ASIO drivers never appear in Windows' device list, because Voicemeeter talks to them directly, so this was a false alarm. The **Devices** line now says the device is an ASIO device that Voicemeeter uses directly, and only checks your Windows devices. Nothing needs changing when you use ASIO.
- **EQ on an output no longer drops out every 3 seconds:** with an **EQ preset**, **Steadier volume** or a **Volume limit** on an output, and nothing on an input that needs Voicemeeter's audio insert, Sleekmeeter thought Voicemeeter had stopped sending audio. It left the insert and joined again every 3 seconds, so the sound on that output kept cutting out. It now stays in the insert. ([#5](https://github.com/minimalhandle/SleekMeeter/issues/5))
- **Voicemeeter Potato 3.1.3.3:** Sleekmeeter has been tested with Voicemeeter Potato 3.1.3.3, so **Check my setup** no longer calls it newer than the tested version.

## 0.23.0
Everything since 0.22.0. Sleekmeeter now keeps your voice steady in heavy games, brings speaker echo removal to any PC, protects your ears with a volume limit, shows your apps' own icons everywhere, and is lighter on your CPU, GPU and memory. It also comes with Stream Deck plugin 0.23.0.1.

**Your voice in heavy games**
- **A warning when your GPU is too busy:** when a game uses nearly all of your NVIDIA graphics card, NVIDIA's mic clean-up can fall behind and make your voice sound robotic or choppy. Sleekmeeter notices within a few seconds. It shows a warning badge on the mic's channel and a message with **Details**, once. The mic's status in **Settings → Microphone** turns amber and says what to do: cap the game's frame rate, lower its graphics settings, or use the CPU. The warning stays for a few seconds after things recover, so it doesn't flicker.
- **An early warning in Settings only:** if the graphics card stays at 95% use or more for a few seconds, the mic's status in Settings warns you ahead of time. There's no badge or pop-up for this, because many games keep the card that busy without your voice suffering.
- **See it over your game:** the volume overlay, which shows over full-screen games, tells you when the GPU is too busy for mic clean-up, at most once every 2 minutes.
- **Easing off the GPU by itself:** when NVIDIA's clean-up falls behind, noise removal moves to **CPU · RNNoise**. If frames are still late a few seconds later, speaker echo removal moves to the CPU too. Room echo removal has no CPU version, so it pauses. Everything goes back to NVIDIA once the graphics card has been under 85% use for 30 seconds. Your saved choice stays as it is, and a note under **Noise removal engine** says what has moved or paused. This is on by default. To switch it off, untick **When a game leaves NVIDIA too little of the GPU, ease off it until it has room again** in **Settings → Microphone**.
- **Keep mic clean-up off the GPU for a game:** a **Scenes → Switch automatically** rule can choose **Mic clean-up: keep it off the GPU**. While that game runs, noise removal and speaker echo removal run on the CPU from the start. They go back to NVIDIA when the game closes.
- **Switch the engine from anywhere:** a new **Noise removal: NVIDIA or CPU** action swaps the engine from a shortcut, MIDI or Sleekmeeter Remote, for one mic or every mic. The volume overlay shows which engine is now in use.
- **The Go-live check watches the GPU:** with NVIDIA's mic clean-up on, the **Go-live check** warns when the graphics card is already full, or when the clean-up fell behind in the last couple of hours. The warning has a **Switch to CPU · RNNoise** button.
- **Check my setup** has a new **NVIDIA mic clean-up** line. It says whether the clean-up fell behind in the last 24 hours, how often and how recently, and has an **Open mic settings** button. **Audio Event History** records each time the clean-up falls behind or eases off and comes back, and a new **Mic clean-up** filter shows just these events.
- **NVIDIA's clean-up runs in its own helper:** noise removal, room echo removal and speaker echo removal on your NVIDIA card now run in a separate Sleekmeeter process. If you switch them off or move to the CPU, the helper closes 10 seconds later, and the roughly 400 MB NVIDIA's runtime uses is freed. Before, it stayed in use until you restarted Sleekmeeter.
- **A crash in NVIDIA's code no longer affects the rest of Sleekmeeter:** your mic carries on uncleaned for a moment while the helper starts again. If it stops 3 times in 2 minutes, NVIDIA's clean-up pauses and tries again 2 minutes later, and the mic's status in Settings says what's happening.

**Your mic and your ears**
- **Speaker echo removal on any PC:** **Remove my speakers from this mic** no longer needs an NVIDIA graphics card. Under the new **Echo removal engine**, choose **NVIDIA RTX** or **CPU · WebRTC**, which works on any PC and uses no GPU. **Check my setup** has a new **Speaker echo removal** line. It says where echo removal runs, or warns when it's set up but not running. Mic presets keep the echo removal engine, and a preset that uses NVIDIA echo removal falls back to the CPU on a PC without it.
- **How do I sound?** **Settings → Microphone** can record four seconds of you talking. **Play without clean-up** and **Play with clean-up** then play the same take at the same loudness, on the headphones or speakers you pick, so you hear what your friends hear. The recording stays in memory and is never saved. It needs mic clean-up running on that mic, so with clean-up off, **Record 4 seconds** is greyed out and says why. If Voicemeeter keeps the headphones you picked to itself (WDM or KS mode), it says so instead of showing a Windows error code.
- **Volume limit to protect your ears:** each output's and input's **Sound** tab has a new **Volume limit**, from **Loud (−6 dB)** to **Very quiet (−24 dB)**. Nothing goes over the level you pick, so a jump scare or a friend shouting into their mic can't blast your headphones. Anything quieter is left alone. It turns sudden peaks down smoothly without crackle and adds 1 ms of delay. While it's on, the **Sound** tab says how far it's turning the sound down. At 10 dB or more, it suggests turning the game or app itself down instead.
- **Volume limit on or off:** a new action switches the limit from a shortcut, MIDI or Sleekmeeter Remote. The first time it switches on at −12 dB, and after that at your last level.
- **Listening summary:** **⋯ → Level history** now has a **Listening summary**. It shows how long each output played sound today and how long it was loud, with totals for the last 7 days. If an output has been loud for over an hour today, it suggests a break or a **Volume limit**. **Count as loud above** sets what counts as loud: −20, −15, −10 or −6 dB. It counts while Sleekmeeter is open and Level history is on, is saved on this PC only, and has its own switch and a **Clear summary** button.
- **Scenes keep the Sound tab:** saving a scene now includes each channel's **EQ preset**, **Steadier volume** and **Volume limit**, and loading the scene puts them back. The scene preview says when they will change.
- **Mic clean-up is ready sooner:** when Sleekmeeter starts, your mic's clean-up is ready about half a second sooner.

**Your apps**
- **Your apps' own icons:** apps show their own icon instead of a coloured letter in the app chips on each input, in the apps tray and in the **Apps** window. Sleekmeeter remembers each icon once it has seen the app running, so it stays after the app closes and after a restart. Many programs, like VLC, have their icon before they ever run, because they told Windows where they're installed. A Store app such as Photos shows its letter until it has run once.
- **App icons on the overlay and tray panel:** when you change the level of an input you've assigned apps to, the volume overlay shows that app's icon, for example Spotify on Music or Discord on your chat input. The tray volume panel shows it too. The app playing comes first, then one that's running. To turn them off, untick **Show the app's icon for an input you've assigned apps to** under **Settings → Appearance & layout → Volume overlay** or **Tray volume panel**.
- **See where an app is actually playing:** changing an app's output in **Apps → Volumes** now checks playback and offers **Undo**, and each row says when Windows is still playing the app somewhere else. The output list shows your channel names, such as Game, Media or Music, and updates when you rename a channel. Outputs outside the mixer keep their Windows device names.
- **Retry now for apps that don't move:** some apps, many games among them, keep playing on their old channel after you assign them a new one. When that happens, the message offers **Retry now**. It briefly switches Windows' sound output to another device and back, so apps that follow Windows' output reopen their sound on the channel you chose. Other apps on Windows' output may skip for a moment, and your calls device isn't touched. If the app still doesn't move, Sleekmeeter tells you to restart it. In **Apps → Saved assignments**, **Put it back** is now **Retry now** and works the same way.
- **All Voicemeeter inputs in app assignments:** on Potato with the VAIO extension, the virtual inputs (6, 7 and 8) were missing from **Choose an input** if their Windows devices had been renamed. Sleekmeeter now recognises each Voicemeeter input whatever its device is called. Assigning an app to a Cable A input also works now when Voicemeeter shortens the cable's device name, and with 16-channel cables.
- **Assignments to a device that's gone:** if an app was assigned to a playback device Windows no longer has, often after reinstalling a virtual cable driver, the **Apps** window said "Saved · waiting for audio". It now says the device no longer exists and asks you to assign the app to an input again.
- **The apps tray reacts straight away:** new apps appear in the tray as soon as they open sound or a device comes or goes, and the tray looks again when you switch back to Sleekmeeter.

**Tray panel and overlay**
- **Mic clean-up in the tray panel:** the tray volume panel shows whether mic clean-up is on and whether it runs on NVIDIA or the CPU. Its buttons switch clean-up off and on and swap the engine. With more than one mic cleaned up, the row says **Mic clean-up · all mics**, because its buttons switch them all. To hide it, untick **Show mic clean-up in the panel** under **Settings → Appearance & layout → Tray volume panel**.
- **See who's talking in Discord:** with Discord linked, turn on **Show who's talking in Discord in the panel** under **Tray volume panel**, or **Show who's talking in Discord on screen** under **Volume overlay**. Your own speech shows as **You**. The on-screen badge can appear alongside volume notices. Names now clear when Discord says someone stopped talking or left the channel, so long speech stays visible. Discord talk-over ducking still only follows other people.
- **Pick tray channels in Settings:** a channel checklist under **Appearance & layout → Tray volume panel** picks inputs and outputs in one place, with a preview that updates as you change the channels, layout or size.
- **The tray panel can reopen at startup:** turn on **Reopen the panel on startup if it was open when Sleekmeeter quit**. The panel also remembers its size and fits the channels you show at the size you picked, including four columns at 60%.

**Lighter on your PC**
- **CPU noise removal uses about half the CPU:** RNNoise now takes about 26 µs per 10 ms of audio instead of 55 µs. Sleekmeeter's own mic processing, level riding, the speech check for ducking, loudness and the spectrum analyzer are just as fast now.
- **Animated themes use much less CPU:** with **Theme motion** on **Full**, Halo uses about a third of the CPU it did, and Glass, OLED and Terminal about half to two thirds. Halo's beam, Glass's rainbow rim and sheen, OLED's sweep, Neon's floor and Terminal's scanline are now moved by the graphics card. They should look the same as before. One small change: in Halo, Glass and Abyss, a muted **Mute** button now breathes by fading slightly instead of its glow growing and shrinking.
- **Meters cost less:** the glow on meters in Halo, Glass, Neon, OLED, Overclock and Abyss is now drawn once instead of about 60 times a second. Muted meters cost less too, and on 144 Hz and faster screens the mixer only does work when a meter update is due. While another window is in front, for example a game with the mixer on a second screen, meters draw 30 times a second instead of 60, which still shows every level.
- **Lighter while Settings or a tool is open:** the mixer behind an open window pauses its meters and theme effects until you close it. Meters inside Settings and the tools keep working.
- **Lighter dialogs:** in Graphite, Halo, Nordic, Abyss, Riso, Aero and Bubblegum, Settings and other windows no longer blur the mixer behind them. On some PCs that blur caused a buzz or hiss in the speakers. The mixer behind is now dimmed a little more instead.
- **The volume overlay uses less memory:** while it's hidden, it keeps its memory low. With the overlay switched off in **Settings → Appearance & layout → Volume overlay**, it isn't loaded at all, which saves about 60 MB. Switch it back on and it's ready again within a few seconds.
- **Less work in the background:** background checks wake up less often, and Instant replay, Stream loudness, Discord, Sleekmeeter Remote, MIDI, and webhooks and MQTT no longer keep checking whether you've switched them on while they're off. While faders, fades or ducking move, the mixer only updates what actually changed. A slow job, like the talking-while-muted check, no longer holds up the meters and ducking.
- **Performance window:** **Settings → System & backup → Performance** (or **Performance** in Quick Actions, Ctrl+K) shows live how long Sleekmeeter's background work takes, its own CPU and memory, any passes that ran late, and how often it looks up app sessions. While NVIDIA's clean-up runs, it also shows **NVIDIA clean-up** memory, **NVIDIA GPU use**, **Late NVIDIA clean-up frames**, and whether Sleekmeeter is easing off the GPU. **Copy report** puts it all on the clipboard for a bug report.
- **Fewer, safer settings saves:** most changes are now saved together within a second instead of one by one. Saves that change nothing are skipped, and two saves can no longer write the file at the same moment.
- **Steadier through crashes:** if part of the meter loop or a background job crashes, it's logged and the next pass carries on, so meters and ducking keep running without a restart.

**Settings and tools**
- **Tools in Settings:** a new **Tools** category lists every tool with what it does and a button to open it: microphone tools, mixing and routing, set up and network, and troubleshooting. **Search settings…** finds them, and they're translated into every language Sleekmeeter has.
- **Settings, reorganised:** **Mixer & devices** is now two categories. **Mixing** has linked fader groups, smooth fades and talk-over ducking. **Audio devices** has the device and sleep options, plus **Output profiles…** and **Device fallbacks…**. In **Microphone**, **Clean-up and plugins** now comes first and is open straight away. **Performance** has its own section in **System & backup**.
- **Hide the Game / Chat button:** **Settings → Appearance & layout → Mixer layout → Game / Chat button** can show it always (as before), only once Game / Chat is set up, or never. Game / Chat stays in the **⋯** menu and Quick Actions.
- **Diagnose distorted audio:** **Copy audio report** in **Check my setup** copies your devices, sample rates, buffers, channels, app routes and recent audio events, with passwords and keys left out. In the **Crackle doctor**, **Compare with healthy audio** saves a healthy baseline and shows what changed since. **Capture report and restart** keeps the report before restarting the audio engine. Restarts you make yourself now show in **Audio Event History**.
- **Your Voicemeeter version in Check my setup:** the **Voicemeeter** line shows which edition and version you're running. If it's newer than the newest one Sleekmeeter has been tested with, it says so and asks you to include the version if you report a problem. **About** also shows a build ID.
- **Recent Quick Actions:** open **Ctrl+K** with an empty search to see your last few actions at the top.
- **Auto output profiles switch back:** when an output profile with **Auto** on switched because its headset connected, unplugging the headset now goes back to the profile you had before. This doesn't happen if you changed outputs in the meantime.
- **A recovery copy before restoring a backup:** Sleekmeeter now waits for Voicemeeter to finish saving your current setup before it loads the backup you picked. If that copy can't be saved, the restore stops.
- **Clickable setup links:** the Discord Developer Portal, the Voicemeeter and VB-Audio download pages, the Sleekmeeter Remote address and the OBS overlay address now open in your browser. In **Settings → Connected apps → Discord**, **Copy redirect URL** copies `http://localhost` for the setup.
- **Close it from a script:** running `sleekmeeter.exe --quit` closes a running Sleekmeeter cleanly, for example before a game launcher or a backup script. If Sleekmeeter isn't running, it doesn't start it.

**Updates and Voicemeeter**
- **Updates in protected folders:** if you installed Sleekmeeter in a folder that needs administrator rights to change, such as `C:\Program Files`, the in-app update didn't work unless you ran Sleekmeeter as administrator. Now Windows asks for permission while the update installs, and Sleekmeeter then starts again as usual. This also works for the portable version in a protected folder, which before only pointed you to the download page. In your own user folder, the default, updates still install without asking. The update menu tells you before you start when Windows will ask.
- **Voicemeeter starts hidden:** with **Start Voicemeeter if it isn't running** and **Hide Voicemeeter's own window when it starts** both on, Sleekmeeter now starts Voicemeeter hidden in the tray. Voicemeeter 3.1.3.2 and later showed its window for a moment at startup. If Voicemeeter can't be started this way, Sleekmeeter starts it as before and hides the window once it connects.

**Stream Deck (plugin 0.23.0.1)**
- **Noise removal engine** key: swaps a mic's noise removal, or every mic's, between NVIDIA RTX and CPU · RNNoise, and shows which one is in use.
- **Volume limit** key: switches the volume limit on a channel off and back on, and shows its level, or **NO LIMIT** when it's off. The first time it switches on at −12 dB, and after that at your last level.
- **App icons on channel dials and Mute keys:** a channel dial or **Mute** key for an input you've assigned apps to shows the app's icon in place of its small channel symbol, for example Spotify on Music. While the channel is muted, it shows the muted speaker as before.
- To get these, install the plugin again from **Settings → Controls & remote → Stream Deck**. Your keys and dials stay as they are.

## 0.23.0-beta.9
This test version shows your apps' own icons across Sleekmeeter and on the Stream Deck, can update Sleekmeeter wherever you installed it, and shows which Voicemeeter you're running.

- **App icons everywhere:** apps now show their own icon instead of a coloured letter: in the app chips on each input, in the apps tray, and in the **Apps** window. Sleekmeeter remembers each app's icon once it has seen it running, so it stays after the app closes and after a restart. Many programs, like VLC, have their icon even before they run, because they told Windows where they're installed. A Store app such as Photos shows its letter until it has run once.
- **App icons in the tray volume panel:** like the volume overlay, an input you've assigned apps to shows the app's icon in the panel, for example Spotify on Music. The app playing comes first, then one that's running. To turn this off, untick **Show the app's icon for an input you've assigned apps to** under **Settings → Appearance & layout → Tray volume panel**.
- **Assignments to a device that's gone:** if an app was assigned to a playback device Windows no longer has (often after reinstalling a virtual cable driver, which gives it a new ID), the **Apps** window said "Saved · waiting for audio", as if all was well. It now says the device no longer exists and asks you to assign the app to an input again.
- **Updates in protected folders:** if you installed Sleekmeeter in a folder that needs administrator rights to change, such as `C:\Program Files`, the in-app update didn't work unless you ran Sleekmeeter as administrator. Now Windows asks for permission while the update installs, and Sleekmeeter then starts again as usual. This also works for the portable version in a protected folder, which before only pointed you to the download page. In your own user folder, the default, updates still install without asking. When an update will ask for permission, the update menu says so before you start.
- **Your Voicemeeter version in Check my setup:** the **Voicemeeter** line now shows which edition and version you're running. If it's newer than the newest one Sleekmeeter has been tested with, it says so, and asks you to include the Voicemeeter version if you report a problem.

**Stream Deck (plugin 0.23.0.1)**
- **App icons on channel dials and Mute keys:** a channel dial or **Mute** key for an input you've assigned apps to shows the app's icon in place of its small channel symbol, for example Spotify on Music. While the channel is muted, it shows the muted speaker as before. To get the new plugin, install it again from **Settings → Controls & remote → Stream Deck**. Your keys and dials stay as they are.

## 0.23.0-beta.8
This test version shows your apps' own icons on the volume overlay and keeps Voicemeeter's window out of sight when Sleekmeeter starts it.

- **App icons on the volume overlay:** when you change the level of an input you've assigned apps to, the overlay now shows that app's own icon, for example Spotify on Music or Discord on your chat input. If several apps are assigned, the one playing on that input comes first, then one that's running. If none of them is running, the input keeps its own icon. To turn this off, untick **Show the app's icon for an input you've assigned apps to** under **Settings → Appearance & layout → Volume overlay**.
- **Voicemeeter starts hidden:** with **Start Voicemeeter if it isn't running** and **Hide Voicemeeter's own window when it starts** both on, Sleekmeeter now starts Voicemeeter hidden in the tray. Voicemeeter 3.1.3.2 and later showed its window for a moment at startup, before Sleekmeeter could hide it. If Voicemeeter can't be started this way, Sleekmeeter starts it as before and hides the window once it connects.

## 0.23.0-beta.7
This test version fixes missing inputs when you assign apps, makes dialogs lighter on some themes, and makes sure Stream Deck users are offered the new keys from 0.23.0-beta.6.

- **All Voicemeeter inputs in app assignments:** on Potato with the VAIO extension, the virtual inputs (6, 7 and 8) were missing from **Choose an input** if their Windows devices had been renamed. Sleekmeeter now recognises each Voicemeeter input whatever its device is called. This also applies to the VAIO extension's inputs on the hardware channels.
- **Lighter dialogs:** in the Graphite, Halo, Nordic, Abyss, Riso, Aero and Bubblegum themes, Settings and other windows no longer blur the mixer behind them. The blur was redrawn every time the mouse moved over a button, and on some PCs that could cause a buzz or hiss in the speakers. Instead, the mixer behind is now dimmed a little more.

**Stream Deck (plugin 0.23.0.0)**
- The **Noise removal engine** and **Volume limit** keys from 0.23.0-beta.6 came in a plugin that was still numbered 0.22.0.0, so Sleekmeeter didn't offer it to anyone who already had 0.22.0.0. The plugin is now 0.23.0.0. To get the new keys, install the plugin again from **Settings → Controls & remote → Stream Deck**. Your keys and dials stay as they are.

## 0.23.0-beta.6
This test version keeps your voice steady in heavy games, brings speaker echo removal to any PC, and adds ear protection, a listening summary and a quick way to hear how you sound.

- **Echo removal eases off the GPU too:** in 0.23.0-beta.5, noise removal moved to **CPU · RNNoise** when a game left NVIDIA too little of the graphics card. But speaker echo removal stayed on NVIDIA and kept falling behind, so your voice could still sound robotic. Now, if frames are still late a few seconds after noise removal moves, speaker echo removal moves to the CPU too. Room echo removal has no CPU version, so it pauses. Both come back once the graphics card has been under 85% use for 30 seconds. A mic with only echo removal eases off straight away. The volume overlay says so, and **Check my setup** and **Audio Event History** include it.
- **Speaker echo removal on the CPU:** **Remove my speakers from this mic** no longer needs an NVIDIA graphics card. Under the new **Echo removal engine**, choose **NVIDIA RTX** or **CPU · WebRTC**. The CPU option works on any PC and uses no GPU. **Check my setup** has a new **Speaker echo removal** line. It says where echo removal runs, or warns when it's set up but not running. Mic presets keep the echo removal engine. A preset that uses NVIDIA echo removal falls back to the CPU on a PC without it.
- **See what's running right now:** while Sleekmeeter eases off the GPU, **Settings → Microphone** shows a note under **Noise removal engine** saying what has moved or paused. Your saved choice stays as it is, so the engine no longer looks as if it didn't switch. **Performance** shows it too, under **Easing off the GPU**. The option is now called **When a game leaves NVIDIA too little of the GPU, ease off it until it has room again**. It now shows for any mic that uses NVIDIA's effects, including room echo removal and speaker echo removal.
- **Keep mic clean-up off the GPU for a game:** a **Scenes → Switch automatically** rule can now choose **Mic clean-up: keep it off the GPU**. While that game runs, noise removal and speaker echo removal run on the CPU from the start. They go back to NVIDIA when the game closes.
- **Switch the noise removal engine from anywhere:** a new **Noise removal: NVIDIA or CPU** action swaps the engine from a shortcut, MIDI or Sleekmeeter Remote, for one mic or every mic. The volume overlay shows which engine is now in use.
- **The Go-live check watches the GPU:** with NVIDIA's mic clean-up on, the **Go-live check** warns when the graphics card is already full, or when the clean-up fell behind in the last couple of hours. The warning has a **Switch to CPU · RNNoise** button.
- **Mic clean-up in the tray panel:** the tray volume panel now shows whether mic clean-up is on and whether it runs on NVIDIA or the CPU. Its buttons switch clean-up off and on and swap the engine. With more than one mic cleaned up, the row says **Mic clean-up · all mics**, because its buttons switch them all. To hide it, untick **Show mic clean-up in the panel** under **Settings → Appearance & layout → Tray volume panel**.
- **Volume limit to protect your ears:** each output's and input's **Sound** tab has a new **Volume limit**, from **Loud (−6 dB)** to **Very quiet (−24 dB)**. Nothing goes over the level you pick, so a jump scare or a friend shouting into their mic can't blast your headphones. Anything quieter is left alone. It looks 1 ms ahead, so sudden peaks are turned down smoothly without crackle, and it adds 1 ms of delay. While it's on, the **Sound** tab says how far it's turning the sound down. If that's 10 dB or more, it warns you to turn the game or app itself down instead. A new **Volume limit on or off** action switches it from a shortcut, MIDI or Sleekmeeter Remote. The first time it switches on at −12 dB, and after that at your last level.
- **Scenes keep the Sound tab:** saving a scene now includes each channel's **EQ preset**, **Steadier volume** and **Volume limit**, and loading the scene puts them back. The scene preview says when they will change.
- **Listening summary:** **⋯ → Level history** now has a **Listening summary**. It shows how long each output played sound today, how long it was loud, and totals for the last 7 days. If an output has been loud for over an hour today, it suggests a break or a **Volume limit**. The summary counts while Sleekmeeter is open and Level history is on. It's saved on this PC only, and has its own switch and a **Clear summary** button. **Count as loud above** sets what counts as loud: −20, −15, −10 or −6 dB. Changing it updates today and the last 7 days straight away.
- **How do I sound?** **Settings → Microphone** can now record four seconds of you talking. **Play without clean-up** and **Play with clean-up** then play the same take at the same loudness, on the headphones or speakers you pick, so you hear what your friends hear. The recording stays in memory and is never saved. It needs mic clean-up running on that mic, so with clean-up off, **Record 4 seconds** is greyed out and says why. If Voicemeeter keeps the headphones you picked to itself (WDM or KS mode), it says so and suggests other headphones or speakers, instead of showing a Windows error code.
- **Auto output profiles switch back:** when an output profile with **Auto** on switched because its headset connected, unplugging the headset now goes back to the profile you had before. This doesn't happen if you changed outputs in the meantime.
- **Close it from a script:** running `sleekmeeter.exe --quit` closes a running Sleekmeeter cleanly, for example before a game launcher or a backup script. If Sleekmeeter isn't running, it doesn't start it.

**Stream Deck (plugin 0.22.0.0)**
- **Noise removal engine** key: swaps a mic's noise removal between NVIDIA RTX and CPU · RNNoise, or every mic's, and shows which one is in use.
- **Volume limit** key: switches the volume limit on a channel off and back on, and shows its level, or **NO LIMIT** when it's off. The first time it switches on at −12 dB, and after that at your last level.
- To get the new keys, install the plugin again from **Settings → Controls & remote → Stream Deck**.

## 0.23.0-beta.5
This test version keeps your voice clear when a game leaves NVIDIA's mic clean-up too little of the graphics card.

- **Warning when your GPU is too busy for NVIDIA's mic clean-up:** when a game uses nearly all of your NVIDIA graphics card, the clean-up can fall behind and your voice can sound robotic or choppy. Sleekmeeter now notices within a few seconds and shows a warning badge on the mic's channel. A message with **Details** pops up once in Sleekmeeter, and the mic's status in **Settings → Microphone** turns amber and says what to do: cap the game's frame rate, lower its graphics settings, or switch **Noise removal engine** to **CPU · RNNoise**. The warning stays for a few seconds after things recover, so it doesn't flicker.
- **An early warning in Settings only:** if the graphics card stays at 95% use or more for a few seconds, the mic's status in Settings warns you ahead of time. You won't get the badge or the pop-up for this, because many games keep the card that busy without your voice suffering.
- **See it over your game:** the volume overlay, which shows over full-screen games, now says when the GPU is too busy for mic clean-up, at most once every 2 minutes. You won't see this when the volume overlay is switched off.
- **Noise removal moves to the CPU by itself:** when NVIDIA's clean-up falls behind, noise removal switches to **CPU · RNNoise** so your voice stays clear. It stays on the CPU for at least a minute. It goes back to NVIDIA once the graphics card has been under 85% use for 30 seconds. If Sleekmeeter can't read the card's use, it goes back after 3 minutes. With **Noise and room echo removal**, room echo removal pauses until then. Room echo removal on its own and speaker echo removal stay on NVIDIA, because they have no CPU version. This is on by default. To switch it off, untick **When a game leaves NVIDIA too little of the GPU, move noise removal to CPU · RNNoise until it has room again** under **Noise removal engine** in **Settings → Microphone**.
- **GPU numbers in Performance:** while NVIDIA's clean-up runs, **Performance** shows **NVIDIA GPU use** and **Late NVIDIA clean-up frames**. That's how many of the mic's frames came back late in the last minute and since start, and how often noise removal moved to the CPU. While noise removal is on the CPU, **Performance** says so too. **Copy report** includes all of these.
- **Mic clean-up in Audio Event History:** the history now records when NVIDIA's clean-up falls behind and when noise removal moves to the CPU and back. A new **Mic clean-up** filter shows just these events. Clicking one opens your mic settings, and **Copy audio report** includes their details.
- **Check my setup** has a new **NVIDIA mic clean-up** line. It says whether the clean-up fell behind in the last 24 hours, how often and how recently, with an **Open mic settings** button.

## 0.23.0-beta.4
This test version makes it easier to check where apps are playing, set up the tray panel, and report audio problems.

- **See where an app is actually playing.** Changing an output in **Apps → Volumes** checks playback and offers **Undo**. If Windows leaves the app on its old device, choose **Retry now** to reopen its audio. Undo during verification cancels the pending retry. Audio Flow shows exact endpoint names and refreshes after reopening. Assigning an app to a regular Cable A input now works even when Voicemeeter truncates its device name.
- **Pick tray channels in Settings.** The channel checklist under **Appearance & layout → Tray volume panel** lets you pick inputs and outputs in one place. The preview updates as you change the selection, layout or size.
- **Discord names stay visible through long speech.** The tray panel and overlay clear a speaker when Discord reports they've stopped or left, or when the connection ends.
- **Diagnose distorted audio.** Copy an audio report in **Check my setup**, or use Crackle Doctor to save a healthy baseline and compare it with current endpoints, routes, sample rates, and buffers. **Capture report and restart** compares and captures before the restart. Audio Event History records manual restarts.
- **App discovery performance.** The Apps window and tray share Windows audio-session reads. Playback choices resolve each mixer input once. The Performance panel shows lookup frequency and timing.
- **Identify a build.** About and audio reports show a build ID so you can distinguish local builds with the same version.
- **Recent Quick Actions.** Open **Ctrl+K** with an empty search to see your last few actions at the top.
- **Release packaging.** Stream Deck and local packages calculate checksums without the PowerShell `Get-FileHash` command. Local packaging restores version files if temporary stamping fails.

## 0.23.0-beta.3
This test version makes Sleekmeeter lighter on your graphics card, CPU and memory, and makes Settings easier to find your way around. Every tool now has a place in Settings.

- **Meters while Sleekmeeter isn't in front:** when another window is in front, for example a game with the mixer on a second screen, the meters draw about 30 times a second instead of 60. Levels arrive 30 times a second, so you still see every one. As soon as you click back into Sleekmeeter, they draw 60 times a second again.
- **Glowing meters cost much less:** in Halo, Glass, Neon, OLED, Overclock and Abyss, the soft glow above each meter is now drawn once and moved with the meter. Before, the graphics card worked out the glow again for every meter about 60 times a second. It looks the same as before.
- **Steadier meters while you use other windows:** Sleekmeeter now asks Windows directly whether its windows are showing, instead of waiting for its own window to answer. A busy moment no longer holds up the meters and ducking.
- **The volume overlay uses less memory:** while it's hidden, it keeps its memory low. With the overlay switched off in **Settings → Appearance & layout → Volume overlay**, it isn't loaded at all, which saves about 60 MB. Switch it back on and it's ready again within a few seconds.
- **Less work while faders move:** while a fader, a fade or ducking is moving, the mixer only updates the names and buttons that actually changed, and Sleekmeeter reads channel and device names from Voicemeeter at most once a second instead of on every change. A name you change in Sleekmeeter still shows straight away.
- **Muted meters cost less:** the greyed-out look of a muted channel's meter is now worked out once instead of on every frame. It looks the same as before.
- **Lighter while Settings or a tool is open:** the mixer behind an open window is blurred, and its meters and theme effects kept moving under the blur, so the graphics card redid the blur on every frame. They now pause until you close it. Meters inside Settings and the tools keep working.
- **Fewer wake-ups in the background:** Sleekmeeter's background checks run 10 times a second instead of 20 while Voicemeeter is running, and twice a second while it isn't. Closing hidden windows to save memory no longer waits on the mixer window either. Instant replay, Stream loudness, Discord, Sleekmeeter Remote, MIDI, and webhooks and MQTT no longer check every second or so whether you've switched them on while they're off. They start as soon as you do. When Sleekmeeter starts, your mic's clean-up is ready about half a second sooner.
- **Hide the Game / Chat button:** **Settings → Appearance & layout → Mixer layout → Game / Chat button** can show it always (as before), only once Game / Chat is set up, or never. Game / Chat stays in the **⋯** menu and Quick Actions.
- **Tools in Settings:** a new **Tools** category lists every tool with what it does and a button to open it: microphone tools, mixing and routing, set up and network, and troubleshooting. **Search settings…** now finds them too, and they're translated into every language Sleekmeeter has.
- **Apps move as soon as you drag them:** some apps, many games among them, used to keep playing on their old channel after you dragged them to a new one, until you restarted them. If an app hasn't moved half a second after you drop it, Sleekmeeter now switches Windows' sound output to another Voicemeeter input and straight back, about a third of a second in all. Apps that follow Windows' output reopen their sound on the channel you chose. Other apps playing on Windows' output may skip for a moment while this happens. Your calls device isn't touched. A few apps choose their device themselves and ignore Windows' output. For those, the message after you drop them now says to restart the app. **Put it back** in the app assignments list works the same way.
- **Settings, reorganised:** **Mixer & devices** is now two categories. **Mixing** has linked fader groups, smooth fades and talk-over ducking. **Audio devices** has the device and sleep options, plus **Output profiles…** and **Device fallbacks…**. In **Microphone**, **Clean-up and plugins** (the noise removal engine and automatic level riding) now comes first and is open straight away. **Performance** has its own section in **System & backup** instead of a button under About.
- **Channel names in Apps → Volumes.** The output dropdown shows your Sleekmeeter channel names, such as Game, Media or Music, and updates when you rename a channel. Outputs outside the mixer keep their Windows device names.
- **Safer app moves.** If Windows only completes part of a temporary output switch, Sleekmeeter tries to restore the default output and the media output independently. The mixer tells you if it couldn't put either one back.
- **A recovery copy before restoring a backup.** Sleekmeeter waits for Voicemeeter to finish saving your current setup before it loads the backup you picked. If the recovery copy can't be saved, the restore stops.
- **Clickable setup links.** Open the Discord Developer Portal, Voicemeeter downloads, Sleekmeeter Remote and the OBS overlay in your default browser. In **Settings → Connected apps → Discord**, **Copy redirect URL** copies `http://localhost` for the OAuth2 setup.
- **The tray panel can reopen at startup.** In **Settings → Appearance & layout → Tray volume panel**, turn on **Reopen the panel on startup if it was open when Sleekmeeter quit**. The panel remembers its measured size and fits the channels you show at the selected scale, including four columns at 60%.
- **See who’s talking in Discord.** With Discord linked, turn on **Show who’s talking in Discord in the panel** under **Tray volume panel**, or **Show who’s talking in Discord on screen** under **Volume overlay**. Your own speech appears as **You**. Discord talk-over ducking still responds to other people. The on-screen badge can appear alongside volume notices and disappears when the channel goes quiet.
- **Mixer checks on pull requests.** Windows CI runs browser smoke tests for Voicemeeter Standard, Banana and Potato. The checks cover channel layouts, routing controls and scene previews.

## 0.23.0-beta.2
This test version moves NVIDIA's mic clean-up into a helper of its own, so its memory is freed when you stop using it. Animated themes and the meters on fast screens also use less CPU.

- **NVIDIA's mic clean-up runs in its own helper:** noise removal, room echo removal and speaker echo removal on your NVIDIA GPU now run in a separate Sleekmeeter process. If you switch them off or move to **CPU · RNNoise**, the helper closes 10 seconds later. The roughly 400 MB that NVIDIA's runtime uses goes with it. Before, that memory stayed in use until you restarted Sleekmeeter.
- **A crash in NVIDIA's code no longer affects the rest of Sleekmeeter:** if NVIDIA's clean-up crashes, your mic carries on uncleaned for a moment while the helper starts again, and each mic sets itself up again by itself. The same happens for a moment if the clean-up runs late. If the helper stops 3 times in 2 minutes, NVIDIA's clean-up pauses and tries again 2 minutes later. Your mic keeps working without it in the meantime, and the mic's status in Settings says what's happening.
- **Performance window:** while NVIDIA's helper is running, **Performance** shows its memory as **NVIDIA clean-up**, and **Copy report** includes it.
- **Animated themes use much less CPU:** with **Theme motion** on **Full**, Halo uses about a third of the CPU it did, and Glass, OLED and Terminal about half to two thirds. Halo's beam, Glass's rainbow rim and sheen, OLED's sweep, Neon's floor and Terminal's scanline are now moved by the graphics card instead of being redrawn about 60 times a second. They should look the same as before. One small change: in Halo, Glass and Abyss, a muted **Mute** button now breathes by fading slightly instead of its glow growing and shrinking, so the graphics card can do that too.
- **Meters on fast screens:** on 144 Hz and faster screens, the mixer no longer does a frame's work on every screen refresh while it waits for the next meter update. It now draws the meters about 60 times a second and asks for a frame only when one is due. This helps every theme.

## 0.23.0-beta.1
This test version is about speed and staying steady. Most of the changes work in the background, and you can see their effect in the new Performance window.

- **Performance window:** **Settings → System & backup → About → Performance…** (or **Performance** in Quick Actions, Ctrl+K) shows live how long Sleekmeeter's background work takes. You see the meter loop part by part, the background jobs, settings saves, and Sleekmeeter's own CPU and memory use. It shows what's happening now (the last 10 to 20 seconds) and the slowest moment since Sleekmeeter started, and counts any pass that ran late. **Copy report** puts it all on the clipboard for a bug report. If passes run late, a short summary also goes in the log every 10 minutes.
- **CPU noise removal uses about half the CPU:** the code that handles every block of audio is now built for speed instead of size. RNNoise now takes about 26 µs per 10 ms of audio instead of 55 µs. Sleekmeeter's own mic processing, level riding, the speech check for ducking, loudness and the spectrum analyzer are built the same way.
- **Smoother meters while the PC is busy:** the meter loop used to ask Windows whether each window was showing four or five times on every pass, and it had to wait for each answer. It now checks at most four times a second, and again straight away whenever a window opens, closes, hides or is minimised.
- **Slow jobs no longer hold up the meters and ducking:** the **Talking while muted** check, the stream output check, **Music off stream**, finishing a mic level audition, and hiding the volume overlay and Voicemeeter's window now run in their own background loop. If any part of either loop crashes, it is logged and the next pass carries on, so the meters and ducking keep running without a restart.
- **The apps tray reacts straight away:** Sleekmeeter now tells the mixer as soon as an app opens sound or a device comes or goes, so new apps appear in the tray at once. The tray also checks again when you switch back to the Sleekmeeter window. Because of this, it only checks for apps starting or stopping playback every 3 seconds instead of every 1.5. Mic clean-up warnings also update as soon as something changes, instead of being checked every 2.5 seconds.
- **Fewer, safer settings saves:** most changes, including shortcuts, Stream Deck dials, the Discord sign-in and **Music off stream**, are now saved together within a second. Before, each change wrote settings.json straight away, sometimes from the meter loop while other jobs waited. Saves that change nothing are skipped, and two saves can no longer write the file at the same moment.

## 0.22.0
Everything since 0.21.3. Sleekmeeter is now much lighter on your GPU and CPU, and adds a spectrum analyzer, VBAN network audio, Discord, webhooks and MQTT, setup templates, CPU noise removal, six new themes and Stream Deck plugin 0.22.0.0.

**New tools**
- **Spectrum analyzer:** **⋯ → Spectrum analyzer…** shows live which frequencies make up a Voicemeeter output, a mic or anything a playback device plays, from 20 Hz to 20 kHz. It has peak hold, **Freeze**, and shows the frequency and level under the pointer. Use it to find hum, rumble, boom and harsh S sounds. It only listens while it's open, and nothing is recorded.
- **VBAN network audio:** **⋯ → VBAN network audio…** lists Voicemeeter's incoming and outgoing VBAN streams. You can switch them on, rename them, and set their address, port, sample rate and which input or output they use. **Quick setup** sends an output to another PC (or receives one) in one step. **Control another PC** sends Voicemeeter commands to a second PC, and saved commands can run from a shortcut, MIDI, the Stream Deck or MQTT (action **Send a VBAN command**).
- **Setup templates:** **⋯ → Setup templates…** has ready-made routing for Gaming + Discord, Streamer + Discord, a podcast with two mics, the gaming PC of a dual-PC stream, and a console with PC chat. You pick which of your channels plays each part and see every change before it's made. Your Voicemeeter setup is backed up first. **Save as a template…** saves your own routing, names, levels, icons and colours (never your devices) as a small file to share, and **Open a template file…** applies one someone shared.
- **Back from sleep:** a few seconds after the PC wakes from sleep or hibernation, Sleekmeeter restarts Voicemeeter's audio engine, so audio doesn't come back silent or crackly. If **Keep Windows sound on Voicemeeter** is on, it also puts Windows' sound back on Voicemeeter. This is on by default. Change it or the wait time in **Settings → Mixer & devices → Audio devices**.
- **My sound just cut out:** this button in **Audio Event History** (and in **Check my setup**) explains in plain words what changed in the last two minutes, for example an app moved, a device switched, Voicemeeter restarted or a Bluetooth headset dropped to call quality. If nothing changed, it says so and offers the Crackle doctor.
- **Move your complete setup:** **Export complete setup…** in **Settings → System & backup → Backups** saves your settings, scenes, plugin state and presets, Voicemeeter's current setup and soundboard clips in one file. **Import complete setup…** shows what's compatible and lets you map devices before anything changes. It also keeps a backup to go back to. Shortcuts, automatic scene rules, plugins and remote controls stay off until you turn them on.
- **Partial scenes:** when you save a scene, tick **Save selected controls only** to keep just some channels and some kinds of control: levels, mutes, routes or mic processing. Loading it changes only those, and the preview shows exactly what will change. Existing scenes still restore your whole setup.
- **Languages:** **Settings → System & backup → Language** shows the main window, menus and Settings headings in Deutsch, Français, Español, Português (Brasil) or 日本語, or follows Windows. Anything not yet translated stays in English. A `lang\<code>.json` file next to your settings adds or corrects words.

**Connected apps**
- **Connected apps:** a new Settings category holds **OBS Studio**, **Twitch chat commands**, **Discord**, and **Webhooks and MQTT**.
- **Discord:** **Settings → Connected apps → Discord** links to the Discord app on this PC. Discord requires a Discord application of your own, and the steps are in Settings. Once linked, Sleekmeeter sees your voice channel, who's talking, and whether you're muted or deafened. Talk-over ducking can turn the game down while a friend talks, your mic's Mute button can mute you in Discord too, and a header badge shows when Discord has you muted or deafened. Shortcuts, MIDI and the Stream Deck can switch Discord's mute and deafen.
- **Webhooks and MQTT:** **Settings → Connected apps → Webhooks and MQTT** can tell other apps and devices when you go live or stop, start or stop recording, mute or unmute your mic, start or end Be right back, load a scene, join Discord voice, or when the PC wakes up. It sends these as webhooks (JSON, or a message for a Discord channel) and as retained MQTT topics. Home Assistant finds Sleekmeeter's sensors by itself. With **Accept commands** on, it can mute your mic, switch Be right back or run any shortcut action. This is handy for an on-air light.
- **Your mic:** a single **Your mic** choice at the top of **Settings → Microphone** sets which channel Discord's mute follows and which one webhooks and MQTT report.
- **OBS link waits quietly:** while OBS isn't open on this PC, Sleekmeeter waits for it instead of trying every 3 seconds. If OBS doesn't answer, it slows down to trying once a minute.
- The Discord client secret and sign-in, webhook addresses and the MQTT password are never put in a settings backup or a complete setup export.

**Mic and ducking**
- **CPU noise removal:** **Settings → Microphone → Clean-up and plugins** now offers a **Noise removal engine**. **CPU · RNNoise** works on any PC, needs no NVIDIA card or download, uses very little, and is the better pick while you game. It's the default for new mics. **NVIDIA RTX** is still there. Strength works with both, and **Hold to hear it without** stays in sync. Needs Voicemeeter at 48 kHz.
- **Automatic mic level riding:** in the same place, this keeps your speaking level steady as you lean in or away from the mic, without moving the fader. It only adjusts while you talk, stays within the target, maximum boost, maximum reduction and speed you set, and works before your plugins. Needs 48 kHz.
- **Voice-aware ducking:** turn on **Detect speech before turning audio down** in **Settings → Mixer & devices → Talk-over ducking**, so a cough or your keyboard doesn't duck your music. You can set **Speech confidence** and the fade-down, hold and fade-back times. If speech detection isn't available, ducking lets go rather than guessing. Ducking can also start when a friend talks in your Discord voice channel.
- **Less mic delay with NVIDIA's clean-up:** Sleekmeeter now holds back 2 ms instead of 6 ms for timing on mics without plugins. It still holds back more by itself if audio ever drops out, and mics with plugins keep 6 ms.
- **Settings shows the real delay:** NVIDIA's AI holds the sound back about 70 ms by itself, which Settings didn't count before. It now includes that and suggests CPU noise removal, which adds much less.
- When mic clean-up needs 48 kHz but your Main output (A1) isn't running, the message now says to check A1 instead of sending you to Voicemeeter's sample rate setting.

**Apps and routing**
- **Discord voice follows drag-and-drop:** dragging Discord onto a mixer input now moves its voice and call audio too, not just its other sounds, so friends come out of the channel you dropped it on. For this to work, leave Discord's own **Output Device** on **Windows Default**.
- **The apps tray shows where a dropped app plays:** after you drop an app onto a channel, Sleekmeeter checks with Windows. It tells you whether the app is now playing through that channel, waiting for the app to play sound, or still playing on another device. An **Undo** button puts its previous assignment back. These messages now sit above the apps tray instead of behind it.
- **Check audio route:** click or right-click an app in the apps tray and choose **Check audio route** to open **Apps → Audio Flow** with that app selected. It shows where the app is set to play next to where Windows is actually playing it.
- **Saved assignments follow live playback:** **Audio Flow** and **Saved assignments** now go by the sound an app is playing right now, not by old sessions left on a device it used before. They tell you when Windows is still playing an app on another device, or playing it there as well. **Put it back** moves the app back to where you assigned it.
- **Move assignments when a channel's device changes:** if an input you've assigned apps to gets a different device, **Saved assignments** says so, and **Move assignments to new device** moves all its apps across in one go. Until you do, their chips in the apps tray show **Device changed**.
- **App routes apply the moment an app opens sound**, instead of up to 3 seconds later, and without starting PowerShell each time.
- Fixed: routed apps (such as VLC sent to a cable) cutting out for a moment about a second after they started playing. Sleekmeeter now leaves an app alone when Windows already has it on the right device.
- Fixed: a route Windows refused being retried every 3 seconds forever.
- **Cleaner channel tops:** the app-list button no longer sits on the corner of every channel that has apps routed to it. Hovering a channel still shows its apps, and the button to keep the list open appears only while you hover over the channel or tab into it.

**Settings and menus**
- **Settings, reorganised:** **Your mic** and **Talking while muted** are now in **Microphone**. **Talking while muted** moved there from Going live because it helps in calls too. **Channel buttons**, **Extra outputs** and **Channel arrangement** are now one **Mixer layout** section in **Appearance & layout**, with **Focused mixer**, **Show / hide all device names**, **Reset channel order** and **Reset the layout** beside them. **Backup and layout** is now **Backups**, and **Language** is in **System & backup**. Nothing was removed, and search finds everything where it now lives.
- **Tidier ⋯ menu:** **Set up** (Setup guide, Setup templates, VBAN) is now separate from **Audio troubleshooting**, which gains **Spectrum analyzer…**. Settings no longer repeats tools that live elsewhere (Game / Chat balance, Personal / Stream mix, Device fallbacks, Guided audio test). You'll find them, and many more tools, in **Quick Actions** (Ctrl+K).
- **Clear all solos** is now a header button that appears only while an input is soloed. Level history's on/off switch is now at the top of the **Level history** window, and both Mic Chain buttons are called **Mic Chain…**.
- Talk-over ducking settings now ask who talks first and put the speech check last. The two options that restart the audio engine sit together.
- **Sleekmeeter Remote: Who can connect:** choose phones and tablets on this network, this PC only, or the network but only this PC while Windows calls the network Public. Connections from outside your own network are always refused, and Sleekmeeter warns you when Windows calls your network Public.
- **The updater understands test versions**, so a test version moves on to the full release when it's out.

**Themes**
- **Six new themes:** **Graphite** (calm, modern charcoal, now the default), **Halo** (an eclipse ring over near-black, smoked-glass cards and fader caps that are rings of light), **Abyss** (the deep sea at night, with meters that glow in each channel's colour and marine snow drifting down), **Nordic** (sage wool-felt channels, linen keys and oak knobs), **Aero** (glossy glass over a bright sky and green hills) and **Riso** (a risograph-printed zine with halftone meters and sticker faders). Each comes with its own logo, mini mode, tray panel and volume overlay look.
- **Remade themes:** **OLED black** is pure black with a single hairline around each channel that lights up in the channel's colour. **Glass** is brighter and more colourful. **Overclock** has carbon fibre and RGB light pipes. **Neon** is now neon signs on a brick wall with warm sign-coloured meters, and its signs dim to bare tubes while Sleekmeeter isn't the window in front.
- **Retired themes:** Console, Peaches & Cream, Greenhouse, Cassette, Darkroom and Groovy are gone, and anyone using one moves to the closest theme. Console goes to Graphite, Peaches & Cream to Bubblegum, Greenhouse, Cassette and Groovy to Nordic, and Darkroom to Riso. There are 15 themes in all.
- **Easier-to-read themes:** a channel name a little too long for its strip now shrinks slightly before it's cut short. Arcade's B1 no longer looks like D1, and Block has a clear 0 dB mark. Fixed text you couldn't read: the Sleekmeeter Remote addresses and bus tags in Block, "Connected to OBS" on light themes, and white text on pale pressed keys in Transit.

**Lighter on the GPU and CPU**
- **Theme motion is Off by default.** If you had already picked Subtle or Full, you keep it. Subtle now only uses cheap effects, and effects that redraw every frame (Glass's spinning rim, Transit's trains, OLED's sweep, Neon's floor, Terminal's scanline) are Full only.
- **Theme effects pause while Sleekmeeter isn't the window in front**, so a game or stream gets the GPU. The meters keep moving.
- **Meters draw at most about 60–80 times a second**, even on 144 Hz and faster screens, and stop drawing while the window is hidden. The "online" light only pulses with Full motion, and the tray volume panel is only see-through when its Opacity is below 100%.
- **Hidden windows free their memory:** the mixer and the tray panel close 20 seconds after you hide them and open again in about a second.
- **Quieter in the background:** with every window hidden, Sleekmeeter checks Voicemeeter 10 times a second instead of 30. Device changes now come from Windows instead of Sleekmeeter re-reading every device every couple of seconds.

**Stream Deck (plugin 0.22.0.0)**
- **New keys:** **Discord mute** (or deafen), the **Go-live check** (shows ALL GOOD, what to check, or ON AIR while OBS streams), **Stream loudness** in LUFS against your target, **Theme**, and **Fix my audio** or a plain engine restart.
- **Load scene** can go to the **Next** or **Previous** scene, and lights up while its scene is loaded. The **Mute mic** key flashes while you talk into a muted mic.
- **Ducking dial:** a new dial sets how far talk-over ducking turns things down. Press it to switch ducking on or off.
- Hold a channel dial down while you turn it for fine 0.1 dB steps. Its press now happens when you let go, and only if you didn't turn it.
- To get these, install the plugin again from **Settings → Controls & remote → Stream Deck**.

**Reliability**
- **Settings can no longer be wiped by a crash or power cut during a save.** The previous good copy is kept as `settings.last-good.json`. A damaged `settings.json` is kept under a new name, and the last good settings are used instead of the defaults.
- A crash in one background job no longer takes the whole app down with it.
- The Windows folder picker and the default-output fix no longer start PowerShell.

## 0.22.0-beta.6
- **Discord voice follows drag-and-drop:** dragging Discord onto a mixer input now moves its voice and call audio too (Windows' communications route), not just its other sound, so friends come out of the channel you dropped it on. Leave Discord's own **Output Device** on **Windows Default** for this to work.
- **Apps tray shows where a dropped app plays:** after you drop an app onto a channel, Sleekmeeter checks with Windows and tells you whether it's now playing through that channel, waiting for the app to play sound, or still playing on another device. An **Undo** button puts its previous assignment back. These messages now appear above the apps tray instead of behind it.
- **Check audio route:** click or right-click an app in the apps tray and choose **Check audio route** to open **Apps → Audio Flow** with that app selected. It shows the app's saved destination next to where Windows is actually playing it.
- **Audio Flow and Saved assignments follow live playback:** they now go by the sound an app is playing right now, not old sessions left on a device it used before. **Saved assignments** tells you when Windows is still playing an app, or also playing it, on another device.
- **Move assignments when a channel's device changes:** if an input you've assigned apps to gets a different device, **Saved assignments** says so and **Move assignments to new device** moves all its apps across in one go. Their chips in the apps tray show **Device changed** until you do.

## 0.22.0-beta.5
- **Settings, reorganised:** **Your mic**, the one choice Discord and the webhooks follow, is at the top of **Microphone**, next to **Talking while muted** (moved from Going live, since it helps in calls too). **Channel buttons**, **Extra outputs** and **Channel arrangement** are now one **Mixer layout** section in **Appearance & layout**, with **Focused mixer**, **Show / hide all device names**, **Reset channel order** and **Reset the layout** beside them; **Backup and layout** is now **Backups**, and **Language** moved to **System & backup**. Level history's on/off switch is now in the **Level history** window itself, **Clear all solos** is a header button that appears only while an input is soloed, and both Mic Chain buttons are called **Mic Chain…**. Nothing was removed; search finds everything where it now lives.
- **Easier-to-read themes:** a channel name that's a little too long for its strip now shrinks slightly before it's cut short, so Neon, Riso, Block, Arcade and Terminal show *Headphones* and *Stream mix* in full. Arcade's routing buttons use a font where B1 no longer looks like D1, Block's 0 dB mark is a clear black line, Nordic's Mute is lingonberry red instead of the orange used for routes that are on, and Riso's **Show hidden** link no longer sits on the pink halftone.
- **Halo, Abyss and Neon look more like themselves:** Abyss's meters now glow in each channel's own colour, like creatures in the deep, while Halo's are all one eclipse light, blue rising to violet and white, so the two dark glass themes no longer look alike. Neon's meters are warm sign colours (pink, orange and yellow), so it no longer shares Overclock's cyan and blue.
- **Stream Deck plugin 0.22:** new keys for **Discord mute** (or deafen), the **Go-live check** (ALL GOOD, what to check, or ON AIR while OBS streams), **Stream loudness** in LUFS against your target, **Theme**, and **Fix my audio** or a plain engine restart. **Load scene** can go to the **Next** or **Previous** scene and lights up while its scene is loaded. A new **Ducking dial** sets how far talk-over ducking turns things down. Hold a channel dial while turning it for fine 0.1 dB steps (its press now happens when you let go). The **Mute mic** key flashes while you talk into a muted mic. Install the plugin again from **Settings → Controls & remote → Stream Deck** to get them.
- **Lighter theme code:** each older theme's colours are now set in one place instead of up to four, with no change to how any theme looks.

## 0.22.0-beta.4
- **Spectrum analyzer:** **⋯ → Spectrum analyzer…** shows which frequencies a Voicemeeter output, a mic or anything a playback device plays is made of, live, from 20 Hz to 20 kHz, with peak hold, freeze, and the frequency and level under the pointer. Handy for finding hum, rumble, boom and harsh S sounds. It only listens while it's open, and nothing is recorded.
- **VBAN network audio:** **⋯ → VBAN network audio…** lists Voicemeeter's incoming and outgoing VBAN streams and lets you switch them on, rename them, set their address, port, sample rate and which input or output they use. **Quick setup** sends an output to another PC (or receives one) in one step. **Control another PC** sends Voicemeeter commands to the Voicemeeter on a second PC over VBAN, and saved commands can be run from a shortcut, MIDI, the Stream Deck or MQTT (action **Send a VBAN command**).
- **Discord:** **Settings → Connected apps → Discord** links to the Discord app on this PC (with a Discord application of your own, which Discord requires). Sleekmeeter sees your voice channel, who's talking, and whether you're muted or deafened. **Talk-over ducking** can turn the game down while a friend talks, the mic's Mute button can mute you in Discord too, a header badge shows when Discord has you muted or deafened, and shortcuts, MIDI and the Stream Deck can switch Discord's mute and deafen.
- **Webhooks and MQTT:** **Settings → Connected apps → Webhooks and MQTT** tells other things when you go live, stop, start or stop recording, mute or unmute your mic, start or end Be right back, load a scene, join Discord voice, or the PC wakes up: as webhooks (JSON, or a message for a Discord channel) and as retained MQTT topics. Home Assistant finds Sleekmeeter's sensors by itself, and with **Accept commands** on it can mute your mic, switch Be right back or run any shortcut action. Good for an on-air light.
- **Back from sleep:** after the PC sleeps or hibernates, Sleekmeeter restarts Voicemeeter's audio engine a few seconds after waking (and puts Windows' sound back on Voicemeeter if that's switched on), so audio doesn't come back silent or crackly. It's on by default; change it in **Settings → Mixer & devices → Audio devices**.
- **Setup templates:** **⋯ → Setup templates…** has ready-made routing for Gaming + Discord, Streamer + Discord, a podcast with two mics, the gaming PC of a dual-PC stream, and a console with PC chat. Pick which of your channels plays each part, see every change before it's made, and your Voicemeeter setup is backed up first. **Save as a template…** saves your own routing, names, levels, icons and colours (never your devices) as a small file to share, and **Open a template file…** applies one someone shared.
- **Languages:** **Settings → Appearance & layout → Language** shows the main window, menus and Settings headings in Deutsch, Français, Español, Português (Brasil) or 日本語, or follows Windows. Anything not translated yet stays in English. A `lang\<code>.json` file next to your settings adds or corrects words.
- **Tidier menus and Settings:** OBS Studio, Twitch chat commands, Discord, and Webhooks and MQTT now share a new **Connected apps** category, with one **Your mic** choice for Discord and the webhooks. The ⋯ menu groups **Set up** (Setup guide, Setup templates, VBAN) apart from **Audio troubleshooting**. Settings no longer repeats tool buttons that live elsewhere (Game / Chat balance, Personal / Stream mix, Device fallbacks, Guided audio test); they and every other tool are in **Quick Actions** (Ctrl+K). Talk-over ducking asks who talks first and the speech check last, and the two "restart the audio engine" options sit together.
- The Discord client secret and sign-in, webhook addresses and the MQTT password are never put in a settings backup or a complete setup export.

## 0.22.0-beta.3
- **A little less mic delay with NVIDIA’s clean-up:** Sleekmeeter now holds back 2 ms instead of 6 ms for timing on mics without plugins (NVIDIA’s AI only takes about 0.1 ms per 10 ms of audio). It still holds back more by itself if audio ever drops out, and mics with plugins keep 6 ms.
- **Settings shows the real delay:** NVIDIA’s AI holds the sound back about 70 ms by itself (each effect looks ahead before deciding what’s noise or echo), which Settings left out before. It now counts it and points to CPU noise removal, which adds much less.

## 0.22.0-beta.2
- **Cleaner channel tops:** the app-list button no longer sits on the corner of every channel with apps routed to it. Hovering a channel still shows its apps; the button to keep the list open appears only while you hover or tab into the channel.
- **Neon dims to standby in the background:** while Sleekmeeter isn't the window in front, Neon's signs drop to bare coloured tubes so the glow doesn't pull your eye on a second monitor. They light up again when you click back in.
- **Much lighter on the GPU and CPU.** Theme effects now come second to performance:
  - **Theme motion is Off by default.** If you picked Subtle or Full before, you keep it.
  - **Theme effects pause while Sleekmeeter isn't the window in front,** so a game or stream gets the GPU. The meters keep moving.
  - **Subtle motion only uses cheap effects.** Effects that redraw every frame (Glass's spinning rim, Halo's beam, Transit's trains, OLED's sweep, Neon's floor, Terminal's scanline, Graphite's old mute glow) are now Full only.
  - **No more blur behind each channel in Glass, Halo and Abyss.** It was redrawn on every frame and you could barely see it.
  - **The "online" light no longer pulses** unless Theme motion is Full. It kept the window redrawing all day.
  - **Meters draw at most about 60–80 times a second,** even on 144 Hz and faster screens, and stop drawing while the window is hidden.
  - **The tray volume panel is only see-through when its Opacity is below 100%.** A see-through window costs more to draw, and at 100% you couldn't see the difference.
  - **Meter levels only go to windows that show them.** The volume overlay and the hidden tray panel no longer get them 30 times a second.
  - **Hidden windows free their memory.** The mixer and the tray panel are closed 20 seconds after you hide them, and open again in about a second. The mixer stays loaded while stream loudness is being measured.
  - **Quieter in the background.** With every window hidden, Sleekmeeter checks Voicemeeter 10 times a second instead of 30 (full speed whenever ducking or a fade needs it). Voice detection for ducking and Sleekmeeter Remote now sleep until there is work, instead of waking up dozens of times a second.
  - **Device changes come from Windows.** Sleekmeeter no longer re-reads every audio device every couple of seconds; Windows tells it when something is plugged in, unplugged or made the default. Bluetooth headsets are only checked while one is connected.
  - **Noise removal points you to the CPU option for gaming,** because NVIDIA’s runs on the graphics card.
- **Seven new themes:** **Graphite** (calm, modern charcoal: hairline cards, icons on tiles tinted in each channel’s colour, soft keys, smooth meters and white pill fader caps, with no texture or glow), **Halo** (dark and restrained: an eclipse ring over near-black, smoked-glass cards with a beam tracing each edge, and fader caps that are rings of light), **Abyss** (the deep sea at night: dark pressure-glass channels with a bioluminescent rim in each channel’s colour, plankton meters, depth-gauge readouts, fader caps that are glowing lures, and marine snow drifting down through shafts of light), **Nordic** (sage wool-felt channels, linen keys, oak fader knobs and an oak shelf under each group), **Aero** (a bright sky over green hills, glossy glass channels, gel buttons and orb faders, with bubbles rising when Theme motion is on) and **Riso** (a risograph-printed zine: blue-ink channel cards, fluoro pink slightly off-register, halftone-dot meters and yellow sticker faders). Each has its own logo, Settings card, mini mode, tray panel and volume overlay look, and follows Theme motion.
- **Graphite is the new default theme, and Console is retired.** Console looked too much like Graphite, so anyone using it moves to Graphite.
- **OLED black is redesigned:** pure black with a single hairline around each channel that glows in its colour at the top, meters and a fader track that light up in the channel’s colour, outline keys that light their rim when on, and white primary buttons.
- **Glass is brighter and more colourful,** so it stands apart from Halo: a wider spectrum of moving light, clearer panes with prism rims, spectrum-coloured meters and prism-bead icons.
- **Overclock is more detailed:** carbon-fibre weave under a glass sheen, an RGB light pipe along the edge and foot of each channel, segmented RGB meters, glowing lit keys, HUD-framed readouts and an RGB line under the top bar.
- **Neon is more detailed:** each channel is a neon sign on a dark acrylic board, outlined by a glass tube with a white-hot core and held on by little clips, over a dark brick wall washed in pink and cyan light. Fader caps are hollow tube capsules, the track lights up to the cap like a tube, meters run cyan to violet to pink, keys light as filled tubes, the top bar has a neon tube along its foot, and a muted channel’s sign switches off. With Theme motion the tubes hum, and in Full a couple of signs buzz now and then. The volume overlay matches.
- **Peaches & Cream, Greenhouse, Cassette, Darkroom, Groovy and Watercolour are retired.** They overlapped with themes that stay, so anyone using one moves automatically: Peaches & Cream to Bubblegum, Greenhouse, Cassette and Groovy to Nordic, and Darkroom and Watercolour to Riso. There are 15 themes in all.
- **Fixed text you couldn’t read in some themes:** the Sleekmeeter Remote addresses in Block (black on black), Block’s bus tags (A1, B2…) on a header of the same colour, the “Connected to OBS” text on light themes, and white text on pale pressed keys in Transit.

## 0.22.0-beta.1
- **CPU noise removal:** bundled RNNoise speech clean-up at 48 kHz, without an NVIDIA GPU or runtime download; adjustable strength and aligned raw comparison.
- **Partial scenes:** save selected channels and level, mute, routing or mic-processing categories; preview and restore only those controls. Existing scenes remain full setups.
- **Voice-aware ducking:** require speech confidence as well as the level threshold, with attack, hold and release controls. Unavailable detection releases ducking.
- **Complete setup migration:** one package for settings, scenes, plugin state/presets and supported sound assets, with compatibility preview, device mapping and local restore backups.
- **Automatic mic level riding:** speech-gated, bounded and smooth gain correction before plugins, without moving the fader. Requires 48 kHz.
- **Fixed a short dropout when a routed app starts playing.** Sleekmeeter re-applied an app's saved output (for example VLC → CABLE-B) about a second in, even when Windows already had it there, which made Windows restart the app's sound. It now leaves apps alone when they're already on the right device.
- **App routes apply the moment an app opens sound,** instead of up to 3 seconds later, and without starting PowerShell each time (about 0.01 s instead of 1–2 s). The Windows default-output fix and the folder picker no longer use PowerShell either.
- **Fixed a failed app route being retried every 3 seconds forever.** Each of an app's processes is now handled on its own, and one Windows refuses is left alone.
- **Settings can no longer be wiped by a crash or power cut during a save.** Settings are written to a temporary file and swapped in, the previous good copy is kept as `settings.last-good.json`, and a damaged `settings.json` is kept (renamed) and the last good settings are used instead of the defaults.
- **One crash in a background job no longer takes the whole app down** with it.
- **My sound just cut out:** a button in Audio Event History (and in Check my setup) that lists what changed in the last two minutes in plain words (an app moved, a device switched, Voicemeeter restarting, a Bluetooth headset dropping to call quality), or says nothing did and offers the Crackle doctor.
- **Saved app outputs show where Windows is really playing an app** and offer **Put it back** when it's somewhere else.
- **Sleekmeeter Remote: choose who can connect:** phones and tablets on this network, this PC only, or the network but only this PC while Windows calls the network Public. Connections from outside your own network are refused, and Sleekmeeter warns when Windows calls your network Public.
- **OBS link waits quietly until OBS is open** instead of trying every 3 seconds, and slows down to once a minute when OBS doesn't answer.
- **The updater understands test versions:** 0.22.0 counts as newer than 0.22.0-beta.1, and beta.2 as newer than beta.1, so a test version moves on to the full release when it's out.
- No MSI for this test version (the MSI format can't hold a version like beta.1): use the setup or the portable zip.

## 0.21.3
- **Fixed the Glass toolbar covering a channel's panel.** With the panel open, the toolbar sat on top of its name, close button and Routing / Sound / Appearance tabs. The panel now opens over the toolbar, as it does in every other theme.
- **Sleekmeeter Remote reports each channel's Windows device.** `/api/state` now includes the playback or recording device Voicemeeter uses for each hardware channel (empty for virtual ones), so other apps can listen to the same audio as a channel. This is for an upcoming music visualizer for Stream Deck.
- **The Stream Deck plugin (0.21.2.0) and icon pack (2.0.3) now list Sleekmeeter as their author.**

## 0.21.2
- **Fixed mini mode and the volume panel in most themes.** The level on each slider was crossed out by a coloured line and a pale box, OLED printed it dark on a black slider, Darkroom and Transit sliders were squashed into ovals, and Greenhouse's seedling covered the number. Each slider now shows its level cleanly in all 15 themes.
- **Fixed the Docked button going blank in the volume panel**, and **Keep on top** now lights up while it's on.
- **Fixed the first channel's outline being cut off** at the top of mini mode and the volume panel in Neon, Terminal, Arcade, Block, Bubblegum and Peaches & Cream.

## 0.21.1
- **Crackle doctor:** **⋯ → Crackle doctor…** checks the usual reasons for crackles and dropouts on your PC: a device Windows runs at another sample rate than Voicemeeter, a very small Voicemeeter buffer, Windows' Power saver plan, Bluetooth outputs, and mic clean-up falling behind. Each comes with a plain explanation and, where there's a fix, a button (**Use 512 samples**, **Open Sound settings**, **Open Power options**). **Check my setup** sums it up on one line.
- **Bluetooth headset warning:** when an app opens a Bluetooth headset's mic and Windows drops the headset to muffled call quality, Sleekmeeter says which app did it, on the overlay, in the mixer and in Audio Event History, and the crackle doctor explains the fix. Switch it off in **Settings → Mixer & devices**.
- **Mic coach:** **⋯ → Mic coach…** listens while you talk for half a minute and points out popping p's, harsh s's, boom, sitting too far away, a noisy room or a mic that clips, each with a fix where Sleekmeeter has one. Nothing is recorded.
- **Turn the volume overlay off completely:** **Settings → Appearance → Volume overlay → Show the volume overlay**. Before, switching off levels still left messages (Be right back, Recording, Outputs) and warnings on screen.
- **Mic EQ presets:** **Mic: fewer pops**, **Mic: softer S**, and both together, in each input's **Sound** tab.

## 0.21.0
- **Setup guide:** a fresh install opens a short guide that picks your headphones and mic, asks whether you just game and chat or also stream, shows every change before it applies, then tells you what to set in Discord and OBS. It replaces the Setup assistant in the **⋯** menu, where you can run it again any time. A backup of your Voicemeeter setup is saved first.
- **Stream loudness:** turn it on in **Settings → Going live** and a badge next to the Live tag shows how loud your stream is in LUFS, the way YouTube and Twitch measure it. Click it for the last 3 seconds, the whole stream, the peak, how your voice sits against the game, and a button that turns the stream output up or down to reach -14 LUFS (or the target you pick) without pushing the peaks past -1 dB.
- **MIDI controllers:** **Settings → Controls → MIDI controller** learns a fader, knob or button when you move or press it. Faders and knobs move a level, following the mixer's fader curve, and wait until you pass the current level so nothing jumps. Buttons do anything a shortcut can. Sleekmeeter only opens the controllers you've mapped. If Voicemeeter's own MIDI mapping holds one, Settings says so.
- **Separate replay tracks:** **Settings → Instant replay** can also keep up to four inputs as their own tracks, each as the stream hears it (after its fader, silent while muted or not sent to the stream). A replay is then a folder with the stream mix and one WAV per input, all the same length, so you can fix the balance in a video editor.
- **Six new themes:** **Darkroom** (red safelight and film-strip channels), **Cassette** (an 80s mixtape with label cards and piano keys), **Greenhouse** (misted glass and terracotta faders), **Overclock** (a modern gaming rig: carbon-fibre panels with angled corners, an RGB light strip down each channel that slowly cycles colour, and angled fader caps), **Groovy** (a 70s lounge: TV-screen strips with rainbow stripes, lava-lamp fader caps and a sepia mute) and **Transit** (station signage: each channel is a coloured line, with interchange-marker faders and a little train running up to the cap), each with ambient light that follows **Theme motion**.
- **Kokiri Forest, Hadal and Sticker Bomb are retired.** If you used one, Sleekmeeter switches you to Overclock, Glass or Block. There are 15 themes in all.
- **Glass, remade:** vivid violet, cyan, pink, mint and peach light drifts behind real frosted panes, each with a slowly turning rainbow rim and a reflection that sweeps across it. Fader caps are clear glass beads, lit keys glow cyan to violet or pink to peach, and Mute pulses hot pink.
- **Every theme, made over:** the shiny themes shine harder and the matte ones get deeper, punchier colour. Each theme has its own fonts (bundled, so they work offline) and its own take on the Sleekmeeter logo.
- **Motion in every theme:** desk lamps, a safelight, film grain, cycling RGB light strips, drifting lava blobs, a little train, tape reels, a synthwave grid floor, a rolling CRT band, a pixel starfield, droplets, sparkles and more. **Settings → Appearance → Theme motion** sets Off, Subtle or Full, and Windows reduced motion turns it off.
- **New Stream Deck actions:** **Save replay** saves an instant replay with a tick on the key, **Music off stream** takes your music off the stream and back, and **Game / Chat** comes as a dial (turn for more game or more chat, press to centre) and as a key. Each key shows when it still needs setting up in Sleekmeeter.
- **Tidier header badges:** the stream loudness, Recording and BRB badges now use each theme's own button style with a coloured status dot, and line up with the Live tag. When the window gets too narrow for everything you've pinned, the header tidies itself onto one row: the Recording and BRB badges fold to their dot, button labels hide, then the logo name and the LUFS unit, instead of spilling onto a second row.
- **Settings are easier to find:** Streamer mode now leads the Streaming page, Stream Deck sits next to the Sleekmeeter Remote it needs, and the A4/A5 button option moved to Appearance with the other channel-button options.
- **Fixed the Stream Deck Level step key ignoring a new amount.** Typing a different amount (say 4 dB instead of 2) now saves as you type, and every key press and dial turn uses the key’s current settings, so the new amount applies straight away.

## 0.20.1

- **Fixed a black window after starting Windows.** WebView2, the part of Windows that draws Sleekmeeter, sometimes crashes while the PC is still starting up, and the window then stayed black for good. Sleekmeeter now notices and restarts itself in a second, with your window back as it was. A window whose page crashes or hangs reloads on its own.

## 0.20.0

- **Game / Chat** can assign and verify separate Windows app routes, pin a live slider to the mixer, and move or centre from global shortcuts. Potato verifies the listening gain layers after every change and shows the resulting levels. It warns about Composite outputs and keeps the other mixes intact.
- **Mute destinations** let each input’s main Mute button target Everyone, Headphones, Audience, or a chosen Voice chat bus.
- **Private cue and mix switching** let you audition a source in headphones and switch between Personal and Stream in Listen to a mix.
- **Phone remote** is now **Sleekmeeter Remote**, because the same switch also connects the Stream Deck plugin and the OBS overlay. Your address and key stay the same.
- **Clean up your friends' voices:** **Settings → Microphone → Clean-up and plugins → + Chat or app input** runs NVIDIA's noise removal (and VST3 plugins) on a virtual input, such as the one Discord plays into, so you don't hear their keyboards and fans.
- **VST3 plugins on outputs:** **+ An output** runs your own plugins on an output, like a spatial audio plugin on your headphones.
- **Listening EQ presets:** each output's and input's **Sound** tab has EQ presets: Footsteps, Bass boost, Voice clarity, Brighter, Warmer and Late night. They run inside Voicemeeter with no added delay, on every edition.
- **Steadier volume:** **Gentle** or **Night mode** on any output or input brings loud explosions down and quiet dialogue up, with a safety limiter, so you can keep the volume low.
- **Output names on routing buttons:** **Settings → Appearance** can show *Headphones* or *Stream mix* on the routing buttons instead of A1 or B2.
- **Your mix and your stream (Banana and Standard):** **Mix** in the header now explains how to keep things off your stream, turn the stream down, and balance game against chat without Potato.
- **OBS audio tracks** reports live, VOD and recording track assignments, source mute states, and possible duplicate capture.
- Added **Hadal**, a dark animated theme with deep ocean blue, moving currents and sonar rings. It includes matching mini, tray, and volume overlay styling.
- Retired **Lunar**, **Onyx**, **After Hours**, **Caldera**, and **Blueprint**. Sleekmeeter switches those selections to Console.
- Console has a brushed hardware finish and a warm lamp glow, OLED black has clearer edges and a soft bloom on lit keys, and Glass has sharper translucent edges that catch the light under the pointer.
- Neon has richer synth lighting, Terminal has softer scanlines, Block has colour-coded edges, and Arcade has brighter cabinet panels. Bubblegum, Peaches & Cream, and Sticker Bomb now show distinct emoji for the newer channel icons.
- **Kokiri Forest** is now a sunlit forest clearing. Sunbeams slant through the canopy over a misty forest floor, lime fireflies twinkle, and a blue-white guide fairy wanders the window. Channel strips are mossy wood with gilded trim, headings are gold leaf, fader tracks are carved wood with a vine growing up to the shield, meters run from leaf green to gold to lantern orange, and Listen! (Mute) glows fairy blue-white. The volume overlay and Appearance card match.
- Neon and Arcade join Glass and Kokiri Forest in supporting ambient theme motion. Choose Off, Subtle, or Full in Appearance. Windows reduced motion takes priority.
- Fixed the muted Sleepy label in Peaches & Cream, strengthened mute contrast across themes, and matched square Settings switch knobs to their tracks in Block, Arcade, and Terminal.
- Reordered the 12 themes in Appearance from dark to light: Console, OLED black, Glass, Hadal, Kokiri Forest, Neon, Terminal, Arcade, Block, Sticker Bomb, Bubblegum, and Peaches & Cream. Their controls, previews, and volume overlays are refined, and animated backgrounds blend into the window edges, with separate Off, Subtle, and Full settings.
- Buttons, chips, fader caps and channel strips now ease between states in every theme. Hadal's caps glow cyan, Neon's sign flickers now and then, Terminal has phosphor glow, Arcade moves in 8-bit steps, Block has a halftone backdrop, Sticker Bomb's stickers straighten when you point at them, and Mute bounces in Bubblegum, Peaches & Cream, and Sticker Bomb.

## 0.19.0
Everything since 0.18.1. The Stream Deck plugin moves to 0.19.0.1 with a Mic clean-up key and an editable Stream Deck + profile.

- **Glass refresh:** Glass is the theme’s name again. The refreshed design brings translucent panels with brighter edges, pearl faders, and a drifting aurora. Choose Off, Subtle, or Full under **Theme motion**. Windows reduced-motion settings take priority. Translucent gradients reduce the rendering cost of the mixer strips, and meter updates are limited to the visible mixer view.
- **Quick Actions:** press **Ctrl+K** to search for channels, scenes, output profiles, tools and settings. Use the arrow keys and Enter to open a result.
- **Audio Event History:** see when Windows changed its playback device, a hardware output switched to a fallback, an app route was reapplied, or a VST3 plugin was quarantined. Open an event to jump to its controls. Sleekmeeter keeps up to 200 entries locally.
- **Mic Chain and guided tune-up:** use Mic Chain for manual processing or measure room tone, normal speech and a loud phrase to get a fader suggestion and, where appropriate, a gentle noise gate. Preview selected changes for eight seconds on the input’s existing routes or apply them directly.
- **Mixer appearance:** the top buttons sit directly on the toolbar across themes. Channel Look offers eight more icons and eight more colours. The **⋯** menu groups tools by purpose.
- **Glass polish:** brighter aurora colours, a sweeping reflection in Full motion, and glossy mute buttons with a pink glow while muted.
- **Stream toolbar** groups streaming tools and lets you pin individual controls. Live, recording, and BRB indicators provide shortcuts to their controls.
- **Apps workspace** has Volumes, Saved assignments, and Audio Flow tabs. Audio Flow includes the route inspector and guided tests.
- **Focused mixer** shows active sends and expands the full routing grid per input.
- **Channel drawer** groups Routing, Sound, Apps, and Appearance, with a shortcut to the selected hardware input’s effects chain.
- **Status shortcuts** open setup checks from the header, affected plugin chains from their inputs, and fallback policies from the current devices list in Outputs.

- **Live Audio Flow** maps Windows apps, Voicemeeter inputs and outputs. Select a node to highlight its signal paths.
- **Listen to a mix** plays a virtual Voicemeeter output live on a selected physical playback device without changing the mixer routes.
- **Saved app assignments** let you set up routes before an app has a Windows audio session.
- **Stream Deck + profile** provides four dials and eight keys. Save the profile from Settings and import it into Stream Deck.
- **Stereo VST3** preserves left and right on hardware inputs when you select Stereo hardware input for a chain.

- **Settings** now has six searchable categories. Fresh installs open in the foreground, start Voicemeeter on request, use Subtle theme motion, and leave level history and talking-while-muted alerts off. Existing users keep their settings.
- Settings category labels wrap inside their buttons across themes. Compact Settings uses a grid for navigation and keeps long fader-group names inside their cards.
- **Game / Chat balance** lets you choose two input strips, favour either side and restore the original levels. On Potato it adjusts only the chosen listening output.
- **Personal / Stream mix** shows listening and audience routes and faders side by side in Potato's Output Mix.
- **Guided audio tests** send test tones down the game, chat and stream paths. Record a four-second mic take once, then listen to it raw and processed at matched levels.
- **Shared fallback policies** can be copied or linked across hardware outputs. Outputs explains the active device, the preferred available device, or why automatic switching is paused.
- **Portable mic-chain presets** move NVIDIA settings and VST3 state between PCs. Preview plugin and runtime compatibility before applying a preset to the selected mic.

- The Apps tray and App Volumes share a recent Windows audio session scan. The route inspector updates while open and highlights the first likely blockage.
- **Theme motion** also offers Off, Subtle, and Full for Kokiri Forest. Compact layouts have clearer labels, active routing indicators, and keyboard focus outlines.
- Hold **Alt** while moving a linked fader to adjust only that channel.

- **Apps on channels:** a small stack icon shows which inputs have routed apps. Hover anywhere on an input to see its apps beside the strip, or click the icon to keep the list open. Kokiri Forest uses a green rupee and a sapphire inventory panel.
- Fixed the app list opening away from its channel on Glass and other themes with filtered or transformed panels.
- **Audio route inspector:** in **Apps → Volumes…**, trace an app's Windows playback sessions into Voicemeeter and through its enabled outputs. The inspector flags common blocks such as a muted input or missing output device.
- **Scene preview:** select a scene to review its level, mute, routing, and mic-chain changes before applying it. Scenes saved with this version include routing in the preview.
- **VST3 crash recovery:** when the helper stops during a tracked plugin load or audio call, Sleekmeeter bypasses the plugin involved and can restart the rest of the chain. **Settings → Mic clean-up and plugins** lets you bypass or retry individual plugins.
- **Theme polish:** Kokiri Forest has darker forest panels with drifting fairy lights and supports reduced motion.
- **Mixer undo and linked faders:** use the undo button or Ctrl+Z for a mixer fader, mute, or route change. Link main faders in Settings to move them together while keeping their dB offsets.
- **Device fallback chains:** in Outputs, rank devices for each hardware output. Sleekmeeter switches to the first available device and returns to a preferred device when it reconnects.
- **Persistent plugin quarantine:** bypassed VST3 plugins stay isolated across app restarts until you retry them.
- Kokiri Forest’s mini faders use a smaller shield with a clear face.

- Retired Titanium, Afterburner, and Opal. Saved selections and scene rules using them fall back to Console.
- **Two new mixer themes:** Kokiri Forest pairs forest green, gold, and sapphire with Hylian Shield faders, Triforce emblems, Cinzel headings, and “Hey!” / “Listen!” mute controls. After Hours pairs blackberry lacquer with soft pink lighting.

- **Speaker echo removal:** for people who use speakers instead of headphones. In **Settings → Mic clean-up and plugins**, tick **Remove my speakers from this mic** and NVIDIA's AI takes what your speakers play (A1, or the output you pick) out of the mic, so your game and friends don't echo onto your stream or Discord. Needs an NVIDIA RTX card, like the noise removal
- **More than one mic:** **+ Add a mic** gives another hardware input, like a guest mic, its own clean-up and plugins. Each mic has a tab with a green dot while it's running
- **Hear the difference:** **Listen to this mic** sends the mic to A1 while you set it up (and switches A1 back off after), and **Hold to hear it without** plays the raw mic, at the same delay, for as long as you hold it
- **Switch clean-up from anywhere:** a shortcut, the new **Mic clean-up** Stream Deck key, the phone remote and Twitch commands can switch one mic's clean-up and plugins off and back on, or every mic at once. Settings shows when a mic was switched off this way, with a button to switch it back on
- **Scenes remember mic clean-up:** saving a scene keeps which mics have clean-up on and how strong NVIDIA's clean-up is, and loading it puts that back, so a podcast scene can use a lighter touch than a loud game. Scenes saved before keep the mic as it is
- **Plugin presets:** each plugin's **Presets** menu saves its current settings under a name, and loads them again on any mic with the same plugin
- **Crash-safe plugins:** VST3 plugins now run in a separate helper process. A plugin that crashes no longer closes Sleekmeeter: your mic carries on without plugins, Settings says what happened, and they start again (they stay off for a while after three crashes in two minutes). A plugin that stops answering is skipped instead of holding up your mic

## 0.18.1
- **VST3 plugins on your mic:** **Settings → Mic clean-up and plugins** can put your own VST3 effects on the mic, like an EQ, a de-esser or a compressor. **Add a plugin…** lists the effects installed in the usual VST3 folders, and **Browse for a .vst3 file…** picks one from anywhere. They run in the order listed, after NVIDIA's clean-up if that's on. **Edit** opens the plugin's own window, and its settings are saved and come back after a restart. Each one can be switched off, moved up or down, or removed. Like the NVIDIA clean-up, they work inside Voicemeeter before its fader, so every output hears them, and only while Sleekmeeter is open. VST3 only (not the older VST2 .dll plugins); a plugin that crashes can close Sleekmeeter
- **Mic clean-up with NVIDIA's AI:** on a PC with an NVIDIA RTX graphics card, **Settings → Mic clean-up and plugins** removes background noise (keyboard, fans, the dog), room echo, or both from your mic, using NVIDIA's free Audio Effects SDK on the graphics card. Pick the mic and how strong it should be. It works inside Voicemeeter before the fader, gate and compressor, so every output gets the clean voice, and adds about 25 ms of delay. It runs while Sleekmeeter is open (your mic carries on without it if Sleekmeeter closes), and needs NVIDIA's Audio Effects SDK runtime installed and Voicemeeter at 48 kHz. Sleekmeeter doesn't include or download NVIDIA's files

## 0.18.0
Everything since 0.17.1. The Stream Deck plugin moves to 0.18.0.0 with it.

- **Mute on one output:** right-click an input's **Mute** (in the mixer or the tray panel) to mute it on just B1, B2 or any other output it's sent to, for example your mic in Discord while your stream still hears you. The Mute button gets a red outline listing those outputs, and unmuting turns back on exactly those. On Potato it fades out and back in like a normal mute, and the input's own level on that output is kept. Sleekmeeter remembers it after a restart, and turning that output's button back on yourself ends it too
- **Stream Deck: Mute on outputs (plugin 0.18.0.0):** a key that does the same: mute an input on the outputs you tick (B1 to B3 unless you change them) while your headphones still hear it, and press again to unmute exactly those. It turns red while muted and follows mutes made in the mixer
- **"You're muted":** talk into a muted mic and the overlay says so, even with Sleekmeeter in the tray, and the mic's strip flashes red. Not while Be right back is on, or while a push-to-talk key is up (unless you want it then too). On by default; set the mic and how loud counts as talking in **Settings → Going live**
- **Go-live check:** the new **Go live** button checks that your mic is on and sent to the stream, the stream output isn't muted and has sound, OBS is linked, Windows plays through Voicemeeter, and Twitch chat and Instant replay are running. Anything wrong comes first, most with a button that fixes it. With the OBS link, it also runs a few seconds after you start streaming and opens if something's wrong
- **Silent stream warning:** in **Settings → Going live**, Sleekmeeter can warn you when your stream output has had no sound for a while (5 to 60 seconds), or when it clips. By default only while OBS says you're live
- **Music off stream:** keep your music out of the stream and your VODs while you still hear it. Choose the channel your music plays on and when: while you're live, while OBS records, either, or only when you press its key. Sleekmeeter switches that channel's button for the stream output off (with a fade on Potato) and back on afterwards. The music key in the header, a shortcut, a Twitch command or the phone remote switches it by hand
- **Instant replay:** keep the last 15 to 120 seconds of your stream in memory, and save them as a WAV file in **Music\Sleekmeeter replays** with the replay button in the header, a shortcut, a Twitch command or the phone remote. Nothing is written to disk until you save
- **Channel point rewards:** in **Settings → Twitch chat commands**, a channel point reward can play a sound or run any other command action. Press **Add a reward…** and redeem it once in your chat. Only rewards that ask the viewer to type something show up in chat, and what they type can pick the sound
- **Stream output setting:** **Settings → Going live → Stream gets** says which output OBS listens to (B2 unless you change it). The go-live check, the silent stream warning, Music off stream and Instant replay all use it
- Shortcuts, Twitch commands and the phone remote can also **save an instant replay** and switch **Music off stream**
- Fixed: **Check for updates** said "Couldn't reach GitHub" when GitHub's hourly limit for your internet connection was used up (60 checks an hour, shared with everything on that connection). Sleekmeeter now reads GitHub's release pages instead, which that limit doesn't cover, so update checks and in-app updates keep working. If those can't be reached either, it says what went wrong and when to try again

## 0.17.1
- **Show in Mix** (Potato): untick it in an output's settings to leave that output out of **Mix**, for example A3 to A5 when you don't use them, while its fader stays in the mixer. Outputs hidden from the mixer stay out of Mix too. Mix updates straight away, also when popped out
- Fixed: in **Mix** (Potato), the A/B buttons under the sliders never lit up when on, so a route turned on from the Stream Deck, Voicemeeter or a strip only showed as a brighter slider. They now light up like the strips' buttons, and a button you clicked earlier keeps following changes made elsewhere

## 0.17.0
Everything since 0.15.3. The Stream Deck plugin is now numbered with the app: plugin 0.17.0.0 goes with Sleekmeeter 0.17.

**Output mix (Voicemeeter Potato)**
- **Mix view:** **Mix** in the header shows every input's level on every output at once, like Voicemeeter's Streamer View, with each output's on/off button under its slider. Drag or scroll a slider, or double-click it to match the input's main fader
- **In its own window:** the button next to Mix's close button pops the output mix out into a window of its own, for example on a second screen. It remembers its size and place, and opens again at the next start if you left it open

**Stream Deck (plugin 0.17.0.0)**
- **Swap route:** one key switches between two routes, for example which mic goes to B2, or whether your game plays on A1 or A2. One turns off as the other turns on, and the key shows which one is live. Banana and Potato
- **Level step on one output (Potato):** a Level step key can change an input's level on one output only, for example game +5 dB in your headphones without changing your stream, like a Voicemeeter macro with `Strip(2).GainLayer(0) += 5.0`
- **Hold to repeat:** holding a Level step key keeps stepping until you let go
- Fixed: **Now Playing** showed "Open Spotify" or "Nothing playing" on most PCs, because Windows' default PowerShell setting stopped it from reading what's playing. It now works everywhere, and **Current Windows media app** also finds players such as Apple Music
- Fixed: **Swap route** and **Faders set** keys left on the input or output their settings showed didn't use it

**Updates**
- **What's new:** after an update, Sleekmeeter shows what changed, once. **Settings → Updates → What's new** shows it again any time
- **Check for updates:** a button in **Settings → Updates** checks straight away, and Sleekmeeter looks again every 6 hours while it runs
- **Test versions:** with **Also offer test versions** on, they now come from a separate beta page, so only people who opted in get them
- Fixed: installing an update turned off **Start Sleekmeeter with Windows**. Updates now keep it, and Sleekmeeter puts it back if a manual install removed it. If it's off for you, tick it again once in **Settings → Startup**

## 0.15.7 (test version)
- Fixed (Stream Deck plugin 0.16.3.1): Now Playing showed "Open Spotify" or "Nothing playing" on most PCs, because Windows' default PowerShell setting stopped the plugin's media reader from starting. It now starts everywhere, without changing that setting
- Now Playing set to **Current Windows media app** also finds players that Windows doesn't mark as current, such as Apple Music, and says **Media unavailable** if it can't read Windows' media controls at all
- Fixed (Stream Deck plugin 0.16.3.1): a **Swap route** key whose first input was left on the input its settings showed (input 1) said "Choose 2 routes" and did nothing
- Fixed (Stream Deck plugin 0.16.3.1): a **Faders set** key left on the output its settings showed (B3) set every output instead

## 0.15.6 (test version)
- **Stream Deck: Swap route (plugin 0.16.3.0):** a key that switches between two routes with one press, for example which mic goes to B2, or whether your game plays on A1 or A2. One route turns off as the other turns on, and the key shows which one is live. Works on Banana and Potato
- **Output mix in its own window (Potato):** the new button next to the close button in **Mix** pops the output mix out into a window of its own, for example to keep it open on a second screen. Its sliders grow with the window, it remembers its size and place, and it opens again at the next start if you left it open. **Reset the layout** (Settings → Backup and layout) puts it back to its normal size

## 0.15.5 (test version)
- **Stream Deck: Level step on one output (plugin 0.16.2.0):** on Voicemeeter Potato, a Level step key can change an input's level on one output only, for example game +5 dB in your headphones (A1) without changing your stream. It does the same job as a Voicemeeter macro like `Strip(2).GainLayer(0) += 5.0`, without a second plugin
- **Stream Deck: hold to repeat:** holding a Level step key keeps stepping until you let go. Turn it off in the key's settings
- Fixed: installing an update turned off **Start Sleekmeeter with Windows**. Updates now keep it, and if a manual install removes it, Sleekmeeter adds it back the next time it starts. If it's already off for you, tick it again once in **Settings → Startup**

## 0.15.4 (test version)
- **Test versions come from a separate beta page:** with **Also offer test versions** on, Sleekmeeter also checks minimalhandle/SleekMeeter-beta, so test versions only reach people who opted in
- **Check for updates:** a button in **Settings → Updates** checks straight away, and Sleekmeeter also looks again every 6 hours while it runs, so a new version shows up without restarting
- **Output mix view (Potato):** **Mix** in the header shows every input's level on every output at once, like Voicemeeter's Streamer View, with the A/B buttons under each slider. Drag, scroll or double-click (to match the input's main fader)

## 0.15.3
- **Voicemeeter backups:** Sleekmeeter saves a copy of Voicemeeter's whole setup once a day, and before loading a scene, running the setup assistant or restoring a backup. **Settings → Backup and layout** lists them with a **Restore** button (your current setup is saved first)
- **Test versions:** **Settings → Updates → Also offer test versions** gets pre-releases as updates. Without it, Sleekmeeter now only offers full releases
- **Scenes keep each output's mix (Potato):** saving a scene also saves every input's gain layers, which Voicemeeter's scene file leaves out, and loading it puts them back
- **Stream Deck: Output mix dial and Faders set key (plugin 0.16.1.0):** turn a dial to set one input's level on one output, like Game on B3, or press a key to make the input faders set one output's mix. Potato only
- **App routing works with the window hidden:** apps you've sent to a channel are put back on it when they start again, even while Sleekmeeter sits in the tray or in mini mode
- **A different mix on each output (Potato):** Potato's gain layers give each input its own level on each output, for example less game on your stream than in your headphones, like Voicemeeter's Streamer View. Set them in an input's settings under **Level on each output**, or pick an output in **Faders set** above the inputs and the input faders set that output's mix
- **Your output mixes stay put (Potato):** with no output picked, Voicemeeter's main level resets every layer. Sleekmeeter's faders, mute fades, ducking, scenes and Be right back now move all of an input's layers together instead, so the differences are kept
- **Input limiter (Banana and Potato):** in an input's settings under Dynamics. At +12 dB it's off
- **Tray panel options:** Settings → Tray volume panel has a **Columns** layout with vertical sliders, a size from 60% to 100%, an opacity, and switches for channel icons, level meters and mute buttons. Each channel's settings can leave it out of the panel
- **Volume overlay options:** choose which screen the overlay appears on, and leave channels out of it from their settings
- Fixed: the volume overlay flickered while a level kept changing. It now fades in once and updates in place
- Fixed: the tray panel kept its old theme until it was reopened
- Fixed: the recorder clock kept running after a sound loaded by a Voicemeeter macro button (`Recorder.load`) had finished. Voicemeeter keeps reporting that playback as playing until Stop is pressed, so Sleekmeeter no longer shows a clock for playback it didn't start
- The user count is sent as soon as you say yes, instead of up to 10 minutes later. Saying no deletes the ID straight away

## 0.15.2
- **Anonymous user count, only if you say yes:** Sleekmeeter asks once whether it may send sleekmeeter.app a random ID, its version and your Voicemeeter edition once a day, so we know how many people use it. Nothing else is sent. Change it in **Settings → Privacy**; turning it off deletes the ID
- **Fix my audio:** if plugging devices in makes Windows play sound to them instead of Voicemeeter, the mixer goes quiet. Sleekmeeter now spots this, shows a **Fix my audio** button (also in **Check my setup**) that switches Windows back to Voicemeeter's input and restarts the audio engine, and can do it automatically with **Settings → Keep Windows sound on Voicemeeter**. Windows' device for calls is switched too

## 0.15.0
- **Stream Deck plugin offer:** Sleekmeeter finds the Stream Deck app or a Stream Deck that has been connected, and offers to install or update its plugin, which comes inside Sleekmeeter. It asks once per plugin version, and **Settings → Stream Deck** keeps the button. With a Stream Deck but no app, it offers Elgato's download page
- **New Stream Deck look (plugin 0.16.0.2):** Studio has dark surfaces, one clear symbol or value on each key, and short colour rails. Action IDs are unchanged, so your keys and dials carry over
- **Now Playing + channel dial:** album art, title, artist and track time from Spotify or the current Windows media app. Turn for a channel's level, tap to play or pause
- **Now Playing + tracks dial and Now Playing key:** turn the dial to change track, or put album art and progress on any key
- **App volume dial:** turn to change one app's volume, press or tap to mute it
- **Live meters:** Channel and Now Playing dials show a thin level meter that turns amber and red as a channel gets loud. Each dial has a Live meter setting
- **Faster media controls:** play, pause and track changes reach the player right after the press, and play or pause shows on the key or dial at once
- **Clearer route keys:** coloured bus, checkmark and ON when a route is on, dim bus, cross and OFF when it's off. A missing bus says which ones exist ("Only B1–B2"), and an outdated app says "Update Sleekmeeter"
- **Show text option:** each Stream Deck action can hide its names and captions for a cleaner symbol. Live states stay visible
- **Studio icon pack:** 486 matching icons for Sleekmeeter, Discord, Spotify, Twitch, OBS, Philips Hue, Voicemod, system controls and navigation, as `Sleekmeeter-Studio-Icons.streamDeckIconPack`
- **Remote API:** new `/api/levels`, `/api/apps` and `/api/appvolume`, protected by the same key as the rest
- Fixed: Now Playing updates no longer wait for a dial press
- Fixed: opening a Stream Deck folder or page no longer flashes "Open Spotify / Waiting for media" while the current track loads
- Fixed: **Update now and restart** closed Sleekmeeter without installing the update or reopening. If an update can't start, Sleekmeeter now stays open and shows an error. Copies older than this version need this one from the download page once

## 0.14.0
- **App lists that stay open:** click a channel's app-count badge to pin its list open; click outside, click the badge again or press Escape to close it
- **Safer app removal:** each app has an explicit × button to return it to the Windows default; clicking its name no longer disconnects it
- **Tidier ⋯ menu:** grouped actions, a checkmark for Simple mode, and ↑/↓, Home/End, Enter and Escape keyboard controls
- **Lock channel arrangement:** prevent accidental header dragging in Settings while keeping all faders and buttons usable
- **Rack theme retired:** existing Rack users switch to Console. There are now fifteen themes
- Fixed: dragging a Sticker Bomb fader no longer adds a black halo around its starburst cap (including mini mode and the tray panel)
- **Four new themes:** **Afterburner** (graphite, orange LEDs and faceted metal faders), **Lunar** (satin aluminium, violet keys and circular fader pucks), **Onyx** (dark mix bays, electric blue and sculpted faders) and **Opal** (pearlescent white, mist and lilac). Each includes its own appearance card, mini mode, tray panel and matching volume overlay
- **Stream Deck: Route to bus key.** Turn an input's A1–A5 or B1–B3 route on or off from a key (say your mic to B3 for a game). It lights up and pulses slowly while the route is on. Needs the new Sleekmeeter build (the phone-remote server now reports routes) and the updated plugin
- **Stream Deck: Mute mic key.** A dedicated key that shows your microphone's state: green LIVE, or red MUTED with the mic crossed out. Optional Hold to talk mode. Update the plugin by double-clicking `streamdeck/Sleekmeeter.streamDeckPlugin`

- Fixed: mic-chain threshold sliders now match Voicemeeter's supported ranges: compressor −40 to −3 dB and gate −60 to −10 dB
- **Hide Solo, Mono and EQ:** **Settings → Channel buttons** leaves just Mute under each input and hides the Mono and EQ buttons on outputs, for a cleaner mixer. They're still in each channel's settings (click its icon), and a button that's switched on keeps showing so you can turn it off. New installs start with them hidden; if you already use Sleekmeeter nothing changes until you turn it on
- **Cleaner header:** BRB, Rec and Sounds are now small icon buttons next to the pin and mini-mode buttons. BRB still widens to **Back live** while you're away, and Rec shows its clock while it records. Don't stream? Turn off **Settings → Streamer mode** to hide all three (their shortcuts still work)
- Fixed: items in the **⋯** menu could wrap onto two lines in some themes
- **Tidier apps on channels:** apps dragged onto a channel no longer take up room under its name. A small tag in the channel's top corner shows how many apps are on it, and hovering the top of the channel lists them all by name (use × to put an app back on the Windows default). Every channel's A1/A2 buttons stay lined up however many apps it has
- **Simple mode:** **⋯ → Simple mode** hides Solo, Mono and EQ, every device name and the A4/A5 buttons in one click. Turn it off to get back exactly what you had

## 0.13.1
- **Centred channel names**, and **⋯ → Show / hide all device names** hides or shows the device line under every channel's name in one click (clicking a single name still toggles just that one)
- **Installer without administrator rights:** the installer is now a normal setup window (`Sleekmeeter-<version>-setup.exe`) that installs just for you with no Windows prompt, and in-app updates for it are silent. It no longer downloads or runs anything itself (that made antivirus programs flag the old Setup.exe): if Voicemeeter is missing it says so and offers to open VB-Audio's download page. The MSI is still published; if you used it before, uninstall that copy in Windows Settings first
- **Rearrange channels:** drag the top of a channel left or right to move it; the order is remembered and mini mode follows it. **⋯ → Reset channel order** undoes it
- **Click a channel's name** to hide or show the device line under it. Double-click still renames
- **Apps tray, like Wave Link:** **Apps** now opens a tray of the programs making sound. Drag one onto a channel (Voicemeeter's virtual inputs, or any input that listens to a virtual cable like CABLE-A) and it plays through that channel; chips on the channel show what's on it, and Sleekmeeter remembers each program's channel. The per-app volume list is under **Volumes…** in the tray
- **Stream Deck plugin:** dials for channel levels (Stream Deck +), plus keys for mute, level steps, scenes, sounds, Be right back, recording, talk-over ducking and output profiles. The keys show the live state. It's in the `streamdeck` folder; double-click the `.streamDeckPlugin` file to install. The phone-remote server also reports recording and ducking now
- Fixed: faders could wobble a little when you muted or unmuted a channel. The cap now holds still while the mute fades
- **Two more themes (twelve in all):** **Peaches & Cream** (girly pink with peach fader caps, heart meters, scalloped cards and a lavender "Sleepy" button instead of Mute) and **Sticker Bomb** (tilted die-cut stickers on notebook paper, starburst caps). Ink and Deco are gone; if you were using them you're moved to Console
- **Full recorder:** channels (mono to 7.1), sample rate, MP3 quality, one file per channel, repeat, start-on-load and jump to a time
- **Voicemeeter options:** **⋯ → Voicemeeter options…** has the engine settings: sample rate, ASIO preferred rate, MME/WDM/KS/ASIO buffers, exclusive and swift modes, monitor-on-select, slider mode and per-output delay. Only the ones your edition has are shown

## 0.13.0
- **Mic chain:** **⋯ → Mic chain…** has noise gate, compressor and denoiser sliders for your microphone, one-click presets (Streamer voice, Gentle, Noisy room, All off) and a live meter. Only the controls your Voicemeeter edition has are shown
- **Setup assistant:** **⋯ → Setup assistant…** sets the A1 and B1 routing for every channel for "Just gaming + chat" or "Streamer + Discord" (which also builds a stream mix on B2)
- **OBS overlay:** a see-through browser-source page with a MUTED or BRB badge, a mic meter and the name of the last sound played. The address is under Settings → Phone remote
- **Duck for friends too:** talk-over ducking can now start from more than one channel (your mic or Discord), under "Or when these talk"
- **Smarter soundboard:** a shortcut for each sound, groups with a tab bar, and **Random pack…** to turn a folder into one button that plays a random sound from it
- **Sounds are copied into Sleekmeeter's own `sounds` folder** when you add them, so you can move or delete the originals. Random packs copy their folder too
- **Hear yourself:** **⋯ → Hear yourself…** records 5 seconds of your stream mix and plays it back on your headphones

## 0.12.0
- **A themed title bar:** the plain Windows frame is gone. Minimise, maximise and close now sit in Sleekmeeter's own top bar and follow the theme (glowing in Neon, square in Terminal, chunky in Block, and so on). Drag the top bar to move the window and double-click it to maximise
- **New themes:** **Blueprint** (white lines on a drafting-paper grid, monospace labels, tick-mark faders) and **Block** (flat and bold, with thick outlines, hard shadows and bright colour blocks)
- **Themes that look nothing alike.** Midnight, Minimal, Clean, Analog and Studio are gone because they looked too much like Console, OLED black and Ink. If you were using one, you're moved to the closest remaining theme (Console, or Ink for Clean and Studio), including in automatic per-app rules
- **Three more new themes:** **Rack** (brushed-steel studio gear, black fader caps, amber LCD readouts), **Deco** (Art Deco black and brass gold, serif capitals, diamond fader caps) and **Arcade** (an 8-bit cabinet with pixel-stepped corners and chunky blocks)
- **Every channel strip is the same width, in every theme.** Strips no longer grow to fit long channel names: long names are cut short with "…" and show in full when you hover over them
- **Soundboard imports in bulk:** **Add sounds…** now lets you pick several files at once, and the new **Add a folder…** adds every wav, mp3, ogg and flac inside a folder and its subfolders. Sounds already on the board are skipped
- **Mini mode fits its channels:** the mini window is sized from the real height of the channel list in your theme, so it never needs a scroll bar (unless the list is taller than your screen) and switching between mini and the full mixer is seamless. It resizes itself when you hide or show channels or change theme
- Fixed: header buttons (like Outputs with its live dot) could wrap onto two lines in the wider themes, and strips could end up wider than their names needed. Header buttons now never wrap, Arcade, Block and Deco no longer add extra spacing around strips and keys, and strips are re-measured whenever you switch theme
- Fixed: the OLED black preview in the theme picker was unreadable while a light theme was active

## 0.11.1
- Fixed: the packaged Setup.exe and MSI could contain an older Sleekmeeter (the build script picked the first MSI it found). It now uses this version's MSI and checks its version
- **Setup.exe has no console window:** questions are normal Windows message boxes, it asks for permission once, and it can open Sleekmeeter when it's done
- Fixed: updating from an installed copy could leave Windows still reporting the old version. The updater now removes the old install and installs the new one in a single step
- **Cleaner Potato mixer:** the A4 and A5 buttons are hidden on each input by default. Turn them on in Settings → Extra outputs (only shown on Potato). A button still appears if that input already sends to it
- Fixed: the talk-over ducking "turn down" choices didn't always stick (they could reset when you closed Settings)
- **Setup.exe upgrades in place:** running Sleekmeeter-Setup.exe over an existing install now removes the old copy first (settings are kept) and installs the new one, instead of stopping at Windows' Change/Repair/Remove screen

## 0.11.0
- **Soundboard:** play wav, mp3, ogg and flac clips into your mix from buttons, shortcuts or chat, to any output device (like a Voicemeeter virtual input, so each sound is a channel you can route and fade)
- **Twitch chat commands:** `!brb`, `!scene`, `!sound` and more, from you, your mods or everyone. Joins chat anonymously; nothing is ever posted
- **Phone remote:** faders, mutes, Be right back, scenes, sounds and outputs from a phone on the same Wi-Fi, protected by a secret key in the address
- **Level history:** a graph of how loud each channel was over the last 3 hours, with clipping highlighted
- **Per-app routing:** choose which output each app plays to, from the Apps window
- New shortcut actions: load a scene, play a sound, stop all sounds

## 0.10.2
- Fixed: faders wobbled when turning Be right back off. Levels and mutes are now put back in an order that doesn't make Voicemeeter's fades fight each other

## 0.10.1
- **Update in one click:** **Update now and restart** downloads the new version, verifies it, installs it and reopens Sleekmeeter. MSI installs get one Windows permission prompt; the portable exe replaces itself

## 0.10.0
- **Installer:** a Windows MSI and a **Sleekmeeter-Setup.exe** that installs Voicemeeter first (downloaded from VB-Audio) if it's missing. The portable exe stays. Installed copies keep settings and scenes in `%APPDATA%\Sleekmeeter`
- **Be right back:** a **BRB** button (and shortcut) that mutes your mic, turns the game down and plays music, all with fades, then puts everything back exactly as it was. Set it up in Settings → Stream mode
- **OBS Studio link:** follow your OBS scenes (load a Voicemeeter scene, or start or end Be right back, when OBS changes scene), act when you go live or the stream ends, and show a **LIVE** tag in the header. Needs OBS 28 or newer with its WebSocket server on
- **Mic level check:** talk for 8 seconds and Sleekmeeter says whether your mic is too quiet or too loud and can set the fader for you, plus an optional warning when a channel goes over 0 dB
- **Per-game profiles:** automatic rules can also switch your outputs and theme while an app runs, and put them back when it closes
- **Backup and layout:** save and restore your settings, reset the window layout, and **Check my setup** to find out why something isn't working
- Fixed: the tray panel's remembered position could be lost when settings were saved from the mixer window

## 0.9.0
- **The tray panel is docked by default:** double-click the tray icon and it snaps flush against the taskbar and clock, in exactly the same spot every time, whichever edge the taskbar is on. The pin button in its header (or Settings → Tray volume panel) undocks it so you can drag it by the header; it remembers where you put it
- **Four new themes that change the whole look, not just the colours:** **Glass** (frosted cards, capsule faders), **Ink** (light, minimal, big thin numbers), **Neon** (glowing synth night) and **Terminal** (green phosphor). Two more arrive too: **Bubblegum** (pink, with heart faders and cute emoji channel icons) and **Clean** (the least clutter of any theme). The theme picker in Settings is collapsed to three themes with a **Show all 12 themes** button. Everything works the same in all of them, including the tray panel, mini mode and the volume overlay

## 0.8.0
- **Output profiles** (**Outputs** in the header): save the devices your outputs are using as a named setup, like Headphones or Speakers, and switch between setups in one click. Turn on **Auto** for a setup and Sleekmeeter switches to it by itself when one of its devices connects, such as when you turn on a different headset. Shortcuts can switch to a chosen profile or step to the next one, with the on-screen overlay naming it
- **Push to talk and push to mute** shortcuts that only act while you hold the keys. With push to talk the mic starts out muted, opens when you press the keys and closes a moment after you let go (**Mic stays open** in Settings, so the end of a word isn't cut off). Push to mute does the opposite, and a channel you had already muted stays muted
- **App volumes** (**Apps** in the header): a volume slider and mute for each app that is playing sound, the same controls as Windows' volume mixer, so you can turn Discord down or mute a browser without touching the rest. Apps that are playing show a green dot
## 0.7.0
- **Themes** (Settings → Appearance): Console, Midnight, Analog, Studio (light), Minimal and OLED black. Each one previews itself in the picker, and the tray panel and volume overlay follow the theme you pick. If you used "Pure black for OLED", you start on OLED black
- **Settings → About** shows the Sleekmeeter version you're running and the Voicemeeter it's connected to; the tray icon's tooltip shows the version too
- Sleekmeeter keeps a log (`logs/sleekmeeter.log` next to the exe) of what it does and anything that goes wrong: starting up, connecting to Voicemeeter, scenes, the recorder, devices coming and going, engine restarts, failed actions and crashes. **Open log file** in Settings → About shows it, ready to attach to a bug report. It never grows past about 2 MB

## 0.6.1
- Fixed: MP3 recordings came out loud and badly distorted. Voicemeeter's MP3 encoder reads its audio as 16-bit, so MP3 now always records at 16-bit (the recorder's other formats keep the bit depth you pick, 24-bit by default)
- Only one Sleekmeeter runs at a time: starting it again (for example from a pinned taskbar icon after closing the window to the tray) brings the running one back instead of opening a second copy
- The recorder shows how loud the recording is, and warns when it goes over 0 dB (which distorts the file) or when nothing is selected to record

## 0.6.0
- **Talk-over ducking:** other audio turns down while you talk and comes back when you stop. Pick the channel that talks, the channels to turn down, how much, and the level it starts at; the slider lights up with your voice so you can set it by eye. Ducked channels show **Ducking**, and their faders still move freely
- **Smooth fades:** mute fades out and unmute fades in; typed levels, double-click to 0 dB, volume shortcuts and scene changes glide instead of jumping. Fade times are in Settings, and fades can be turned off
- **Recorder** (Banana and Potato): record and play with Voicemeeter's built-in recorder from a new **Rec** button. Pick inputs or outputs to record, the format, a file to play (open or drop it on the window), where it plays and how loud. The clock runs in the header while recording
- **Devices that come back:** when headphones or another device Voicemeeter uses comes back after being unplugged or disconnected, Sleekmeeter restarts the audio engine for you (Settings → Audio devices)
- New shortcut actions: turn talk-over ducking on or off, and start or stop recording, with the on-screen overlay confirming each

## 0.5.2
- Remembers the window's size, position and maximized state between launches (if that spot's monitor is gone, it opens centred instead)
- First launch opens the window just wide enough for your mixer, centred, instead of a fixed size with empty space
- Leaving mini mode goes back to your remembered size
- Update notifications also find releases marked as pre-release

## 0.5.1
- Smaller fader caps on the main mixer (32×38 instead of 46×54)
- No more stray horizontal scrollbar in mini mode

## 0.5.0
- New look, "Console": each channel is a hardware module with a glowing LED meter, a machined fader cap in its own slot, backlit routing and mute keys, and a big dB readout you can click to type a level
- Pure black theme for OLED screens (Settings → Appearance), also used by the tray panel and volume overlay
- Faster: meters and faders animate on the GPU without layout or repainting (in testing, repaints over 3 s of live meters dropped from about 2,500 to 4), and the meter loop idles when nothing moves
- Meter colours sit at their true levels: yellow from −9 dB, red above 0 dB, lined up with the fader scale
- Mica and Acrylic backdrops removed in favour of the new look

## 0.4.1
- Looks at home on Windows 11: Segoe UI Variable, Mica window backdrop, Acrylic tray panel, Fluent buttons, corners, focus rings and scrollbars, and toggle switches in Settings
- The connection dot pulses slowly while Voicemeeter is connected
- Each strip is as wide as its name, so names like "Speakers (Realtek(R) Audio)" show in full; mini mode and the tray panel widen their name column to match
- Input and output sections stay centred instead of stretching across a wide window
- Mute gets its own row on input strips, with Solo and Mono below
- The window appears once it's drawn, without a blank flash

## 0.4.0
- Works with Voicemeeter Standard and Potato as well as Banana; the layout adapts to the edition you run, with a denser layout for Potato's 16 channels
- **Start Voicemeeter** launches the edition you used last
- Update notifications: a header button when a newer release is on GitHub, with an option to skip a version or turn the check off
- Switch scenes automatically when an app starts or closes, set up in **Scenes → Switch automatically**

## 0.3.1
- Tray volume panel sizes itself to its content, no empty space at the bottom
- Screenshots in the README

## 0.3.0
- Right-click a fader (or press Enter on it) to type an exact level, like `-10`, `-10db` or `+3 dB`
- Double-click the tray icon for a pinned volume panel above the tray; also in the tray menu as **Open volume panel**
- Browser right-click menu removed outside text fields

## 0.2.0
- Channel colors, icons and hiding; LED-style meters
- Channel panel: device picker, pan, compressor, gate, EQ for virtual inputs, bus modes
- Mini mode and keep-on-top
- Global shortcuts with a shortcut recorder
- Volume overlay when levels change from another app, a MIDI controller or a Stream Deck
- Start with Windows, start Voicemeeter automatically, hide Voicemeeter's own window

## 0.1.0
- First version: fader-meters, routing, mute/solo/mono, renaming, scenes, tray icon
