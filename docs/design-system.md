# MyLianPC design system

The window is a desktop control panel. It should feel calm and precise: dense enough to show a
lot of live data, but with clear groups, readable type and one obvious action per area.

The visual language is implemented in:

- `crates/mylianpc-ui/src/style.css` — GTK4 tokens and component classes.
- `crates/mylianpc-ui/src/ui_kit.rs` — reusable page, card, field, row, stat, chip, notice,
  toast, colour picker, layout (`WrapBox`, `CardGrid`) and canvas preview widgets, plus the
  spacing scale used by the code.
- `crates/mylianpc-ui/src/icons.rs` — the application's own 16 px symbolic icons.
- `assets/design-tokens.json` — the same tokens as structured data for future surfaces
  (documentation site, web dashboard, slides).

## Principles

1. **Data first.** Values are the loudest element; labels are quiet and consistent.
2. **One primary action per region.** Everything else is secondary, ghost, danger or tucked into
   a row's "more" menu.
3. **Group by object, not by widget.** A card is one device, one curve or one settings area.
4. **Show only what applies.** Controls that do nothing for the current choice are hidden (speed
   for a static effect, media for a theme, theme options for media, tiles outside the
   multi-metric theme).
5. **Never rely on colour alone.** Status dots and pills always carry a word.
6. **Follow the system theme.** Semantic colours are derived from GTK theme colours, so light and
   dark both work without a second palette. The window frame is not drawn by the app: without a
   client-side titlebar the desktop supplies it — Plasma's Global Theme window decoration on KDE
   Wayland and X11, the window manager elsewhere, or GTK's default decoration on CSD-only
   compositors.
7. **Feedback where the eye is.** Every action result appears as a toast at the bottom centre of
   the window; only validation errors stay inline next to the form they refer to.

## Token layers

```
Primitive        raw values (teal, violet, blue, green, amber, red)
    ↓
Semantic         purpose (background, surface, text, accent, success, danger)
    ↓
Component        per-component (card, nav item, button, chip, input)
```

GTK4 has no CSS custom properties, so colours are `@define-color` aliases in `style.css`; the
numeric scales live in `ui_kit.rs` (`PAGE_X`, `PAGE_TOP`, `SECTION_GAP`, `CONTROL_GAP`) and are
mirrored in `design-tokens.json`.

The stylesheet is installed at APPLICATION priority, which beats the desktop theme regardless of
selector specificity, so sizes are set explicitly. GTK's `min-height` is the content box: a
control's height is `min-height` + vertical padding + borders (20 + 12 + 2 = 34 px for buttons,
22 + 10 + 2 = 34 px for inputs).

### Primitive colours

| Token | Value | Use |
|---|---|---|
| `pc_teal_400` | `#00c89c` | accent text on dark surfaces, charts |
| `pc_teal_500` | `#00a884` | accent / primary button |
| `pc_teal_600` | `#00916f` | primary hover |
| `pc_violet_500` | `#8a6cff` | graphics / secondary series |
| `pc_blue_500` | `#3b82f6` | info, memory, network, chart |
| `pc_green_500` | `#2ecc71` | success |
| `pc_amber_500` | `#ffb020` | warning |
| `pc_red_500` | `#ff4d5e` | danger / error |

### Semantic colours

| Token | Derivation | Use |
|---|---|---|
| `app_bg` | `@theme_bg_color` | page background |
| `sidebar_bg` | mix(theme bg, theme fg, 3.5%) | navigation |
| `surface` | mix(theme bg, theme fg, 4.5%) | cards (light themes: bg mixed 65% toward white) |
| `surface_raised` | mix(theme bg, theme fg, 9%) | toast |
| `surface_sunken` | theme bg mixed 18% toward black | preview wells, text views |
| `border_color` | fg at 10% | card borders, hairlines |
| `border_strong` | fg at 20% | input and secondary button borders |
| `text_primary` | theme fg | values and headings |
| `text_muted` | fg at 66% | labels and supporting text |
| `text_faint` | fg at 46% | hints and captions |
| `accent` / `accent_text` | teal 500 / teal 400 | primary action, selection / accent text |
| `success`, `warning`, `danger`, `info` | green / amber / red / blue | status |

On light themes the teal, violet and status text colours are darkened (`#00614f`, `#5b3fd0`,
`#146b3a`, `#8a5300`, `#b42335`) so text keeps a 4.5:1 contrast.

### Spacing

| Token | px | Use |
|---|---|---|
| `CONTROL_GAP` | 8 | between buttons and inline controls |
| field gap | 6 | label to control |
| card body gap | 12 | rows inside a card |
| `SECTION_GAP` | 16 | between cards and grid columns |
| card padding | 18 × 20 | inside every card |
| `PAGE_TOP` | 24 | above the page title |
| `PAGE_X` | 28 | page side margins |
| `PAGE_BOTTOM` | 28 | below the last card |

