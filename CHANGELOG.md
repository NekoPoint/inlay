# Changelog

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
