# Changelog

## 0.5.0

### Added

- **Russian and Spanish** in the app window and the tray. Inlay starts in the language of Windows; change it under **Settings**.
- Three gamepad styles: **Carbon** (matte black, colored letters), **Ceramic** (white and black with a blue light bar) and **Strip** (only the controls, in one slim row).
- A **Gamepad** tab on the Styles page: pick a style and set its pressed, released and stick colors and glow.

### Changed

- The Styles page has one opacity slider, for the open tab, instead of two side by side.

### Fixed

- The Styles page no longer runs past the right edge when the window is at its starting width or narrower.
- Profile cards no longer overlap when they wrap to a second row.
- **Quit** in the tray with unsaved changes brings the window with the question to the front instead of leaving it behind other windows.

## 0.4.0

### Added

- **Set up OBS:** a button that asks what viewers should see and builds the scenes in OBS itself.
- **Clicks per second** widget: clicks and key presses in the last second, with the best second so far.
- **Cursor effects in OBS:** a second Browser Source, `http://127.0.0.1:7381/cursor`, carries them.
- **Installer** (`inlay-v*-setup.exe`): installs to Program Files with a Start menu entry and an uninstaller; profiles and settings live in `%APPDATA%\Inlay`; on its first start it brings over those of the portable copy you used before. Optionally lets cursor effects show above the Start menu. The zip stays for portable use.

### Changed

- Clicking a profile card puts it on the overlay as well as opening it.
- Cursor effects belong to the profile: each one can have its own, and they switch with it (per-game profiles included). Profiles without their own keep using the ones you had.

### Fixed

- Cursor effects stay above context menus, tooltips and the taskbar.
- **Styles** and **Cursor** edit the profile that is on the overlay, so **Save** no longer lands in the one that was open before.
- The OBS Browser Source no longer stops showing after its page has been reloaded a few times.

## 0.3.0

### Changed

- The profile editor has one **Widgets** canvas instead of the layout tree and the Arrange tab: add, drag and delete widgets there, and click one for its options. Existing profiles look as before until you move, add or delete something.

### Added

- **Create desktop shortcut** on the Settings page.
- Eight keyboard styles: Typewriter, Hive, Racing, Pixel, HUD, Candy, Retro and Terminal. Four mouse styles: Pixel, HUD, Pebble and Ultralight. New key shapes: hexagon, slant, pixel and bracket.
- **My styles** on the Styles page: your own looks as CSS files in `styles/`. Save a tuned one, write one by hand or import someone's.
- **Style editor:** build a look from scratch with a live preview, draw the key shape corner by corner, use gradients, or load your own SVG mouse.
- A **75 %** keyboard preset with a knob, and the **Tangerine** style: white, charcoal and orange sculpted keycaps in a silver case.
- **Pro mode** in the profile editor: colors, text and shape of every key (Shift-click for several), and colors and glow of every mouse button.
- Each widget has its own **size** (slider or corner handle) and **opacity**; the Styles page has separate opacity sliders for the keyboard and the mouse.
- Widgets can be on several screens at once, each screen with its own style, size, position and options. Several widgets can be selected and changed together.
- **Cursor page:** click marks in six shapes, a highlight that follows the mouse, a trail, a held-button mark and scroll arrows, with ready sets, your own saved presets and a try-out field.
- **Screens** on the Settings page: show the overlay on other monitors, each with its own profile.
- **Games** tab in the profile editor: a profile switches on by itself while its game is in front.
- **Check for updates** on the Settings page and a new `inlay-update.exe`. Profiles, styles and settings are kept, with a copy in `backups/`.

### Fixed

- **Hide all** in the key picker now hides every key instead of showing an error.
- Dragging all selected widgets moves the overlay on screen instead of doing nothing.
- Keys can be dragged outside the keyboard, in any direction.
- Pressing a key no longer cuts a square out of the glow around it.

Versions before 0.3.0 can't update themselves: download this one by hand into the same folder.

## 0.2.1

The first build with everything listed under 0.2.0: the `v0.2.0` tag was made before the new start screen, the OBS Browser Source and the mouse side button fix.

### Changed

- Licensing is now per component: see [License](README.md#license). The zip includes `LICENSE-MIT`, `LICENSE-VPSL` and the third-party licenses as an HTML page.

## 0.2.0

First release of Inlay.

### Upgrading from Overlay Input

- The exe is now `inlay.exe`. Profiles, `settings.toml` and `state.toml` keep working: copy them next to the new exe.
- **OBS:** the capture window is gone. Replace your Window Capture source and its Color Key with a Browser Source at `http://127.0.0.1:7381/`. If you used *In a window*, Inlay now starts in *Only in OBS*.
- **Start with Windows:** the old startup entry is replaced the next time you change this setting.
- Logs are now written to `logs/inlay-YYYY-MM-DD.log`.

### Added

- Keyboard styles: Classic Outline, Modern, Minimal, Neon, Flat, Glass and Gaming. Mouse styles: Base, Minimal Outline, Solid, Cyber and Modern Gaming. Keyboard and mouse styles are picked separately on the new Styles page, and each can be fine-tuned.
- A new app layout: a start screen with profile cards and live thumbnails, and a profile editor with Widgets, Arrange and Placement tabs. Settings and About moved to the gear menu.
- OBS Browser Source at `http://127.0.0.1:7381/`, with real transparency, instead of a capture window.
- Arrange tab in the profile editor: drag widgets and single keyboard keys on a rendered canvas, with grid, snap, arrow-key nudging, undo, redo and reset.
- Show or hide whole key groups in the key picker: letters, numbers, function keys, modifiers, navigation, numpad and symbols.

### Changed

- Redesigned app window with a brass accent, aligned forms and Fluent icons.
- About page reduced to the name, version, description, What's new, Source code and Open logs folder.

### Fixed

- The opacity slider of the color picker no longer changes the color itself.
- Long key labels such as Escape or Backspace shrink to fit their key at large font sizes.
