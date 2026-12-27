# Inlay — app window design

The window is a control desk for the overlay: Linear-style structure (top bar, profile cards, page title,
grouped rows), Windows 11 details (Segoe UI, Segoe Fluent Icons, switches). Dark only. No decoration:
color marks state, never ornament. Code tokens live in `src/ui/pages/theme.rs`; change both together.

## Color roles

| Token | Hex | Role |
|---|---|---|
| `SIDEBAR` | #0d0e10 | Sidebar |
| `BG` | #121315 | Page background |
| `PANEL` | #18191c | Cards, groups, tiles |
| `PANEL_2` | #202226 | Controls, selected nav row, hovered tile |
| `HOVER` | #282a2f | Hovered control or row |
| `STAGE` | #0a0a0c | Behind rendered overlay previews |
| `BORDER` | #27292e | Card outlines, hairlines |
| `BORDER_STRONG` | #373a40 | Control outlines, dialogs |
| `TEXT` | #e8e9ec | Text |
| `MUTED` | #8f939b | Secondary text, idle icons |
| `FAINT` | #63676f | Footers, switch-off outline |
| `ACCENT` | #e2b04a | Brass: focus, selected tile, primary button, switch on, unsaved |
| `ON_ACCENT` | #1a1408 | Text and knobs on an `ACCENT` fill |
| `GREEN` / `GREEN_LIGHT` | #2da026 / #7fd35e | Live on the overlay |
| `DANGER` | #f26d6d | Errors, destructive actions |

Brass means "you picked or changed this" and is used sparingly: never as a large fill or for decoration. Picked segments and selectable labels stay neutral (`BORDER_STRONG` fill, `TEXT` outline). Green means "this is on the overlay now".

## Type

Segoe UI (`segoeui.ttf`), Segoe UI Semibold (`seguisb.ttf`) for titles and selected items,
Consolas for keys and hex values. Scale: `TITLE` 22, `HEADING` 15, `BODY` 14, `SMALL` 12, `ICON` 16.

## Space, shape, sizes

Spacing `S1`–`S6`: 4, 8, 12, 16, 24, 32. Radii: `R_SMALL` 4 (key chips), `R_CONTROL` 6 (controls,
nav rows), `R_CARD` 10 (cards, tiles, dialogs). Control height 30, setting row 52, nav row 32,
link row 44. Sidebar 216 wide; pages max 860 wide, Styles 1280; content margin 32 sides, 24 top.

## Parts

- `page_header` — page title with actions on the right.
- `group` + `setting_row` — titled card of rows: icon, label, optional fact, control on the right;
  hairlines between rows.
- `card` — titled surface for free-form content (profile editor, Fine-tune inspector).
- `tile` — clickable surface: hover lightens; selected gets a faint brass tint, a 1 px brass outline (same width as rest, so content never shifts) and a check.
- `toggle` — on/off switch, also for boolean schema fields.
- `combo` — drop-down with a Fluent chevron instead of egui's triangle.
- `tool_button` — 24 px icon-only button, frame on hover only, for row tools (move, remove, swap).
- Forms (`fields::form`, `fields::row`): fixed label column (168 px, at most 32% of the width), label centered on the control's first line, reset icon at the column's right edge, help text under the control at most 440 px wide. Sliders shrink so a row never runs past the edge.
- Color fields: RGB swatch plus a separate 0–100% opacity slider; never egui's RGBA picker (it mixes alpha into RGB).
- `primary` — the one main action of a region (Save, dialog confirm).
- `icon_button`, `live_badge`, `kbd` (control-height slot, so it lines up with buttons), `nav_item` (top bar tabs, with a state dot).

## Icons

Segoe Fluent Icons (fallback Segoe MDL2 Assets), code points in `theme::icon`. Icons sit beside
text labels; icon-only buttons have hover text.

## Motion

Only state transitions egui gives cheaply: switch knob slides (0.12 s), hover fills. Nothing idles.

## Checking the look

`cargo test shots -- --ignored` renders every page at 1280×820 and 900×640, plus full-height Profiles and Styles, into `target/shots/`. Look at both sizes after any UI change; `SHOTS_LANG=ru` renders another language. Texts go through `t` / `tr!`, and tests check that every language fits the window.
