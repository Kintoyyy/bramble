<div align="center">

# Bramble

**A touch keyboard and trackpad for Windows 11 tablets.**<br>
It takes the place of the built-in one, fixes your typos, and stays out of the way in a terminal.

[![Download](https://img.shields.io/github/v/release/Kintoyyy/bramble?style=flat-square&label=download&color=4C8DFF)](https://github.com/Kintoyyy/bramble/releases/latest)
![Windows 11](https://img.shields.io/badge/Windows_11-ARM64-4C8DFF?style=flat-square)
![Rust](https://img.shields.io/badge/Rust-2024_edition-E97B2E?style=flat-square&logo=rust&logoColor=white)
![One file](https://img.shields.io/badge/one_.exe-under_1_MB-35A85F?style=flat-square)
![Offline](https://img.shields.io/badge/works-offline-8B6CF2?style=flat-square)

<br>

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/images/light-typing.png">
  <img src="docs/images/modern-typing.png" alt="Bramble while typing: word suggestions on top, the last key lit up, and a finger moving on the trackpad" width="900">
</picture>

**[Download](https://github.com/Kintoyyy/bramble/releases/latest/download/Bramble.exe)** · [Install](#install) · [Themes](#themes) · [Modes](#three-modes) · [Typing](#typing) · [Settings](#settings) · [Build](#build)

</div>

## Why

A tablet makes an awkward computer for servers and remote desktops: there is no trackpad, and the
on-screen keyboard is made for short messages.

Bramble is a full keyboard with a trackpad beside it, and the desktop makes room for it. It was
built on and for the Xiaomi Pad 5 (Nabu) running Windows 11 on ARM.

- **Full keyboard:** Esc, Tab, Ctrl, Alt, Win and arrows, plus F1 to F12 if you want them.
- **A real trackpad:** tap, right-click, scroll, drag. Fold it away when you don't need it.
- **Select, Copy and Paste** always one tap away, and safe in a terminal.
- **Navigation page** for apps and websites: back, tabs, find, zoom, snap, switch app.
- **Learns how you type:** fixes typos and gets used to where your taps land.
- **Light on the tablet:** drawn by the GPU, and no processor time while idle.

## Themes

Five themes and six accent colors.

| Glass | Clear |
| :---: | :---: |
| ![Glass theme](docs/images/glass-full.png) | ![Clear theme](docs/images/clear-full.png) |
| **Light** | **BlackBerry** |
| ![Light theme](docs/images/light-full.png) | ![BlackBerry theme](docs/images/blackberry-full.png) |

The fifth, Modern, is the default and is used in most of the pictures below.

## Three modes

**Full** docks across the bottom, and the desktop shrinks so nothing is hidden behind it.

![Full mode in landscape, with the F1 to F12 row](docs/images/glass-landscape.png)

**Split** moves the keys to both edges for your thumbs.

![Split mode](docs/images/modern-split.png)

**Mini** floats. Drag it by the bar at the bottom, resize it by the corner.

<img src="docs/images/modern-mini.png" alt="Mini mode" width="480">

Hide leaves a small floating button. Tap it to bring the keyboard back, or just tap a text box.

## Navigate apps and websites

The four-arrow button swaps the letters for this page.

![Navigation page](docs/images/modern-navigate.png)

## Typing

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

| On the trackpad | |
| --- | --- |
| One finger | Move the pointer. Slow movements are finer. |
| Tap / two-finger tap | Click / right-click |
| Two fingers | Scroll. Hold Ctrl to zoom. |
| Tap, then drag | Drag |

### Private by design

- In **terminals, remote sessions, code editors and password boxes** nothing is corrected,
  suggested or remembered. Every key is sent exactly as pressed.
- Bramble has no network code. What it learns stays in `%APPDATA%\Bramble`, and
  Settings > General > "Forget what I typed" erases it.
- An unknown word is only remembered after you have used it three times.

Corrections and suggestions are for English.

## Settings

| Appearance | Keyboard |
| :---: | :---: |
| ![Appearance settings](docs/images/modern-settings-appearance.png) | ![Keyboard settings](docs/images/modern-settings-keyboard.png) |
| **Trackpad** | **General** |
| ![Trackpad settings](docs/images/modern-settings-trackpad.png) | ![General settings](docs/images/modern-settings-general.png) |

## Install

**[Download Bramble.exe](https://github.com/Kintoyyy/bramble/releases/latest/download/Bramble.exe)**
(Windows 11 on ARM64) and run it once, from anywhere. It

1. copies itself to `%LOCALAPPDATA%\Programs\Bramble` and adds itself to the Start menu,
2. starts with Windows, as a small floating button until you need it,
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
- The sign-in screen and UAC prompts always use the Windows keyboard.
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
| `cargo run --example paint_time` | Measures how long drawing takes |
| `cargo run --example e2e -- <bramble.exe> <folder>` | Drives the real keyboard with simulated touches for about a minute. Exit Bramble first, and leave the tablet alone while it runs. |

</details>

<details>
<summary><b>Where things are in the code</b></summary>
<br>

| File | Job |
| --- | --- |
| `src/layout.rs` | Keys, modes and geometry. Change keys here. |
| `src/settings.rs`, `panel.rs` | Every setting with its default, and the settings screen |
| `src/theme.rs`, `wallpaper.rs` | Colors, and the blurred wallpaper behind Glass |
| `src/render.rs`, `motion.rs` | Drawing (Direct2D) and animations |
| `src/words.rs`, `words.txt`, `aim.rs` | Finding the word that was meant, and learning how taps miss |
| `src/mods.rs`, `slide.rs`, `trackpad.rs` | Sticky modifiers, space-bar sliding, gestures |
| `src/app.rs`, `typing.rs` | What each finger does and sends, and the word being typed |
| `src/helper.rs` | Asks Windows about the text box and about spelling |
| `src/setup.rs` | Installing, starting with Windows, replacing the Windows keyboard |
| `src/dock.rs` | Reserving screen space, moving windows out of the way |
| `src/main.rs`, `tray.rs`, `input.rs` | Windows and timers, tray menu, sending keys |

</details>

---

<div align="center">
<sub>The BlackBerry theme is a tribute to those keyboards. Bramble is not affiliated with BlackBerry, Xiaomi or Microsoft.</sub>
</div>
