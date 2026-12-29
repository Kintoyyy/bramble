<div align="center">

<h1><img src="docs/images/banner.png" alt="Bramble: the touch keyboard and trackpad for Windows 11 tablets" width="100%"></h1>

A free on-screen keyboard for Windows 11 tablets, with a trackpad beside the keys. It takes the
place of the built-in touch keyboard, fixes your typos, and stays out of the way in a terminal.

**[Try it in your browser](https://kintoyyy.github.io/bramble/)**

[![Download](https://img.shields.io/github/v/release/Kintoyyy/bramble?style=flat-square&label=download&color=4C8DFF)](https://github.com/Kintoyyy/bramble/releases/latest)
![Windows 11](https://img.shields.io/badge/Windows_11-ARM64-4C8DFF?style=flat-square)
![Rust](https://img.shields.io/badge/Rust-2024_edition-E97B2E?style=flat-square&logo=rust&logoColor=white)
![One file](https://img.shields.io/badge/one_.exe-under_1_MB-35A85F?style=flat-square)
![Offline](https://img.shields.io/badge/works-offline-8B6CF2?style=flat-square)
[![License: MIT](https://img.shields.io/badge/license-MIT-5F6368?style=flat-square)](LICENSE)

<br>

<img src="docs/images/demo.gif" alt="A tour of Bramble: word suggestions, holding a key for accents, the trackpad and its scroll strip, the clipboard, split and mini mode, media buttons and themes" width="900">

**[Download](https://github.com/Kintoyyy/bramble/releases/latest/download/Bramble.exe)** · [Install](#install) · [Themes](#themes) · [Modes](#three-modes) · [Typing](#typing) · [Trackpad](#trackpad) · [Clipboard](#clipboard) · [Command keys](#command-keys) · [Apps](#a-setup-for-each-app) · [Action bar](#action-bar) · [Settings](#settings) · [Build](#build)

</div>

## Why

A tablet makes an awkward computer for servers and remote desktops: there is no trackpad, and the
on-screen keyboard is made for short messages.

Bramble is a full keyboard with a trackpad beside it, and the desktop makes room for it. It was
built on and for the Xiaomi Pad 5 (Nabu) running Windows 11 on ARM.

- **Full keyboard:** Esc, Tab, Ctrl, Alt, Win and arrows, plus F1 to F12 if you want them.
- **A real trackpad:** tap, right-click, drag, flick to scroll, swipe to go back. Fold it away
  when you don't need it, or let it hide by itself in text boxes.
- **Made for holding the tablet:** scroll with one thumb, type with both on the split keyboard.
- **Hold a key** for its symbol or accents, like on a phone.
- **A clipboard that remembers:** long texts and pictures, one tap to paste, pin what you use often.
- **Select, Copy and Paste** always one tap away, and safe in a terminal.
- **Command keys:** save a command once, then type it with one tap.
- **Adapts to the app:** F1 to F12 in a terminal, the trackpad in a browser, or whatever you choose.
- **Your own action bar,** with pause, next and volume while something plays.
- **Navigation page** for apps and websites: back, tabs, find, zoom, snap, switch app.
- **Learns how you type:** fixes typos and gets used to where your taps land.
- **Light on the tablet:** drawn by the GPU, and no processor time while idle.

## Themes

Fifteen themes and six accent colors, or make your own.

![All fifteen themes: Modern, Light, Glass, Clear, BlackBerry, Onyx, Midnight, Ocean, Forest, Terminal, Sunset, Aurora, Ice, Sakura and Sand](docs/images/themes.png)

Glass and Clear have nothing behind their keys, so your wallpaper shows as it is, and so does
anything else that is open there. Settings > Themes > "Glass and Clear background" can blur it or
add a dark tint instead.

Tap the pencil on any theme to change its colors, transparency, key edges and shadow. A built-in
theme stays as it is; you edit a copy. Your themes are small text files in
`%APPDATA%\Bramble\themes`, so you can also edit them by hand or share them.

![Theme editor](docs/images/modern-editor.png)

## Three modes

**Full** docks across the bottom, and the desktop shrinks so nothing is hidden behind it.

![Full mode in landscape](docs/images/glass-landscape.png)

**Split** moves the keys to both edges for your thumbs. The rows keep the offsets of a normal
keyboard, so your fingers find everything where they expect it.

![Split mode](docs/images/modern-split.png)

Turn the tablet and the keys keep their size and distance; only the trackpad gets wider.

![Split mode in landscape](docs/images/modern-split-landscape.png)

**Mini** floats. Drag it by the bar at the bottom, resize it by the corner.

<img src="docs/images/modern-mini.png" alt="Mini mode" width="480">

### Showing and hiding it

- Tap a text box and it opens. Tap something else and it closes again.
- Tap Bramble's icon in the taskbar to open or hide it at any time. Opened this way, it stays until
  you hide it.
- While hidden, a small floating button can wait on the screen. Drag it where you like, or hold it
  and choose "Hide floating button".

Opening, closing and the floating button each have a switch under Settings > General.

## Navigate apps and websites

The four-arrow button swaps the letters for this page.

![Navigation page](docs/images/modern-navigate.png)

## Typing

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/images/light-typing.png">
  <img src="docs/images/modern-typing.png" alt="Word suggestions above the keys while typing">
</picture>

Hold a key and its other characters come up: the symbol printed on it first, then accents. Slide to
the one you want and let go, or slide down to keep the letter. Keys without other characters repeat.

![Holding e shows é, è, ê and ë](docs/images/modern-hold.png)

| Do this | To get this |
| --- | --- |
| Slide on the space bar | Move the text cursor, in any direction |
| Press Space after a typo | `keyvoard` becomes `keyboard` |
| Press Backspace right after that | Your own spelling comes back, and stays |
| Tap Shift, Ctrl, Alt or Fn | It applies to the next key. Tap twice to lock it. |
| Tap **Select**, then arrows or trackpad | Select text. Copy, Cut or Paste ends it. |
| Tap **Copy** / **Paste** | Ctrl+Insert / Shift+Insert, which never interrupt a running command |
| Tap **Stop** (red square) | Ctrl+C. With Fn: Ctrl+D |
| Press Fn + Del | Ctrl+Alt+End, which Remote Desktop turns into Ctrl+Alt+Del |

### Private by design

- In **terminals, remote sessions, code editors and password boxes** nothing is corrected,
  suggested or remembered. Every key is sent exactly as pressed.
- Bramble has no network code. What it learns stays in `%APPDATA%\Bramble`, and
  Settings > General > "Forget what I typed" erases it.
- An unknown word is only remembered after you have used it three times.

Corrections and suggestions are for English.

## Trackpad

| On the trackpad | |
| --- | --- |
| One finger | Move the pointer. Slow movements are finer. |
| Tap | Click |
| Two-finger tap, or hold still and lift | Right-click |
| Two fingers up or down | Scroll. Flick to keep rolling, touch to stop. Hold Ctrl to zoom. |
| Two fingers left / right | Back / forward in browsers. This can be swapped, or scroll sideways instead. |
| Tap, then drag | Drag |

The pointer hides three seconds after you let go. That time can be changed too.

### Shortcuts

Settings > Trackpad > "Trackpad shortcuts" gives each of these a mouse button or any button of the
action bar: holding still, tapping or holding with two fingers, tapping one of the two top corners,
and tapping or swiping with three fingers.

![Trackpad shortcuts](docs/images/modern-gestures.png)

Windows uses three fingers on the screen itself, to switch apps for example. To have them here,
turn off "Three- and four-finger touch gestures" in Windows under Bluetooth & devices > Touch. The
button at the bottom of that page takes you there.

**The slim strip beside it** scrolls with one thumb, so you can hold the tablet with both hands. It
works like a scroll bar: slide down to go down, flick to keep rolling, tap an arrow for one step or
hold it to keep going. Put it on the left, on the right, or turn it off under Settings > Trackpad.

## Clipboard

The clipboard button shows what you copied, including pictures and very long texts. It opens in the
trackpad's place, so you can keep typing, and the trackpad comes back once you have pasted.

![Clipboard](docs/images/modern-clipboard.png)

- Tap a clip to paste it. Open it to read all of it first.
- **Pin** keeps a clip across restarts.
- **Type it out** sends a text key by key, for consoles in a browser and remote screens where
  pasting does not work. Touch the keyboard to stop it.

Clips are kept in memory and are gone when Bramble exits; only pinned ones are saved, in
`%APPDATA%\Bramble\clips`. What password managers mark as private is never read.

## Command keys

Save the commands you type every day and give them a name. One tap types the whole command and, if
you like, presses Enter. The page opens in the trackpad's place, and Bramble's own keys fill in a new
one.

![Command keys](docs/images/modern-commands.png)

It opens from Settings > Keyboard > "Command keys", or from the **Commands** button, which is on the
action bar in terminals and remote sessions and can be added anywhere else.

They are kept in `%APPDATA%\Bramble\commands.txt`, one on each line, so you can also edit them there.
It is a plain text file: do not put passwords in it.

## A setup for each app

Bramble changes with the app you are in, and back again when you leave.

| | F1 to F12 | Trackpad | Action bar |
| --- | --- | --- | --- |
| **Terminals** | On | As usual | Commands, find, zoom, new tab, Stop |
| **Remote sessions** | As usual | On | Commands, cut, undo, Stop |
| **Browsers** | As usual | On | Back, forward, reload, find, tabs |

![In a terminal](docs/images/modern-terminal.png)

Every part of this can be changed or set to "As usual" under Settings > Apps. If you show or hide
the trackpad by hand, that holds until you go to another kind of app.

## Action bar

Settings > Keyboard > "Customize action bar" lets you choose from 45 buttons. Tap one to add or
remove it, drag it to move it. Terminals, remote sessions and browsers can each have a bar of their own.

![Arranging the action bar](docs/images/modern-bar.png)

While music or a video plays, pause, next and volume buttons join the bar. They go away again when
it ends, and one switch turns them off for good.

![Media buttons in the action bar](docs/images/modern-media-landscape.png)

## Settings

Everything can be fine-tuned, from key spacing and letter size to thumb reach and how far a flick rolls.

| Themes | Keyboard |
| :---: | :---: |
| ![Themes](docs/images/modern-settings-themes.png) | ![Keyboard settings](docs/images/modern-settings-keyboard.png) |
| **Trackpad** | **Look** |
| ![Trackpad settings](docs/images/modern-settings-trackpad.png) | ![Look settings](docs/images/modern-settings-look.png) |

## Install

**[Download Bramble.exe](https://github.com/Kintoyyy/bramble/releases/latest/download/Bramble.exe)**
(Windows 11 on ARM64) and run it once, from anywhere. It

1. copies itself to `%LOCALAPPDATA%\Programs\Bramble` and adds itself to the Start menu,
2. starts right when you sign in and waits, hidden, until you need it,
3. stops the Windows keyboard from popping up, and opens itself when you tap a text box.

Points 2 and 3 can be turned off under Settings > General. Running a newer `Bramble.exe` updates it.
Exiting from the tray menu lets the Windows keyboard pop up again, so you are never left without one.

> [!NOTE]
> The file is not signed, so Windows may show "Windows protected your PC" the first time. If you
> would rather not run it, [build it yourself](#build). Each
> [release](https://github.com/Kintoyyy/bramble/releases) lists the SHA-256 of its file.

<details>
<summary><b>Remove it, or try it without installing</b></summary>
<br>

To remove Bramble, turn off "Start with Windows", exit from the tray menu, and delete
`%LOCALAPPDATA%\Programs\Bramble`, `%APPDATA%\Bramble` and the Start menu shortcut.

`Bramble.exe --portable` runs it from where it is and changes nothing about Windows.

</details>

### Limits

- To type into programs that run as administrator, use "Restart as administrator" in the tray menu.
  Windows ignores simulated typing there otherwise.
- The sign-in screen and UAC prompts always use the Windows keyboard. Windows does not let
  programs replace it there.
- Only tested on the Xiaomi Pad 5 so far.

## Build

Only needed if you want to change something, or would rather not use the download. You need
[Rust](https://rustup.rs) with the `aarch64-pc-windows-gnullvm` toolchain, and
[llvm-mingw](https://github.com/mstorsjo/llvm-mingw/releases) for ARM64 with its `bin` folder on
`PATH`. Visual Studio is not needed.

```powershell
cargo build --release
```

The result is `target\release\bramble.exe`. The tests run with

```powershell
cargo test
```

<details>
<summary><b>More tools</b></summary>
<br>

| Command | What it does |
| --- | --- |
| `cargo run --example snapshot -- <folder>` | Draws every theme and settings page to PNG files, including the pictures above |
| `cargo run --example demo -- <file.gif>` | Makes the animation at the top of this page |
| `cargo run --example website -- docs/data.js` | Writes the keys and themes that the [website](https://kintoyyy.github.io/bramble/) uses |
| `cargo run --example paint_time` | Measures how long drawing takes |
| `cargo run --example e2e -- <bramble.exe> <folder>` | Drives the real keyboard with simulated touches for a few minutes. Exit Bramble first, and leave the tablet alone while it runs. With `new` at the end it only checks the latest features, in under a minute. |

</details>

<details>
<summary><b>Where things are in the code</b></summary>
<br>

| File | Job |
| --- | --- |
| `src/layout.rs` | Keys, modes and geometry. Change keys here. |
| `src/settings.rs`, `panel.rs` | Every setting with its default, and the settings screen |
| `src/theme.rs`, `wallpaper.rs` | Colors, and the blurred wallpaper behind frosted themes |
| `src/render.rs`, `render/`, `motion.rs` | Drawing (Direct2D), Material Design controls and animations |
| `src/app/page.rs`, `editor.rs`, `scroll.rs` | Pages that replace the keys, the theme editor, scrolling them |
| `src/bar.rs`, `media.rs` | The action bar and arranging it, and knowing what is playing |
| `src/clips.rs`, `clipboard.rs` | The clipboard, and following the one of Windows |
| `src/commands.rs` | Command keys and the page they are on |
| `src/apps.rs` | Which programs are terminals, remote sessions or browsers |
| `src/hold.rs` | Other characters of a key that is held |
| `src/words.rs`, `words.txt`, `aim.rs` | Finding the word that was meant, and learning how taps miss |
| `src/mods.rs`, `slide.rs`, `trackpad.rs`, `gestures.rs`, `pointer.rs` | Sticky modifiers, space-bar sliding, the trackpad and its shortcuts, keeping the pointer off the keyboard |
| `src/app.rs`, `typing.rs` | What each finger does and sends, and the word being typed |
| `src/helper.rs` | Asks Windows about the text box and about spelling |
| `src/setup.rs`, `autostart.rs` | Installing, starting at sign-in, replacing the Windows keyboard |
| `src/dock.rs` | Reserving screen space, moving windows out of the way |
| `src/main.rs`, `tray.rs`, `input.rs` | Windows and timers, tray menu, sending keys |
| `src/about.rs` | Version, license and credits for the About page |
| `docs/` | The website, with a small copy of the keyboard in `keyboard.js`, and `llms.txt`, a summary for AI assistants |
| `AGENTS.md` | Notes for AI coding assistants |

</details>

## License and credits

Bramble is free and open source under the [MIT License](LICENSE).

It is built with [windows-rs](https://github.com/microsoft/windows-rs) and the Rust standard library,
and compiled with [llvm-mingw](https://github.com/mstorsjo/llvm-mingw). Buttons, sliders and switches
follow Google's [Material Design 3](https://m3.material.io). All licenses are in
[THIRD-PARTY.txt](THIRD-PARTY.txt), and in the app under Settings > About.

---

<div align="center">
<sub>The BlackBerry theme is a tribute to those keyboards. Bramble is not affiliated with BlackBerry, Google, Microsoft or Xiaomi.</sub>
</div>