### Radius

Surfaces are square: cards, rows, notices, the toast, popovers and previews have a 0 px radius.
Interactive controls use 4 px (buttons, inputs, dropdowns, switches, preset tiles, segments);
chips, pills and tags use 3 px; status dots are round.

### Typography

| Role | Size / weight | Example |
|---|---|---|
| Page title | 26 px / 800 | Dashboard |
| Page subtitle | 13 px, muted | Live readings… |
| Card title | 14 px / 700, primary | Processor |
| Card subtitle | 12 px, muted | Last two minutes |
| Stat value | 30 px / 700 + 15 px unit | 44.5 °C |
| Small stat | 11 px caption over 14 px / 600 value | Clock · 4695 MHz |
| Row / setting title | 14 / 13 px, 700 / 600 | Work |
| Body / value | 13 px | 5.4 of 30.5 GB |
| Field label | 12 px / 600, muted | Brightness |
| Hint | 12 px, faint | PNG, JPEG, GIF… |

Fonts follow the system UI font; the LCD renderer uses `DejaVu Sans` as its Linux default and
falls back automatically for old profiles that still name Segoe UI.

## Components

### Page

- Header: title + one-sentence subtitle on the left, an optional page action slot on the right
  (`page_with_actions`), e.g. Import/Export on Profiles, Rescan on Devices.
- Content scrolls vertically only; wide content wraps or uses a `CardGrid`.

### Card

`card_with_header(title, subtitle)` returns the card, its body and a header action slot. Cards
have a `surface` fill, a 1 px border, 18 × 20 px padding and a 14 px bold title. Never nest
cards; use a hairline (`separator`) or a `stat-row` border inside a card instead.

### Layout widgets

| Widget | Use |
|---|---|
| `WrapBox` | chips, tags, swatches and button rows that wrap like text; `set_align_end(true)` right-aligns each line (form actions) |
| `CardGrid` | responsive equal columns chosen from a minimum card width (250 px for metric cards); cards in a row share a height. `adaptive_columns(threshold)` is a two-column `CardGrid` that stacks below `threshold`; `set_lead_width` fixes the first column (LCD preview) |

Both are custom `GtkWidget`s. GtkFlowBox is not used for cards: it picks the column count from
natural widths, so one long sentence collapsed a three-column grid to one column. A horizontal
GtkBox is not used for columns either: its minimum width is the sum of both columns, which kept
the window from shrinking far enough to stack them.

### Button

| Variant | Default | Hover | Use |
|---|---|---|---|
| Primary | teal fill, dark text | darker teal | the one action in an area |
| Secondary | 7% fg fill, strong border | surface hover | alternatives |
| Ghost | transparent, muted text | fg tint | low-emphasis actions (Reload, Restore) |
| Danger | transparent, red text/border | red tint | destructive actions |
| Icon | ghost, 34 × 34 | fg tint | refresh, row "more" menus; tooltip = accessible name |
| Preset | 4% fg tile, title + detail | fg tint | one-of-five cooling presets; checked is teal |
| Segment | small toggle | fg tint | effect choice on Lighting; checked is teal |
| Swatch | colour square, 1 px border | primary border | quick colours; "Off" has a red slash |

Every button is 34 px high with a 4 px radius and a visible teal focus outline. Icon + label
buttons use a 7 px gap and a 16 px symbolic icon. Buttons that start a hardware write are
disabled until the service answers.

### Status

| Element | Use |
|---|---|
| `status_chip` | dot + word, e.g. device states on the Dashboard |
| `pill-ok/warn/error/muted/accent` | compact state next to a title (Connected, Active) |
| `tag` / `tag-accent` | neutral metadata / capabilities |
| `notice(info/warning/error)` | inline message with an icon and a coloured left rule |
| `unavailable(title, error)` | full-width empty state when a page cannot load, with the next step |

### Forms

- Label above the control (12 px semibold muted), optional hint below (12 px faint).
- Inputs: 34 px high, 4 px radius, `input_bg` fill, strong border, teal border + outline on focus,
  red border when invalid (hex colours, empty profile names).
- Settings use `setting_row`: title and description on the left, the control (switch, spin
  button) on the right, rows separated by hairlines.
- Sliders use `slider_field`: label on the left, live value on the right, a 4 px track and a
  square white knob with a teal border.
- Switches are 40 × 22, square-ish (4 px), teal when on.
- Colour controls are a swatch button joined to a monospace hex entry. The native chooser is
  force-sized to 450×460 (GtkColorChooserDialog ignores `set_default_size`), the smallest measured
  size that shows the full editor without scrollbars.

### Navigation

