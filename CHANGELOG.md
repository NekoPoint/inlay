# Changelog

## 0.2.0

First release of Inlay.

### Upgrading from Overlay Input

- The exe is now `inlay.exe`. Profiles, `settings.toml` and `state.toml` keep working: copy them next to the new exe.
- **OBS:** the capture window is now called `Inlay — Window`. In your Window Capture source, select that window again.
- **Start with Windows:** the old startup entry is replaced the next time you change this setting.
- Logs are now written to `logs/inlay-YYYY-MM-DD.log`.

### Added

- Keyboard styles: Classic Outline, Modern, Minimal, Neon, Flat, Glass and Gaming. Mouse styles: Classic Outline, Minimal Outline, Solid, Cyber, Geometric and Modern Gaming. Keyboard and mouse styles are picked separately on the new Styles page, and each can be fine-tuned.
- Arrange mode on the Profiles page: drag widgets and single keyboard keys on a rendered canvas, with grid, snap, arrow-key nudging, undo, redo and reset.
- Show or hide whole key groups in the key picker: letters, numbers, function keys, modifiers, navigation, numpad and symbols.

### Changed

- Redesigned app window with a brass accent, aligned forms and Fluent icons.
- About page reduced to the name, version, description, What's new, Source code and Open logs folder.

### Fixed

- The opacity slider of the color picker no longer changes the color itself.
- Long key labels such as Escape or Backspace shrink to fit their key at large font sizes.
