<div align="center">

# Inlay

**A live view of your keyboard, mouse and gamepad, drawn over any game or app.**

[![Platform: Windows 10/11](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078d4.svg)](#install)
[![License: Mixed](https://img.shields.io/badge/license-Mixed-orange.svg)](#license)
[![Total Downloads](https://img.shields.io/github/downloads/NekoPoint/inlay/total?style=for-the-badge&label=Total%20Downloads)](https://github.com/NekoPoint/inlay/releases)

[![Latest Release Downloads](https://img.shields.io/github/downloads/NekoPoint/inlay/latest/total?style=for-the-badge&label=Latest%20Release)](https://github.com/NekoPoint/inlay/releases/latest)

by [Vaelit (NekoPoint)](https://github.com/NekoPoint)

</div>

---

Inlay puts your inputs on screen for streams, tutorials and recordings. It draws a transparent window that stays on top and ignores clicks, so whatever is underneath keeps working. Install it or run it from a folder; OBS is optional.

| Start screen | Profile editor |
|---|---|
| ![Start screen: where the overlay shows, OBS address and profile cards](docs/images/home.png) | ![Profile editor: the widget canvas with options](docs/images/profiles.png) |

| Styles | |
|---|---|
| ![Styles page: keyboard style cards and fine-tuning](docs/images/styles.png) | |

## What you can show

| Widget | Shows |
|---|---|
| Keyboard | Pressed keys |
| Mouse | Buttons and wheel |
| Movement ring | Which way the cursor is moving |
| Speed | How fast the mouse is moving |
| Flick | Sudden, fast mouse jumps |
| Gamepad | Xbox and DualSense controllers |
| Clicks per second | Clicks and key presses in the last second, with the best one so far |

![Gamepad styles: Carbon, Ceramic and Strip](docs/images/gamepads.png)

## How it behaves

- **Safe in games.** Input is read through Raw Input while the game keeps focus. Nothing is hooked or injected.
- **Invisible to the mouse.** The window has no background, sits above everything and passes every click through. You set the opacity of idle outlines and of pressed keys separately.
- **Your look.** Sixteen keyboard, nine mouse and five gamepad styles, chosen independently. Each can be tuned: colors, shape, depth, glow, font and size.
- **Your language.** English, Russian or Spanish, following Windows unless you pick one.
- **Your layout.** Add widgets to a canvas and drag them where you want, with undo, a grid and snapping. Individual keys or whole key groups can be hidden. Saving applies the change immediately.
- **Your styles.** Save a tuned look as a file, edit it, share it.
- **Per-game profiles.** A profile can switch on by itself while its game is in front.
- **Cursor effects.** Click marks, a highlight, a trail and scroll arrows, kept per profile, with your own saved presets. They show on screen and in OBS.
- **Updates.** A button in Settings, or `inlay-update.exe`; profiles and settings stay.
- **OBS in one button.** **Set up OBS** asks what your viewers should see and builds the scenes itself.
- **Made for OBS.** Add the overlay as a Browser Source for true transparency: no window to keep open and no color key. You can also show it on your own screen while keeping it out of recordings.

## Install

Download **`inlay-v<version>-setup.exe`** from the [Releases](https://github.com/NekoPoint/inlay/releases/latest) page and run it. The zip is for running without installing.

| File | Inside |
|---|---|
| `inlay-v<version>-setup.exe` | Installs to Program Files; profiles and settings live in `%APPDATA%\Inlay` |
| `inlay-<version>-windows-x64.zip` | `inlay.exe`, `LICENSE-MIT`, `LICENSE-VPSL`, `THIRD_PARTY_LICENSES.html` |

Run the installer, or extract the zip to a folder of its own and run `inlay.exe`. On its first start an installed copy brings over the profiles and settings of the portable one you used before (found through its desktop shortcut, autostart entry, or a folder in Downloads, Desktop or Documents); otherwise copy them into `%APPDATA%\Inlay` yourself.

- Windows 10 or 11, 64-bit.
- The installer asks for admin rights. Its optional **above the Start menu** box signs the installed `inlay.exe` with a certificate made on your PC (the private key is deleted right away) and trusts it; uninstalling removes it. Otherwise admin rights are needed only for games that themselves run as administrator.
- The downloads are unsigned, so SmartScreen may warn on first launch. Choose **More info**, then **Run anyway**.

## First run

1. Launch `inlay.exe`. The overlay appears in the bottom-left corner and the app window opens.
2. On the start screen pick where the overlay is shown and click a profile to use it. For OBS, press **Set up OBS**.
3. In the profile that opens, edit its widgets and placement, then press **Save**.
4. Open **Styles** to choose the keyboard and mouse look.
5. Close the window. Inlay keeps running in the tray. Double-click the tray icon to bring the window back, and use `Ctrl+Alt+F12` to hide or show the overlay.

## Your data

Inlay only draws what you press. It doesn't record keystrokes and sends nothing off your computer. The one network listener is the OBS Browser Source server, bound to `127.0.0.1`. See [SECURITY.md](SECURITY.md) for details.

A portable copy keeps everything beside the exe: `profiles/`, `settings.toml`, `state.toml` and `logs/`; to remove it, switch off **Start with Windows** in Settings and delete the folder. An installed copy keeps them in `%APPDATA%\Inlay`; uninstall it from Windows **Apps**, then delete that folder if you don't want them.

## Docs

- [Usage guide](docs/USAGE.md): the app window, profile files, every widget option, OBS setup and known limits.
- [Development guide](docs/DEVELOPMENT.md): running from source, tests, stack and architecture.
- [Design system](DESIGN.md): colors, type, spacing and controls of the app window.
- [Changelog](CHANGELOG.md)

## Build from source

Requires Windows and [Rust](https://rustup.rs) 1.95 or newer.

```
git clone https://github.com/NekoPoint/inlay.git
cd inlay
cargo run --release
```

## Contributing

See the [contributing guide](CONTRIBUTING.md). Report security issues as described in [SECURITY.md](SECURITY.md).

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
