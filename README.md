<div align="center">

# Inlay

**Show your keyboard, mouse and gamepad input on top of any app or game.**

[![Platform: Windows 10/11](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078d4.svg)](#download)
[![License: Mixed](https://img.shields.io/badge/license-Mixed-orange.svg)](#license)
[![Total Downloads](https://img.shields.io/github/downloads/NekoPoint/inlay/total?style=for-the-badge&label=Total%20Downloads)](https://github.com/NekoPoint/inlay/releases)

[![Latest Release Downloads](https://img.shields.io/github/downloads/NekoPoint/inlay/latest/total?style=for-the-badge&label=Latest%20Release)](https://github.com/NekoPoint/inlay/releases/latest)

by [Vaelit (NekoPoint)](https://github.com/NekoPoint)

</div>

---

Inlay is a transparent, click-through input overlay for Windows. It's a single native exe: no browser, no installer, and you don't need OBS to use it.

## Features

- **Widgets:** keyboard, mouse, mouse movement ring, mouse speed, flick indicator, Xbox and DualSense gamepads.
- **Works in games:** reads input through Raw Input while the game has focus. No input hooks, no injection.
- **Stays out of the way:** always on top, with no background, and clicks go straight through it. Opacity is adjustable, separately for outlines and for what you press.
- **Styles:** Classic Outline, Modern, Minimal, Neon, Flat, Glass and Gaming for the keyboard; Base, Minimal Outline, Solid, Cyber and Modern Gaming for the mouse, picked separately. Every style can be fine-tuned: colors, shape, depth, glow, font and sizes.
- **Profiles:** build layouts from widgets in rows and columns, or drag widgets and single keys on a canvas in Arrange mode, with undo, grid and snap. Hide single keys or whole key groups. Saved changes apply at once.
- **Ready for OBS:** add it as a Browser Source with real transparency (no window to keep open, no color key), or show it on screen but leave it out of recordings.

| Profiles | Editor |
|---|---|
| ![Start screen: where the overlay shows, OBS address and profile cards](docs/images/home.png) | ![Profile editor: widgets, arrange and placement with a live preview](docs/images/profiles.png) |

| Styles | Arrange |
|---|---|
| ![Styles page: keyboard style cards and fine-tuning](docs/images/styles.png) | ![Arrange mode: drag widgets and keys on a canvas](docs/images/arrange.png) |

---

## Download

Get the zip from the Releases page of this repository.

| File | Contents |
|---|---|
| `inlay-<version>-windows-x64.zip` | `inlay.exe`, `LICENSE-MIT`, `LICENSE-VPSL`, `THIRD_PARTY_LICENSES.html` |

Unzip it into its own folder and run `inlay.exe`.

- Windows 10 or 11, 64-bit
- No installer and no admin rights, except for games that run as administrator
- The exe isn't code-signed, so Windows SmartScreen may warn you the first time: choose **More info**, then **Run anyway**

---

## Quick start

1. Start `inlay.exe`. The overlay appears at the bottom left, and the app window opens on the first run.
2. On the start screen, choose where the overlay shows and press **Show** on a profile. For OBS, copy the Browser Source address.
3. Click a profile card to edit it: widgets, arrange, placement. Press **Save** when you're done.
4. On **Styles**, pick how the keyboard and the mouse look.
5. Close the window. The overlay keeps running in the tray: double-click the tray icon to reopen the window, and press `Ctrl+Alt+F12` to hide or show the overlay.

---

## Privacy

Inlay only draws your input. It sends nothing off your PC (the only server is the OBS Browser Source on `127.0.0.1`) and doesn't save what you type. Details are in [SECURITY.md](SECURITY.md).

---

## Documentation

- [Usage guide](docs/USAGE.md): the app window, profile files, every widget option, OBS setup, and known limits.
- [Development guide](docs/DEVELOPMENT.md): running from source, tests, stack, and architecture.
- [Design system](DESIGN.md): colors, type, spacing and controls of the app window.
- [Changelog](CHANGELOG.md)

---

## Build from source

You need [Rust](https://rustup.rs) 1.95 or newer and Windows.

```
git clone https://github.com/NekoPoint/inlay.git
cd inlay
cargo run --release
```

---

## Notes

- Profiles, settings and logs live next to the exe (`profiles/`, `settings.toml`, `state.toml`, `logs/`). To remove every trace, turn off **Start with Windows** in Settings, then delete the folder.
- Third-party licenses are in `THIRD_PARTY_LICENSES.html` in the zip.

---

## Contributing

Read the [contributing guide](CONTRIBUTING.md). For security problems, see [SECURITY.md](SECURITY.md).

---

## License

Inlay uses **component-specific licensing**. Different parts of the project may be
covered by different licenses:

- **Original Inlay materials** independently created by
  [Vaelit (NekoPoint)](https://github.com/NekoPoint) are covered by the
  [Vaelit Proprietary Software License](LICENSE-VPSL)
  (VPSL), to the extent that Vaelit is legally entitled to license those
  materials under its terms.
- **Materials originating from
  [Overlay Input](https://github.com/m51v5/overlay-input)** remain under the
  MIT License wherever they are covered by the original MIT license. The
  applicable MIT copyright and permission notices are provided in
  [`LICENSE-MIT`](LICENSE-MIT).
- **Other third-party materials** remain under their respective licenses.
  See [`THIRD_PARTY_LICENSES.html`](THIRD_PARTY_LICENSES.html) for the notices
  included with the release.

### Modifying Inlay

If you want to create a modified version of Inlay, check the license that
applies to each component first. The MIT-licensed parts may be used under the
permissions and conditions of the MIT License. That does **not** automatically
give you permission to modify, extract, reuse, or redistribute original Inlay
materials covered by the VPSL. Those materials remain subject to the VPSL.

If your goal is to modify the original project on which Inlay is based, we
recommend starting from the original
[Overlay Input repository](https://github.com/m51v5/overlay-input) and
following its MIT License.

The VPSL does not replace or restrict permissions independently granted by
the MIT License or any other applicable third-party license.
