# Usage guide

- [First run](#first-run)
- [The app window](#the-app-window)
- [The tray icon](#the-tray-icon)
- [Using it with OBS](#using-it-with-obs)
- [Profile files](#profile-files)
- [Widgets](#widgets)
- [Limits](#limits)

---

## First run

Put `inlay.exe` in its own folder and run it. The app window opens by itself the first time, and these are created next to the exe:

| Created | What it's for |
|---|---|
| `profiles/` | Your overlay layouts, starting with `default` (movement ring above keyboard and mouse) and `gamepad` |
| `settings.toml` | The show/hide hotkey, the start option and the language |
| `state.toml` | What the app remembers: last profile and where the overlay shows |
| `logs/` | One file per day (`inlay-YYYY-MM-DD.log`), the last 30 days kept. Only warnings and errors are logged; each line has the local time and its UTC offset, e.g. `2026-10-14 21:44:28.820 +03:00` |

`inlay.exe` is all you need to run it and `inlay-update.exe` updates it; the zip's `LICENSE-MIT`, `LICENSE-VPSL` and `THIRD_PARTY_LICENSES.html` are there for reference. Every start puts back whatever is missing: `settings.toml`, `state.toml` and `profiles/default.toml`. Example profiles you delete stay deleted, and nothing that exists is ever overwritten.

**Later starts:** Inlay starts in the tray and shows the last profile you used, else `default.toml`. To open the window at every start, tick **Open this window when Inlay starts** on the Settings page. To open it once from the command line, use `inlay.exe --window`.

**One copy at a time:** starting it again opens the running copy's window.

**If `default.toml` has a mistake** when it's needed at start, a warning shows the error and asks what to do:

- **Yes** saves your file as `default.toml.bak` (or `.bak-2`, ...) and replaces it with the original default.
- **No** closes Inlay so you can fix the file.

---

## The app window

Double-click the tray icon to open it, or use the icon's **Open** item. Closing the window leaves the overlay running.

### Profiles (start screen)

![Profiles start screen](images/home.png)

The top bar has **Profiles**, **Styles**, the overlay's status, and the gear menu with Settings, About and **Quit Inlay** (it asks first if you have unsaved changes).

Picks where the overlay shows:

| Choice | What it does |
|---|---|
| On screen | The overlay on your screen, over everything (default) |
| Only in OBS | Nothing on your screen; OBS shows it through a Browser Source (see [Using it with OBS](#using-it-with-obs)) |
| Hidden | Nothing shows, and *all input capture stops* |

Below are your profiles as cards, each with a picture of its overlay. **Show** puts a profile on the overlay; clicking a card opens it in the editor. **New profile** starts from the starter layout.

### Profile editor

![Profiles page](images/profiles.png)

Make profiles without writing TOML:

- **Profiles:** create, duplicate, rename and delete profiles, choose which one is on the overlay, and open the profiles folder.
- **Widgets:** the overlay on a canvas. **+ Add** puts in a widget; click one to see its options on the right; drag to move it; **Delete widget** or the Delete key removes it. Grid and Snap help line things up, arrow keys nudge by 1 px (8 px with Shift), and Undo, Redo and Reset layout are in the toolbar. When an option makes a widget bigger, the ones to its right and below move along.
- **Games:** pick a running app, or type `game.exe`. While it is in front, the overlay uses this profile; leave it and the previous profile comes back. The list is in `games.toml`.
- **Keyboard keys:** **Choose keys…** shows a picture of the keyboard to hide or show keys, one at a time or by group (letters, numbers, function keys, modifiers, navigation, numpad, symbols). "Hide all" followed by a few clicks gives you, for example, only WASD. Hidden keys are only not drawn; their input is still read. Double-click the keyboard on the canvas to move single keys or groups, anywhere, also outside the keyboard.
- **Pro mode:** the switch above the canvas. Click a key to change its colors, printed text, shape and more; Shift-click or Group to change several. Click the mouse to set up one button at a time. **Back to the style** undoes a key's or button's own settings. In the profile they are `keys = { KeyW = { key_color = [...] } }` and `buttons = { Mouse1 = { pressed_color = [...] } }`; in a CSS style, `.key[name="KeyW"] { }` and `.mouse[button="Mouse1"] { }`.
- **Placement:** pick the corner on a mini screen, then set offset, opacity, size, gap and monitor.
- **Size and opacity of one widget:** click it on the canvas and use the **Size** and **Opacity** sliders, or drag the dot at its corner to resize. In the profile they are `size` (0.2 to 4) and `opacity` (0 to 1) on the widget. A widget's own opacity replaces the profile's.
- **Opacity on the Styles page:** the same setting, for the widget of the open tab. The percent next to a color is that color's own.
- **Pro mode on the Styles page:** the switch under Keyboard / Mouse. Your keyboard is drawn large: click a key (Shift-click for several, or a group button) and set it up on the right. On the mouse, click a button.
- **Previews:** while you edit, the real overlay shows your unsaved changes; turn that off with "Preview on screen". On the Placement tab, if the window is wide enough, a scaled copy of the target monitor and a close-up are shown too; "Show sample input" lights up some keys, buttons and a stick so you can judge colors and glow.

### Styles

![Styles page](images/styles.png)

Pick how the keyboard, the mouse and the gamepad look, each on its own tab. Every card is drawn by the overlay's renderer with a few keys held. Clicking a card tries the style on the real overlay; Save keeps it. **Fine-tune** under the cards changes colors, sizes, glow, font and more of the chosen style, and ↺ returns an option to the style's value. Picking another style drops the fine-tuning made for the old one.

**My styles:** your own keyboard and mouse looks, one CSS file each in `styles/`.

- **Save as my style** keeps the style you tuned on the right.
- **New from scratch** opens the style editor: a live preview, every option, and a grid where you draw the key shape (drag a corner, double-click to add one, right-click to remove it). **Edit** on a card opens that style in it.
- **Import CSS…** copies someone's file in. **Edit file** opens it in Notepad; the card redraws when you come back to the window.
- Click a card to apply it. The profile gets a copy of the options, so after editing a file click its card again.

```css
.key {
  --base: neon;                /* the style it starts from; optional */
  background: linear-gradient(#2a2d36, #15161b);
  border: 2px solid #ff32c8;
  border-radius: 8px;
  color: white;
  width: 46px;                 /* key size */
  gap: 4px;
  font: bold 18px "Segoe UI";
  clip-path: polygon(0% 0%, 100% 0%, 100% 70%, 50% 100%, 0% 70%);
}
.key:active   { background: #ff2bb4; color: white; box-shadow: 0 0 10px #ff28c8; }
.key:released { background: rgba(150, 60, 255, 0.6); }
```

Also: `--shape` (a named shape), `border-color`, `border-width`, `font-family`, `font-size`, `font-weight`, `--depth`, `--edge-color`, `--gloss`, `--idle-glow`, `--label-position`. For the mouse: `.mouse { color; background; --accent-color; --scroll-color; --glow; --drawing: url("my-mouse.svg"); }` with `:active` and `:released` backgrounds. This is a small part of CSS: anything else is reported on the card with its line.

A mouse drawing is an SVG next to the style. **Get the template** puts a preset's drawing in the folder to start from; keep the ids `Mouse1` to `Mouse5`, `MouseScrollUp` and `MouseScrollDown`, and give decorative parts the group id `Accent`. Parts in a group with the id `Painted` keep their own colors and gradients, for shading and texture; everything else takes the style's colors.

Nothing is written until **Save** (or Ctrl+S). Discard, or closing the window, puts the saved profile back; with unsaved changes, closing asks first.

Saving rewrites the profile file, so comments you typed by hand in that file are not kept.

### Cursor

Each profile keeps its own cursor effects: the page edits the open profile, and **Save** stores them in it. What the mouse cursor shows your viewers, each with its own switch: **Clicks** (six shapes, size, duration, thickness, opacity, spreading or closing, a color per button), **Highlight** (four shapes following the cursor, can hide when still), **Trail**, **Held button** and **Scrolling**. **Start from** applies a ready set; **My presets** keeps your own: type a name and **Save preset**, click one to apply it, **Replace** or **Delete** it by that name. The field on the right shows the effects under your mouse. They appear on your screen and in screen capture. The easy way for OBS is **Set up OBS** on the start screen or the Cursor page: enable the OBS WebSocket server once (Tools → WebSocket Server Settings), answer the questions, and Inlay makes an `Inlay - Screen N` scene per screen. To do it by hand without screen capture, add a second Browser Source with `http://127.0.0.1:7381/cursor`, set to your monitor's resolution and placed over the game (with several monitors add `?screen=2` and so on); don't use it together with display capture, or you get them twice.

### Settings

Open it from the gear in the top bar.

![Settings page](images/settings.png)

- **Language:** English, Русский or Español; **As in Windows** follows the system. In `settings.toml` it is `language = "ru"`.
- **Show/hide hotkey:** `Ctrl+Alt+F12` by default. Press **Change**, then the new keys; it applies at once. You can also edit `settings.toml` and restart.
- **Hide from recordings:** with the overlay on screen, you see it, but screen recordings and screenshots don't.
- **Open this window when Inlay starts**
- **Start with Windows:** adds Inlay to your Windows startup apps. If you move the exe, tick it again.
- **Widgets on several screens:** with two or more monitors the editor and the Styles page have a **Screen 1 / Screen 2** switch. On a widget, **Show on** ticks the screens it appears on. What you change while a screen is picked (style, size, position, options, placement) stays on that screen; **Same as main screen** undoes that. In the profile: `screens = [0, 1]` and `screen."1" = { ... }` on a widget, `[monitors.1]` for placement.
- **Several widgets at once:** Shift-click them or drag a frame on the canvas, then move, resize, fade or delete them together.
- **Screens:** show the overlay on other monitors too, each with its own profile, placed as that profile says. The main overlay stays on the active profile's monitor. To set a screen up differently, duplicate a profile and give the screen the copy. The OBS source shows the main overlay only.
- **Updates:** **Check for updates** asks GitHub for a newer release; **Update now** closes Inlay, runs `inlay-update.exe` and starts it again. You can also run `inlay-update.exe` yourself after quitting Inlay. Profiles, styles and settings are never overwritten, and are copied to `backups/` first.
- **Create desktop shortcut:** puts `Inlay.lnk` on your desktop; it starts Inlay and opens this window. If you move the exe, create it again.

### About

Shows the name and version, a short description, and links to **What's new**, the **Source code**, and **Open logs folder**. The licenses are in `LICENSE-MIT` and `LICENSE-VPSL`.

---

## The tray icon

Right-click for the menu:

| Item | What it does |
|---|---|
| Open | Opens the app window, or brings it to the front |
| Profile ▸ | Switches the active profile |
| Hide / Show | Hides the overlay and *stops all input capture*, or brings it back where it was |
| Quit | Exits, asking first if the window has unsaved changes |

Double-click the icon to open the app window.

When a profile's `name` differs from its file name, the tray shows both, e.g. `FPS (fps copy)`, so two profiles with the same `name` stay apart.

---

## Using it with OBS

Inlay serves the overlay at `http://127.0.0.1:7381/` with real transparency, so OBS needs no window and no color key. The address is on the start screen, with a Copy button. It only answers this PC.

**Add it once:** in OBS, Sources → **+** → **Browser**, paste the address, set the width and height to your canvas (for example 1920 × 1080) and untick *Shutdown source when not visible*. The overlay keeps its own size and sits in the middle; move and scale the source like any other.

**On your screen and in OBS:** choose On screen. The Browser Source shows it too, and so does Display Capture.

**Only on your screen:** also tick **Hide from recordings** on the Settings page. Display Capture, screenshots and screen sharing then leave the overlay out.

**Only in OBS:** choose **Only in OBS** on the start screen. Nothing shows on your screen, and the Browser Source keeps drawing. The hotkey hides and shows it as usual.

If Inlay was closed, OBS shows nothing and reconnects by itself once Inlay starts again. If port 7381 is taken by another program, the address row says so.

---

## Profile files

Each `.toml` file in `profiles/` is one overlay layout. Use the profile editor, or write the file by hand. Saving the file applies it immediately. If you save a file with a mistake, the error goes to the log and the current layout stays on screen.

```toml
name = "FPS"
anchor = "bottom-left"   # top-left | top-right | bottom-left | bottom-right | center
offset = [20, 20]        # px from the anchor corner, inward
opacity = 0.6            # 0.0 .. 1.0, outlines and labels
highlight_opacity = 1.0  # optional: pressed keys/buttons, glows, ring; default = opacity
scale = 0.8              # on top of Windows display scaling
monitor = 0              # 0 = primary, then left to right
gap = 8                  # px between widgets

[layout]
column = [
  { widget = "mouse-movement", radius = 150, elements = 24, element_size = [36, 18] },
  { row = [
      { widget = "keyboard", preset = "default" },
      { widget = "mouse" },
  ], align = "end" },
]
```

`row` places items side by side, `column` stacks them, and both nest. `align` (`start` / `center` / `end`) lines items up across the row or column.

---

## Widgets

All options are optional.

| Widget | Shows | Options |
|---|---|---|
| `keyboard` | Keys light up while held, fade on release | `style` (see below), `preset = "default"` (gaming cluster), `"full"` (whole keyboard + numpad) or `"compact"` (75 % with a knob); `hidden_keys`, `hide_mode` (see below) |
| `mouse` | Buttons light up; wheel arrows animate; scrolling lights the wheel half | `style` (see below), `scroll_highlight` |
| `mouse-movement` | Ring that lights up in the direction the mouse moves | `radius`, `padding`, `elements`, `element_size`, `fade_factor`, `speed_factor`, `affected_neighbours`, `neighbour_fade_factor`, `gradient` |
| `mouse-speed` | Live speed, e.g. `12.34 inch/sec` | `cpi`, `refresh_ms`, `decimals`, `units`, `multiplier`, `font_size`, `gradient` |
| `mouse-flick` | "Flick!" on a fast horizontal flick | `interval_ms`, `threshold`, `display_ms`, `fade_ms`, `text`, `font_size`, `color`, `glow_color`, `glow_blur` |
| `gamepad` | Buttons, sticks (tinted while pushed), triggers, D-pad | `style` (see below), `source = "auto" \| "xinput" \| "dualsense"`, `index`, `width` |

**Showing only some keys:** list the keys to leave out in `hidden_keys`, by key name, for example `hidden_keys = ["Escape", "F1", "Tab", "CapsLock"]`. Names look like `KeyW`, `Digit1`, `ShiftLeft`, `Space` or `Numpad7`; the clickable keyboard on the Profiles page writes them for you. `hide_mode` sets what the hidden keys leave behind:

- `crop` (default): shown keys stay in place, and the widget shrinks to fit them.
- `keep`: the widget keeps the whole keyboard's size, and hidden keys leave holes.
- `collapse`: shown keys slide left to close the holes, and empty rows are removed.

**Styles:** `style` picks the look; leave it out for the original one.

- keyboard: `classic` (outlines, green press, blue glow), `tangerine`, `typewriter`, `hive`, `slant`, `pixel`, `hud`, `candy`, `retro`, `terminal`, `modern` (3D keycaps that sink), `minimal` (labels over bars), `neon` (glowing tubes), `flat` (square tiles that invert), `glass` (see-through and glossy), `gaming` (cut corners, corner labels, red 3D press).
- mouse: `base` (clean outline, brass presses), `pixel`, `hud`, `pebble`, `ultralight`, `minimal` (thin capsule), `solid` (filled shell), `cyber` (angular, neon lines), `gaming` (ergonomic, RGB strips). Profiles that still say `classic` or `geometric` get `base`.
- gamepad: `xbox` and `dualsense` (white outlines, green presses), `carbon` (matte black, colored letters), `ceramic` (white and black, blue presses), `strip` (only the controls, in one row).

Any option of the style can be set next to it and wins over the style's value, for example `{ widget = "keyboard", style = "neon", outline_color = [0, 255, 200], glow_size = 14 }`. Colors are `[r, g, b]` or `[r, g, b, a]`.

- keyboard: `shape` (`rounded`, `chamfer`, `underline`, `hexagon`, `slant`, `pixel`, `bracket`), `key_color`, `outline_color`, `label_color`, `pressed_color`, `pressed_outline_color`, `pressed_label_color`, `released_color`, `glow_color`, `glow_size`, `idle_glow`, `depth`, `edge_color`, `gloss`, `key_size`, `key_gap`, `border_width`, `corner_radius`, `font` (`calibri`, `segoe-ui`, `arial`, `verdana`, `tahoma`, `trebuchet`, `bahnschrift`, `consolas`, `georgia`), `font_size`, `bold`, `label_position` (`center`, `corner`).
- mouse: `outline_color`, `body_color`, `accent_color`, `pressed_color`, `released_color`, `scroll_color`, `glow`.
- gamepad: `pressed_color`, `released_color`, `letter_colors` (A, B, X and Y light up in their letter's color), `stick_highlight`, `stick_color`, `glow`.

A `gradient` is a list of stops, for example: `gradient = [{ at = 0.0, rgb = [45, 100, 38], opacity = 0.0 }, { at = 1.0, rgb = [255, 61, 61] }]`.

---

## Limits

- **Exclusive fullscreen games** draw over every overlay. Use borderless or windowed mode.
- **Games running as administrator:** Windows won't deliver their input to a non-admin app. Run Inlay as administrator for those games. The log names the game when this happens.
- **DualSense:** one pad at a time via USB or Bluetooth. Through Steam Input or DS4Windows it shows up as an Xbox (XInput) pad instead.
- **Text** uses grayscale anti-aliasing. A transparent overlay can't show ClearType's colored edges.