- 220 px sidebar: brand mark, eight rows, and a footer status card.
- Order: Dashboard, Lighting, LCD, Profiles, Cooling, Devices, Settings, About; `Ctrl+1`…`Ctrl+8`
  (shown in each row's tooltip).
- Row: 16 px app icon + label, 9 × 12 px padding. Selected: teal tint, teal label and icon, and a
  3 px teal rule on the left edge.
- Footer: a status card ("4 of 4 devices online" with a dot, active profile; the socket path is
  in its tooltip) and a **Re-apply profile** button.

### Toast

Bottom-centre, raised surface, 3 px left rule and icon in the tone colour (info blue, success
green, error red), a close button, 4 s for info/success and 8 s for errors. Pages call
`ui_kit::toast(message, Tone)` or `toast_result(&result)`.

### Live previews

- Lighting: an animated strip on a dark panel, generated with the same effect code as the
  hardware (`effect::generate`) and played back only while visible, with a caption naming zone,
  LED count, effect and brightness.
- Cooling: a Cairo plot with a 25 % grid, the curve with its minimum-duty floor, a filled area, a
  red band from 90 °C and a dashed marker labelled with the current temperature and duty.
- Dashboard: two-minute history charts (temperatures; network download/upload) with a legend and
  round-number axes.
- LCD: the real panel preview rendered by the service, refreshed on map, on every edit (debounced)
  and every five seconds while visible.

Canvas text and grid lines use the widget's theme colour, so charts read on light and dark themes.

## Icons

The navigation, metric, notice and action icons ship with the window (`icons.rs`): 16 px,
fill-only symbolic SVGs written to `$XDG_RUNTIME_DIR/mylianpc-ui-icons` at start-up and added to
the icon theme search path. Icon themes disagree on names and styles (Breeze has no fan icon,
Adwaita no speedometer); shipping them keeps the sidebar consistent everywhere. GTK recolours
them with the current text colour. Window chrome icons (close) still come from the theme.

## UX rules

- Pages are read-only until an explicit Apply/Save action, except the colour pickers, sliders and
  previews which only change local form state.
- Lighting shows one colour by default; **Add colour** appears only for effects that blend several
  and adds stops up to the zone maximum. Quick colours set the colour field used last. Trailing
  identical stops are trimmed so old six-field profiles do not accumulate duplicates.
- Cooling highlights the preset the current curve came from (or says a custom curve is active);
  choosing a tile only arms **Apply preset**.
- Profiles list the active profile first with an accent rule; each row has one **Activate** button
  and a "more" menu (Rename, Duplicate, Export, Delete).
- Card grids and two-column regions reflow to one column on narrow windows; the window opens at
  1150×800 and can shrink to about 770 px wide.
- The LCD preview renders the draft form via `lcd-preview-draft`; brightness and rotation are
  applied visually to the preview only, because the panel receives them as commands.
- Destructive actions ask for confirmation and use the danger variant.
- Every write reports its result in a toast; partial failures are shown, not hidden.
- Empty/error states explain what to do next (`sudo systemctl start mylianpc`).
- A missing sensor renders as `—`, never as a plausible-looking fake value.
- Hot readings change colour (warning, then danger) but keep their number.
- About is a standalone, last navigation entry with the application name, version, licence,
  project links and the live service summary. Service tuning and diagnostics stay in Settings.
- The service remains the only process that opens device nodes.

## Accessibility

- Body text 13 px; 11–12 px only for captions and secondary metadata.
- Muted text stays above 4.5:1 on the card surface in both themes.
- Keyboard focus is visible (teal outline) on buttons, entries, dropdowns, switches and nav rows.
- Status is not colour-only: every dot or pill has a text label.
- Icon-only buttons have a tooltip and an accessible label.
- Sliders show their numeric value next to the label.
- Focused select boxes change with Up/Down (wrapping); an open menu keeps its own arrow
  navigation. The closed dropdown stays flat (no blue selected fill) and its popup uses the
  normal foreground for hovered/selected rows in both themes.
- Descriptions are plain labels, not selectable ones: a selectable label takes focus and GTK then
  shows its whole text selected when a page opens. Only copyable values (socket path, errors) are
  selectable, and those are not focusable.
- The window opens with no control focused, so no card starts with a bright focus ring.

## Screenshots

`MYLIANPC_SCREENSHOT=/path.png` renders the window's own contents to a PNG once readings have
arrived (`MYLIANPC_SCREENSHOT_DELAY_MS`, default 2500) and quits; `MYLIANPC_PAGE` picks the page
and `MYLIANPC_WINDOW_SIZE=WIDTHxHEIGHT` the size. It works on a headless compositor, e.g.
`kwin_wayland --virtual --width 2400 --height 2400 --socket mylianpc-shot` and
`WAYLAND_DISPLAY=mylianpc-shot`, so documentation screenshots never capture the desktop.
