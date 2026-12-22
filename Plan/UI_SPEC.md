<!--
About me: the binding user interface specification of the USDX Song Editor. It fixes, for
every screen, state and dialog, the component tree, sizes, colours, fonts, texts and
behaviour precisely enough that any agent on any model builds the same UI. The reference
images it points to are in Plan/mockups/ (rendered from Plan/usdx-song-editor-plan.html by
Plan/render_mockups.sh). Plan/IMPLEMENTATION_PLAN.md says when each part is built.
-->

# USDX Song Editor - UI Specification

Version 1, 12 November 2026. Companion to `Plan/IMPLEMENTATION_PLAN.md` (the build plan) and
`Plan/usdx-song-editor-plan.html` (the interactive mock page).

## Contents

1. How to use this specification
2. Global rules: units, fonts, colours, icons, texts, window
3. The note sheet (drawing rules)
4. Screens
5. Dialogs
6. Messages and notifications
7. Enablement matrix
8. Screenshot harness and acceptance procedure

---

## 1. How to use this specification

- **Binding.** Every UI task in the build plan must produce what this document says. The
  reference images in `Plan/mockups/` show the intended result for each screen in both
  themes. When text and image disagree, this text wins. When this text is silent, the image
  wins. When both are silent, ask the user (gate G-07 of the build plan).
- **Native controls win on their own look.** The mock page imitates Breeze in HTML. Where a
  Kirigami or Qt Quick Controls component draws itself (buttons, combo boxes, spin boxes,
  text fields, menus, dialogs, `PlaceholderMessage`, `InlineMessage`), use the component
  unstyled; its own padding, height and font are correct even if they differ by a few
  pixels from the mock. Everything the app draws itself (note sheet, lanes, list rows,
  chips, pills, health dots, anchor flags, tap key) must follow the numbers in this document.
- **Reference images**: `Plan/mockups/<name>-light.png` and `<name>-dark.png`. Names:

| Name | Screen | Section |
|---|---|---|
| `start-screen` | No song open | 4.1 |
| `main-menu` | Main menu with Open Recent | 4.2 |
| `editor` | Editor | 4.3 |
| `audio-states` | Missing audio, waveform loading, no vocals track | 4.4 |
| `read-only` | Read-only song | 4.5 |
| `line-text` | Line text editor in the lyrics lane | 5.4 |
| `shortcuts` | Keyboard shortcuts page | 4.11 |
| `gap-shift-start` | Repair: shift #GAP, first note not set yet | 4.12 |
| `gap-shift` | Repair: shift #GAP, whole song | 4.12 |
| `gap-shift-range` | Repair: shift #GAP, range end dragged | 4.12 |
| `repair-anchor` | Repair: anchor + stretch | 4.6 |
| `repair-block` | Repair: block move/scale | 4.7 |
| `tap-along` | Tap-along | 4.8 |
| `song-properties` | Song properties | 4.9 |
| `settings` | Settings | 4.10 |
| `unsaved-changes` | Save changes? | 5.1 |
| `changed-on-disk` | Song changed on disk | 5.2 |
| `export-anchors` | Export anchors | 5.5 |
| `upgrade` | Upgrade to format 1.1.0 | 5.6 |
| `latency-calibration` | Measure tap latency | 5.7 |
| `new-song-start` | Start screen with New Song in the main menu | 4.13 |
| `new-song-audio` | New song, step 1 Audio | 4.13 |
| `new-song-info` | New song, step 2 Song info | 4.13 |
| `new-song-lyrics` | New song, step 3 Lyrics | 4.13 |
| `new-song-timing` | New song, step 4 Timing | 4.13 |
| `new-song-tap` | New song, step 5 Tap | 4.13 |
| `new-song-create` | New song, step 6 Create | 4.13 |
| `new-song-editor` | The new song in the editor, notes marked for review | 4.13 |
| `new-song-cancel` | Discard the new song? | 5.8 |
| `errors-and-notifications` | Save error, refused action, open error | 6 |

- To regenerate the images after changing the mock page: `Plan/render_mockups.sh`
  (needs Firefox and ImageMagick; checks memory before each run).

---

## 2. Global rules

### 2.1 Units

Measured on this machine with Kirigami 6.31 and the default font (12 November 2026):

| Kirigami value | px |
|---|---|
| `Kirigami.Units.gridUnit` | 18 |
| `Kirigami.Units.smallSpacing` / `mediumSpacing` / `largeSpacing` | 4 / 6 / 8 |
| `Kirigami.Units.cornerRadius` | 5 |
| `Kirigami.Units.iconSizes.small` / `smallMedium` / `medium` / `large` / `huge` | 16 / 22 / 32 / 48 / 64 |

Sizes in this document are given in px at that scale. In QML, write them in Kirigami units
where the value is a clean multiple (for example `Kirigami.Units.gridUnit * 16` for 288 px);
otherwise as a named constant in `qml/Metrics.qml` (a singleton, one place for every app
metric in this document). Never scatter literal pixel numbers in other QML files.

### 2.2 Fonts

| Use | Font |
|---|---|
| Body, controls | `Kirigami.Theme.defaultFont` (Noto Sans 10 pt on this machine) |
| Secondary text, list numbers, ruler, gutter labels, status bar, captions | `Kirigami.Theme.smallFont` (8 pt) |
| Times, beats, numbers in columns, file preview, diff | `Kirigami.Theme.fixedWidthFont` (Hack), `pointSize` 9 |
| Dialog titles | `defaultFont`, `pointSize` 11, `Font.DemiBold` (use the dialog's own `title` property; it already renders this way) |
| Line header "Line 3 of 47" | `defaultFont`, `Font.DemiBold` |
| Syllables of the current line in the lyrics lane | `defaultFont`, `pointSize` 9, `Font.DemiBold` |
| Tap-along current syllables | `defaultFont`, `pointSize` 22, `Font.DemiBold` |
| Section labels in panels ("ANCHORS", "CHECKS") | `smallFont`, `Font.Bold`, upper case via `font.capitalization: Font.AllUppercase`, letter spacing 0.5 px, `disabledTextColor` |

### 2.3 Colours

All UI colours come from `Kirigami.Theme` roles so both themes work. The hex values are the
Breeze Light / Breeze Dark values from `/usr/share/color-schemes/` for reference and for
checking screenshots.

| Role in this spec | Kirigami | Breeze Light | Breeze Dark |
|---|---|---|---|
| window background | `Theme.backgroundColor` in `colorSet: Window` | `#eff0f1` | `#202326` |
| view background (lists, sheet) | `Theme.backgroundColor` in `colorSet: View` | `#ffffff` | `#141618` |
| alternate row | `Theme.alternateBackgroundColor` (View) | `#f7f7f7` | `#1d1f22` |
| header / ruler background | `colorSet: Header`, `backgroundColor` | `#dee0e2` | `#292c30` |
| text | `Theme.textColor` | `#232629` | `#fcfcfc` |
| secondary text | `Theme.disabledTextColor` | `#707d8a` | `#a1a9b1` |
| highlight, selection | `Theme.highlightColor` | `#3daee9` | `#3daee9` |
| text on highlight | `Theme.highlightedTextColor` | `#ffffff` | `#fcfcfc` |
| positive (health ok, vocal activity) | `Theme.positiveTextColor` | `#27ae60` | `#27ae60` |
| neutral (suspicious, warnings) | `Theme.neutralTextColor` | `#f67400` | `#f67400` |
| negative (racing, errors, playhead) | `Theme.negativeTextColor` | `#da4453` | `#da4453` |
| positive / neutral / negative background | `Theme.positiveBackgroundColor` etc. | (theme) | `#0d2c1b` / `#3c1f05` / `#3c161a` |

Derived colours, computed with `Kirigami.ColorUtils.linearInterpolation(a, b, f)` (verified
present, as are `tintWithAlpha`, `adjustColor`, `brightnessForColor`):

| Name | Formula |
|---|---|
| grid line | `linearInterpolation(viewBackground, text, 0.10)` |
| strong grid line (C rows) | `linearInterpolation(viewBackground, text, 0.20)` |
| dialog backdrop | black at 45 % (light) / 55 % (dark) opacity; use the Kirigami dialog's own backdrop if it has one |

App colours (not theme roles), defined once in `qml/Palette.qml` (singleton). "Dark" means
`Kirigami.ColorUtils.brightnessForColor(Kirigami.Theme.backgroundColor) === Kirigami.ColorUtils.Dark`.

| Name | Light | Dark | Used for |
|---|---|---|---|
| note normal `:` | `#3daee9` | `#3daee9` | note fill, type chip |
| note golden `*` | `#f0b429` | `#f0b429` | |
| note freestyle `F` | `#b8bec7` | `#7d848e` | |
| note rap `R` | `#2fb6a6` | `#2fb6a6` | |
| note rap golden `G` | `#9b7fe6` | `#9b7fe6` | |
| note other (unknown type) | freestyle colour with a 1 px `neutralTextColor` border | same | |
| chip text | `#10151c` | `#0b0e12` | text on type chips |
| anchor | `#a3245e` | `#f27fb3` | anchor flags, anchor lines, anchor badges (white text on light, `#0b0e12` on dark) |
| waveform | `highlightColor` at 55 % opacity | same | |
| vocal activity | `positiveTextColor` at 55 % opacity | same | |
| ghost note outline | `disabledTextColor`, 1.2 px, dash 3/3 | same | retime preview |
| selection band | `highlightColor` at 12 % opacity, edges 2 px `highlightColor` | same | block selection |

### 2.4 Icons

Breeze icon names (all verified present in `/usr/share/icons/breeze` on 12 November 2026):

| Action | Icon |
|---|---|
| Main menu | `application-menu` |
| Open, Open song… | `document-open` |
| Open Recent | `document-open-recent` |
| Save / Save As | `document-save` / `document-save-as` |
| Reload from Disk, Start again, Restore defaults | `view-refresh` |
| Undo / Redo | `edit-undo` / `edit-redo` |
| Play / Pause / Stop | `media-playback-start` / `media-playback-pause` / `media-playback-stop` |
| Play line | `view-media-lyrics` |
| Loop | `media-playlist-repeat` |
| Add note | `list-add` |
| Repair timing | `tools-wizard` |
| Song properties | `document-properties` |
| Edit line text (lyrics lane) | `document-edit` |
| Back, Editor (back) | `go-previous` |
| Pin line start here | `pin` |
| Preview | `view-visible` |
| Export, Export anchors | `document-export` |
| Upgrade | `go-up` |
| Settings | `settings-configure` |
| About | `help-about` |
| Quit | `application-exit` |
| Calibrate | `input-keyboard` |
| Discard, Clear List | `edit-delete` |
| Change… (folder) | `folder-open` |
| Song in recent lists, start screen | `audio-x-generic` |
| Warning / error / info in dialogs | provided by `PromptDialog.dialogType` |

### 2.5 Texts

- Every visible string goes through `qsTr()` (decision D-10). The strings in this document
  and in the reference images are the exact English texts. Quotation marks are straight
  ASCII `"`. The ellipsis character `…` (U+2026) ends labels of actions that open a dialog.
- Menu items use title case ("Open Recent", "Save As…"). Everything else uses sentence case
  ("Play line", "Repair timing", "Song properties").
- Numbers: times in the line list `m:ss.s`; times everywhere else `m:ss.ss`; durations
  `4.8 s`; rates `2.5 syl/s`; beats as integers; pitches as number plus note name (`7` `G4`,
  note names with `#`, octave 4 starting at C4 = pitch 0); speeds `0.5x`, `0.75x`, `1x`.
  A dot as the decimal separator regardless of locale (these are file values).
- Separators inside one label: ` · ` (space, U+00B7 middle dot, space). Ranges: `0:21.48 - 0:26.27`
  (spaced hyphen-minus). Never use the en dash.

### 2.6 Window

- `Kirigami.ApplicationWindow`, default size 1280 x 800, minimum 960 x 600. The size is
  remembered in the settings.
- Title: `"<Title> - <Artist> · USDX Song Editor"` from `#TITLE` and `#ARTIST`. Prefix
  `"* "` while there are unsaved changes. Suffix `" (read-only)"` after the artist for a
  read-only song. Without a song: `"USDX Song Editor"`. Sub-pages: `"Repair timing - <Title> · USDX Song Editor"`,
  `"Song properties - <Title> · USDX Song Editor"`, `"Settings · USDX Song Editor"`.
- `pageStack.globalToolBar.style: Kirigami.ApplicationHeaderStyle.None`. Every page draws its
  own toolbar (section 4) as a `QQC2.ToolBar` in its `header`, so toolbar contents and order
  are fully under our control.
- Pages are pushed onto `pageStack`: Editor is the initial page; Repair timing, Song
  properties and Settings are pushed on top and return with their Back/Editor button or Esc.
- The app opens on the start screen (4.1) or, with a file argument, straight into the editor.

---

## 3. The note sheet

The sheet is the centre of the editor (`editor` image) and, in variants, of the repair
screens. It is one `Flickable` containing, from back to front: `SheetBackground` (a Rust
`QQuickPaintedItem`, paints everything that is not interactive), the note delegates, the
phrase end handles, the rubber band, and the playhead.

### 3.1 Vertical structure (top to bottom)

| Part | Height | Background | Content |
|---|---|---|---|
| Ruler | 22 px | header background | time labels and ticks |
| Pitch rows | the rest (see 3.3) | view / alternate | notes, phrase ends |
| Lyrics lane | 34 px | window background | syllables (3.6) |
| Gap | 8 px | view background | |
| Waveform lane | 54 px | window background | waveform (3.7) |
| Activity lane | 6 px | view background | vocal activity (3.7) |

A left gutter of 46 px runs the full height: pitch labels in the pitch rows, the words
"Lyrics" and the track name ("Mix", "Vocals", "Instr.") in the lanes (`smallFont`,
`disabledTextColor`, left aligned at 4 px, vertically centred). In the repair sheets the
lyrics lane is left out.

### 3.2 Horizontal scale and default view

- The x axis is beats. `px_per_beat` is clamped to 1.0 to 40.0.
- When a line becomes current, the view shows the line's first note start to last note end,
  plus padding on both sides of `max(1.5 s, 50 % of the line's duration)`, converted to
  beats with the song timing. The view only scrolls when the new line is not fully visible
  (stepping through short neighbouring lines does not jump).
- Ctrl+wheel zooms by a factor of 1.25 per wheel step around the beat under the cursor.
  Wheel scrolls time by 10 % of the visible width per step. Shift+wheel scrolls the pitch
  range by one row per step. Middle-drag pans.
- Scroll bounds (user decision 2026-11-15): every gesture, fit and the scrollbar stay
  between 0:00 (the beat at time 0, before beat 0 by `#GAP`) and the later of the audio end
  and the last note or phrase end, plus 2 s; a `#END` takes the audio end's place. The audio
  end is the player's length, else the analysed waveform's length; without audio the last
  note decides. A view wider than the bounds starts at 0:00. The horizontal scrollbar spans
  the bounds.

### 3.3 Pitch rows

- Visible pitch range: lowest to highest pitch of the current line, extended by 3 semitones
  on both sides, then extended symmetrically to at least 14 rows.
- Row height = pitch area height / rows, at least 14 px. If rows do not fit at 14 px, the
  pitch area scrolls vertically.
- Row background: alternate row colour for C and for the black keys (C#, D#, F#, G#, A#),
  view background for the others. A 1 px grid line under each row; the line under a C row is
  the strong grid line.
- Pitch labels (gutter, right aligned, 6 px from the gutter's right edge, vertically centred
  in the row): every row when row height is at least 18 px, otherwise only C rows and even
  pitches. C rows in `Font.DemiBold` and `textColor`, others `smallFont` and `disabledTextColor`.
  Format: note name with `#` and octave (`C4`, `F#4`, `C5`).

### 3.4 Ruler

- Labels `m:ss.s`, `smallFont`, `disabledTextColor`, 3 px right of their tick, baseline at
  14 px.
- Tick interval: the smallest of 0.5, 1, 2, 5, 10, 30, 60 s that keeps ticks at least 70 px
  apart. Each tick draws a 1 px grid line from 6 px above the ruler's bottom through the
  pitch rows.
- A click or drag in the ruler moves the playhead (seek). The same press and drag works in
  the waveform and activity lanes right of the gutter (user decision 2026-11-15).
- The playhead stops at the audio end: a seek past it lands on the end (the length probed
  when the song opened, then the loaded audio's). Play with the playhead at the audio end
  starts again from the song start (0:00). User decision 2026-12-14.
- The song is ended at the playhead only from the main menu (End Song at Playhead); the
  ruler carries no button for it (user decision 2026-12-14).
- While the whole song plays (no Play line, Loop or autoplay range), the current line
  follows the playback: it becomes the last line of the current voice whose first note has
  started (user decision 2026-11-15, "Follow line").
- Follow Playhead (user decision 2026-12-15): while it is on and the audio plays, the view
  scrolls continuously so the playhead stands a third of the visible width right of the
  gutter (the scroll bounds of 3.2 still apply, so near the song start and end the playhead
  moves across the view). A press in the ruler or the waveform lanes holds the scroll until
  it is released. It is switched in the main menu (4.2) and on the Settings page (4.10) and
  remembered in the settings file; off by default.

### 3.5 Notes and markers

| Element | Drawing |
|---|---|
| Note | Rectangle from `x(start)` to `x(start + length) - 1.5 px`, top = row top + 2 px, height = row height - 4 px, radius 3 px, fill = note type colour. At least 2 px wide |
| Syllable in the note | The note's text trimmed (`~` shown as `~`), `smallFont`, chip text colour (2.3), 3 px from the note's left edge, vertically centred, elided on the right at the note's right edge minus 3 px; hidden when the note is narrower than 14 px or lower than 10 px (user decision 2026-11-18) |
| Notes of the previous and next line | Same, opacity 0.35. A click makes their line current and selects the note |
| Selected note | 2 px border in `textColor`; two edge handles 4 x 12 px, radius 1, `textColor`, centred on the left and right edge (only when the note is at least 12 px wide) |
| Hover | Cursor `Qt.SizeAllCursor` on the body, `Qt.SizeHorCursor` within 5 px of an edge |
| Dragged note | Moves with the pointer; no other visual change. Commit on release (build plan 8.4) |
| Phrase end | Dashed vertical line, 1.4 px, dash 5 / gap 4, `disabledTextColor`, through the pitch rows; an 8 x 8 px square cap with radius 2 at the top of the pitch rows (2 px below the ruler). Cursor `Qt.SizeHorCursor` on the cap and line |
| Playhead | 2 px dotted line (2 px dots, 4 px gaps) in `negativeTextColor` from the top of the ruler to the bottom of the activity lane, clipped at the gutter's right edge; a downward triangle 12 px wide, 8 px high at the top of the ruler (dotted: user decision 2026-11-15) |
| Drag guides | While a note is dragged: 1 px dashed lines (dash 4 / gap 3) in `highlightColor` from the ghost's lower corners down to the bottom of the activity lane; a move shows both, a resize only the dragged edge (user decision 2026-11-15) |
| Song end (`#END`) | The area after `#END` shaded in `neutralTextColor` at 12 %, a 2 px `neutralTextColor` line at `#END`, and at its top (4 px below the ruler) the label "Song end (#END)" (`smallFont`, `neutralTextColor`) with an icon button "Remove song end" (`edit-delete-remove`) (user decision 2026-11-15) |
| Rubber band | `highlightColor` at 15 % opacity fill, 1 px `highlightColor` border |
| New note (while adding) | Ghost outline (2.3) from the snapped start to the snapped end at the pressed pitch row, drawn above the notes |
| Ghost note (preview) | Ghost outline (2.3) at the preview position, drawn above the notes |
| Notes of a racing line in the repair sheets | Fill `negativeTextColor` instead of the type colour |

Adding a note (round R-07, user decision 2026-11-18): Shift+drag on empty space of the
pitch rows, or a press anywhere on the pitch rows while the toolbar's Add note is checked,
draws a new note. Its pitch is the row under the press; its start is the press's beat and
its end the pointer's beat, both rounded to whole beats (dragging left of the press makes
the pointer the start); a press released within 3 px (a Shift+click on empty space, or a
click in Add note mode) makes a 4-beat note. A Shift+click on a note still extends the
selection. The release
commits one undo step ("Insert note"): the note carries the text `~`, joins the current
line's voice in the first line whose phrase end lies after its start (the last line when
none does), becomes the selection, and its line becomes current. A length below one beat
or a start before beat 0 is refused (passive notification). A plain drag on empty space
stays the rubber band.

Detected pitch (round R-13, user decisions 2026-12-15, mockups `Plan/mockups/pitch-*.png`):
while the toolbar's pitch switch is checked (4.3), the pitch of the waveform lane's track
(3.7) draws over the notes and the repair overlays, clipped to the pitch rows right of the
gutter, as a 2 px line with round caps in the app colour `detectedPitch` (light `#c2185b`,
dark `#ff6fb0`). The pitch comes from the pyin estimator (usdx-audio, 10 ms frames,
70-1000 Hz, run on 30 s chunks with 2 s overlap) and is cached per file version like the
waveform. Each voiced frame is moved by whole octaves to the note sung at its time (normal
and golden notes; outside notes the nearest in time; exactly half an octave away the lower
copy), so the line never jumps octaves against the notes. Unvoiced frames and steps of more
than 3 semitones break the line; each piece is drawn at the voiced probability as opacity,
at least 30 %; a zoomed-out view keeps one point per pixel. The line takes no mouse input.
While a track is detected the first time, a badge sits at the top right of the pitch rows:
"Detecting the pitch… N %" in `smallFont`, `disabledTextColor`, with a 4 grid unit
progress bar, on the view background at 85 % with a 1 px border.

### 3.6 Lyrics lane

- One label per note of the current line and of the faded neighbour lines, at `x(start)`,
  text = the note's text trimmed (a `~` is shown as `~`).
- Two text rows, baselines at 14 px and 29 px from the lane top. Placement: walk the notes in
  order; put the label in row 1 if it starts after the end of the last label in row 1,
  otherwise in row 2 if it starts after the last label in row 2, otherwise in row 1. A label
  that would still overlap is elided on the right (`…`) at the next label's start.
- Current line: `pointSize` 9, `Font.DemiBold`, `textColor`. Neighbour lines: `pointSize` 9,
  normal weight, `disabledTextColor` at 70 % opacity.
- Double-clicking a label edits that note's text (same as double-clicking the note).
- In the gutter, right of the painted "Lyrics" label's row, a flat 22 x 22 px icon button
  "Edit line text" (`document-edit`, 16 px icon, tooltip "Edit the line's text (Ctrl+E)")
  opens the line text editor (5.4) for the current line (user decision 2026-11-18). It is
  hidden in a read-only song and in the repair sheets.
- The inline syllable field (user decision 2026-11-15, "Over the lyric label"): a
  `QQC2.TextField` over the lyrics lane at the note's `x(start)` (never left of the gutter),
  lane height minus 2 px, at least 90 px wide (`Metrics.inlineSyllableMinimumWidth`). It
  opens on a double click on the note or its label and on Enter with one note selected; it
  shows the note's text without its surrounding spaces and puts the typed syllable back
  between the note's own leading and trailing spaces. Enter commits (one undo step, "Edit
  syllable"), Esc cancels, Tab / Shift+Tab commit and open it on the next / previous note of
  the line, losing the focus commits. An empty or unchanged text adds no undo step.

### 3.7 Waveform and activity lanes

- Waveform: the min/max envelope of the selected track for the visible time range, filled,
  centred vertically, scaled so the loudest bucket of the whole song uses 92 % of the lane
  height. Colour: waveform (2.3).
- Activity: 6 px lane, `vocal activity` colour where the `#VOCALS` track is active, nothing
  elsewhere. Without a vocals track the lane is empty and the waveform lane shows the note
  "No vocals track: vocal activity and the coverage check are off. Vocals is disabled in the
  track list." centred in `smallFont`, `disabledTextColor` (`audio-states` image, case 3).
- While analysis runs: the lane shows "Reading the waveform… 42 %" centred, with a 260 x 6 px
  progress bar under it (`QQC2.ProgressBar`, `audio-states` case 1).
- Without audio: "No audio" centred (`audio-states` case 2).

---

## 4. Screens

Toolbars below list items left to right. `|` is a `Kirigami.Separator` (vertical, 1 px).
`<->` is a flexible spacer. All toolbar buttons are `QQC2.ToolButton` with
`display: AbstractButton.TextBesideIcon` unless "icon only" is stated. Checkable buttons show
their checked state natively.

### 4.1 Start screen (`start-screen`)

- Shown inside the editor page when no song is open.
- Toolbar: `[Main menu, icon only] [New] [Open] [Save, disabled] | [Undo, disabled] [Redo, disabled] | [Play, disabled] <-> [Repair timing, disabled] [Song properties, disabled]`.
- Body: view background. A `Kirigami.PlaceholderMessage` centred horizontally, its top at
  70 px: `icon.name: "audio-x-generic"`, `text: "No song open"`,
  `explanation: "Open an UltraStar song file (.txt), drop one onto this window, or create a
  new song from an audio file."`, `helpfulAction`: "Open song…" (`document-open`), and beside
  it a second button "New song…" (`document-new`, 4.13).
- Under it, 18 px gap, a 460 px wide list "Recent songs" (section label style), up to 10 rows.
  Row: first line "Artist - Title" (`defaultFont`) with the relative date right aligned
  (`smallFont`, `disabledTextColor`: "today", "yesterday", otherwise "10 Nov 2026"); second
  line the folder path with `~` for the home folder, `smallFont`, `disabledTextColor`, one
  line, elided in the middle. 1 px grid line between rows. Click opens the song. A song whose
  file no longer exists shows "File not found" as its second line in `negativeTextColor` and
  is not clickable; it is removed from the list on the next start.
- Without recent songs the list and its label are hidden.
- Status bar: "No song open".
- Dropping a `.txt` file on the window opens it (unsaved-changes dialog first if needed).
  Dropping an audio file on the start screen opens the New song page with it (4.13).
  Dropping anything else: passive notification "Only UltraStar song files (.txt) can be opened."

### 4.2 Main menu (`main-menu`)

- `globalDrawer: Kirigami.GlobalDrawer { isMenu: true }`, opened by the toolbar's Main menu
  button. Verify in task P3-05 that an `isMenu` drawer can be opened from our own toolbar
  button; if it cannot, stop at gate G-08 (build plan) before using any other component.
- Items (icon, text, shortcut):

| Item | Shortcut | Enabled when |
|---|---|---|
| New Song… (`document-new`; opens 4.13) | Ctrl+N | always |
| Open… | Ctrl+O | always |
| Open Recent (submenu: one item per recent song, "Artist - Title", icon `audio-x-generic`; separator; "Clear List") | | recent list not empty |
| Save | Ctrl+S | song open, unsaved changes, not read-only |
| Save As… | Ctrl+Shift+S | song open, not read-only |
| Reload from Disk | | song open |
| separator | | |
| Follow Playhead (checkable, `media-seek-forward`; scrolls the view with the playhead, 3.4, user decision 2026-12-15) | | always |
| separator | | |
| End Song at Playhead (`edit-cut`; writes `#END` at the playhead and removes the notes after it, user decision 2026-11-15) | | song open, not read-only, playhead after 0:00 |
| Remove Song End (`edit-undo`; removes `#END`) | | song open, not read-only, `#END` set |
| separator | | |
| Song Properties | | song open |
| Repair Timing | Ctrl+R | song open, not read-only |
| Export Anchors for the Factory… (opens 5.5 over the page on top) | | song open |
| separator | | |
| Settings | Ctrl+, | always |
| Keyboard Shortcuts (`help-keybord-shortcuts`, the Breeze icon name; opens 4.11) | F1, Ctrl+? | always |
| About USDX Song Editor | | always (opens `Kirigami.AboutPage` with name, version, licence MIT, the repository URL) |
| Quit | Ctrl+Q | always |

### 4.3 Editor (`editor`)

Layout (top to bottom): toolbar, then a `QQC2.SplitView` (horizontal) with the lines pane
and the editor column, then the status bar.

**Toolbar**:
`[Main menu, icon only] [New] [Open] [Save] | [Undo] [Redo] | [Go to song start (media-skip-backward), icon only] [Go to song end (media-skip-forward), icon only] [Play] [Play line] [Loop] [Add note] "Track" [ComboBox: Mix, Vocals, Instrumental] "Waveform" [ComboBox: Same as playback, Mix, Vocals, Instrumental] "Speed" [ComboBox: 0.5x, 0.75x, 1x] <-> [Repair timing] [Song properties]`

- Go to song start / Go to song end (user decision 2026-11-15; Home / End; tooltips "Go to
  song start (Home)" / "Go to song end (End)"): move the playhead and the view to 0:00 and to
  the song end (`#END`, else the audio end, else the last note's end).
- Play is checkable: unchecked shows "Play" with `media-playback-start`; checked shows
  "Pause" with `media-playback-pause`. Loop is checkable.
- Add note (round R-07, user decision 2026-11-18) is checkable, tooltip "Add a note: click
  or drag on the note sheet (Esc cancels)". While checked, the pitch rows show the
  crosshair cursor over notes and empty space alike; a press there places one new note
  (3.5, "Adding a note"), then the button unchecks. Esc or a second click on the button
  unchecks it without a note.
- The toolbar fits the window (user decision 2026-11-18, "Icon-only when narrow"; New added
  2026-12-19, "New joins compact"): when the labelled toolbar is wider than the window, New,
  Play line, Loop, Add note, Repair timing and Song properties show their icons only
  (tooltips name them); the labels return once the window is as wide as the labelled toolbar
  was.
- "Track", "Waveform" and "Speed" are `QQC2.Label`s in `disabledTextColor`, `smallFont`. The
  track combo lists only existing tracks enabled; missing ones are listed but disabled.
- The Waveform combo (user decision 2026-12-15) picks the track the waveform lane shows,
  apart from the track that plays: "Same as playback" (default) follows the Track combo, a
  fixed track shows that file (missing ones listed but disabled; a song without the file
  shows the playing track). The choice is remembered in the settings (`waveform_track`) and
  also drives the repair page's sheet and overview strip; the lane's gutter label names the
  shown track. Tooltip: "The track the waveform lane under the notes shows".
- The detected pitch switch (round R-13, user decisions 2026-12-15) follows the Waveform
  combo: a checkable icon-only `QQC2.ToolButton` with the Breeze icon
  `labplot-xy-smoothing-curve`, tooltip "Show the detected pitch of the waveform track",
  checked by default and remembered in the settings (`show_pitch`). While checked, the
  pitch of the waveform lane's track draws over the notes of the editor's and the repair
  page's sheet (3.5, "Detected pitch").
- Undo/Redo tooltips: "Undo <label>" / "Redo <label>" with the history label (for example
  "Undo Move 3 notes").

**Lines pane** (left side of the SplitView): default width 300 px, minimum 220, maximum 480,
remembered in the settings.
- Top: `Kirigami.SearchField`, placeholder "Search lyrics…", 8 px margin. Typing filters the
  list to lines containing the text (case-insensitive); the current line stays selected if it
  matches.
- `ListView` with `clip: true`, rows of 29 px:

| Column | Width | Content |
|---|---|---|
| number | 22 px, right aligned | line number from 1, `smallFont`, `disabledTextColor` |
| time | 44 px, 6 px left gap | start `m:ss.s`, `fixedWidthFont` at `smallFont` size, `disabledTextColor` |
| text | rest, 6 px left gap | optional chips, then the line text, elided right |
| health | 16 px | 9 px circle: positive / neutral / negative colour |

- Chips before the text (`smallFont` bold, chip text colour, 0 / 4 px padding, radius 3):
  the type chip when the line is not all normal ("*", "F", "R", "G" on the type colour, or
  "mixed" on the golden colour); the anchor chip "A1", "A2"... on the anchor colour, only on
  the repair screens.
- Even rows use the alternate row colour. The current line uses `highlightColor` with
  `highlightedTextColor` for all its text. A racing line has a 3 px bar in
  `negativeTextColor` on its left edge (repair screens and editor alike).
- Tooltip on the health dot: the health reason ("Racing: 11.9 syllables per second",
  "Racing: 3.2 times faster than the lines around it", "Suspicious: vocals heard during
  34 % of the note time", "Racing: starts after the audio ends", "Timing looks plausible").

**Editor column**:

1. *Line header* (window background, 1 px border below, 8 / 10 px padding, items centred
   vertically, one line, nothing wraps):
   "Line 3 of 47" (DemiBold), then "0:21.48 - 0:26.27 · 4.8 s · 12 notes · 2.5 syl/s"
   (`fixedWidthFont` 9 pt, `disabledTextColor`), then a health pill ("timing ok" /
   "suspicious" / "racing · 11.9 syl/s"; `smallFont` bold, text in positive/neutral/negative
   colour on the matching background colour, fully rounded, 1 / 7 px padding), then `<->`,
   then "Line type" (`smallFont`, `disabledTextColor`) and a ComboBox with
   "Normal", "Golden", "Freestyle", "Rap", "Rap golden" (showing "Mixed", not selectable,
   when the notes differ). The line text is edited in the lyrics lane (3.6, 5.4; user
   decision 2026-11-18). The header says
   "Whole line selected" in place of the times while the whole line is selected (Left past
   the first note).
2. *Note sheet* (section 3), filling the remaining height.
3. *Inspector* (window background, 1 px border above, 8 / 10 px padding, a `Flow` with 12 px
   spacing, groups never split): "Note 3 · "free "" (label `disabledTextColor`, the text in
   DemiBold with spaces shown as `␣` U+2423); "Type" + a row of five checkable buttons
   ":", "*", "F", "R", "G" (tooltips "Normal", "Golden", "Freestyle", "Rap", "Rap golden");
   "Start" + `QQC2.SpinBox` (beats) + the time `0:21.93` (`fixedWidthFont`); "Length" +
   SpinBox (min 1); "Pitch" + SpinBox + the note name ("G4"); "Text" + `QQC2.TextField`
   (min 90 px wide). Group labels are `smallFont`, `disabledTextColor`.
   - Several notes selected: "3 notes selected"; Type shows the common type or none checked;
     Start, Length and Text disabled; Pitch shows the common value or empty and applies a
     transposition when changed.
   - Nothing selected: "No note selected", every field disabled and empty.
   - Pitch is disabled (greyed, value kept) for F, R and G notes.

**Status bar** (window background, 1 px border above, 24 px high, 10 px side padding,
16 px spacing, `smallFont`, labels `disabledTextColor` with values in `textColor` DemiBold):
"BPM 369.14", "GAP 14937 ms", "Playhead 0:22.31 · beat 181", "Format 1.2.0" ("Format
unversioned" when there is no `#VERSION`), `<->`, then pills (same style as the health pill):
"2 unsaved changes" / "1 unsaved change" (highlight colour on `highlightColor` at 20 %),
"read-only" (negative), "audio missing" (neutral).

### 4.4 Audio states (`audio-states`)

- Audio file missing (the `#AUDIO`/`#MP3` header is empty or the file is not in the folder):
  a `Kirigami.InlineMessage` of type Warning, `position: Kirigami.InlineMessage.Header`,
  across the top of the editor column, text
  `The audio file "<name>" is not in the song folder. You can edit the song, but playback and the waveform are off.`
  (without a header: `This song names no audio file. You can edit the song, but playback and the waveform are off.`),
  action "Song properties". Play, Play line, Loop, the track combo and P, Space, L, V are
  disabled; status bar pill "audio missing".
- Waveform still being read and no vocals track: section 3.7.

### 4.5 Read-only song (`read-only`)

- Applies to a `#VERSION` with major version other than 1 and to files whose round trip is
  not exact (the serializer self-check fails).
- InlineMessage of type Error at the top of the editor column:
  `This song uses format version 2.0.0. The editor can show and play it, but cannot change or save it.`
  (for a failed round trip: `This file cannot be saved back without changing parts you did not edit. The editor shows it read-only.`).
- Disabled: Save, Undo, Redo, Repair timing, every editing shortcut, the line type combo,
  the lyrics lane's Edit line text button, all inspector fields, all drag handlers. Enabled: navigation, selection,
  playback, Song properties (read-only form), Export anchors.
- Title suffix " (read-only)"; status bar pill "read-only".

### 4.6 Repair: anchor + stretch (`repair-anchor`)

A page pushed from the editor (Ctrl+R). Layout: toolbar, overview strip, three columns
(lines pane 260 px, sheet, side panel 280 px), status bar.

**Toolbar**: `[Editor (go-previous)] | [mode buttons: "Anchor + stretch" "Block move/scale" "Tap-along", exclusive checkable] | [Play] [Pin line start here (pin)] "Track" [ComboBox] <-> [Export anchors.txt… (document-export)]`

The A key does what Pin line start here does (plan 8.6), while this page is on top in the
anchor mode; the button's tooltip names it.

**Overview strip** (view background, 8 / 10 px padding, 1 px border below): caption
"Whole song: one block per line, the vocal activity of the #VOCALS track below"
(`smallFont`, `disabledTextColor`), then a 64 px drawing over the whole song duration:
line blocks 20 px high at y 8, radius 2, coloured by health; a racing section underlaid with
`negativeTextColor` at 10 % from 2 px before to 2 px after it, full height; the activity
lane 8 px at y 34; anchor flags (anchor colour, 20 x 12 px, radius 2, white bold "A1" in
`smallFont`) with a 1.6 px anchor line from y 4 to y 46; time labels every 30 s at the
bottom (`smallFont`, `disabledTextColor`). Clicking the strip makes the line under the
pointer current and scrolls the sheet there. Implemented as `SheetBackground` in overview
mode.

**Lines pane**: as in the editor (4.3) at 260 px, with anchor chips and racing bars.

**Sheet column**: line header "Lines 15 - 22" + racing pill + "vocals heard during 17 % of the
note time" + `<->` + checkable "Preview" (`view-visible`, checked by default). Sheet as in
section 3 without the lyrics lane, notes of racing lines in `negativeTextColor`, ghost notes
for the preview, anchor lines and flags (22 x 14 px) at the anchor times through the full
height. Under the sheet a caption line: "Solid red: the notes as they are now. Dashed: where
they land after Apply. Flags: anchors." (`smallFont`, `disabledTextColor`).

**Side panel** (view background, 10 px padding, 10 px spacing):
1. Warning InlineMessage: "Lines 15-22 run 3.9 times faster than the lines around them. Pin
   the true start of the first line and of the first line after the section, then Apply."
   (shown while a racing section is selected and fewer than 2 anchors exist; otherwise
   hidden).
2. Section label "ANCHORS", then one card per anchor (1 px border, radius 4, 6 / 8 px
   padding): badge "A1" (anchor colour) left; "Line 15 Weakness kept in silence" (line
   number DemiBold, text elided); second row `1:06.18 → 1:06.18` in `fixedWidthFont` with
   "(unchanged)" or the offset "(+15.20 s)". Right-click or a small remove button deletes
   it. Last, a dashed card with a "+" badge (`disabledTextColor`): "Play, then press A at a
   line start" / "or drag a line onto the waveform".
3. Section label "BETWEEN ANCHORS", then a form: "Note lengths" [Scale | Keep] (exclusive
   buttons), "Stretch factor" `3.90x (lines 15-22)` (`fixedWidthFont`), "Collisions" pill
   "none after rounding" (positive) or "3 notes shortened" (neutral).
4. `<->`, then right-aligned buttons "Cancel" and "Apply stretch" (default button).

**Status bar**: "Section 1:06.18 - 1:12.00 becomes 1:06.18 - 1:28.89", "Apply is one undo step",
`<->`, pill "preview" (highlight) while the preview is on.

### 4.7 Repair: block move/scale (`repair-block`)

Same page, mode "Block move/scale". No lines pane and no side panel: the sheet uses the full
width; the lines are selected in the editor before switching, or by dragging on the sheet.

- Toolbar: `[Editor] | [mode buttons] | [Play selection] <-> "Snap" [Beat | Off]`.
- Sheet (no lyrics lane, no waveform lanes): the selected block as a selection band with
  2 px edges and two handles 8 x 32 px, radius 2, `textColor`, centred vertically on the
  edges. While an edge is dragged: a 2 px `highlightColor` arrow from the old to the new edge
  position with the label "drag edge: 1:12.00 → 1:28.89" (`defaultFont` DemiBold) above it,
  the old notes as ghosts, the new positions solid.
- Bar under the sheet (inspector style): "Selection" + "Lines 15 - 22 · 57 notes" (DemiBold);
  "Start" field; "End" field → new end field (highlighted border); "Scale" field "3.90x";
  "Following lines" [Stay | Move along]; `<->`; "Apply".
- Status bar: "Drag the block body to move it, drag an edge to scale it from the opposite
  edge. Hold Shift to turn snapping off."

### 4.8 Tap-along (`tap-along`)

Opened with T or the mode button; a page of its own, 760 px wide content centred in the
window.

- Toolbar: `[Repair (go-previous)] | "Tap" [Line starts | Syllables] "Speed" [0.5x | 0.75x | 1x] <-> "Latency" [field "35 ms", read-only] [Calibrate… (input-keyboard)]`.
- Main area (view background, 26 / 18 px padding, centred column, 14 px spacing):
  1. Status line `smallFont`, `disabledTextColor`: "Line 16 of 15-22 · pre-roll 2 s before line 15 · recording"
     (states: "ready - press Space to start", "pre-roll", "recording", "finished").
  2. The current line in 22 pt DemiBold: syllables already tapped in `disabledTextColor`,
     the next syllable to tap on `highlightColor` with `highlightedTextColor`, radius 4,
     0 / 6 px padding, the rest in `textColor`.
  3. "next: Throughout this endless crisis" in 12 pt `disabledTextColor`.
  4. A key cap 140 x 64 px, radius 10, 2 px border (5 px at the bottom) in the strong grid
     colour, window background, "Space" in 14 pt bold; it turns `highlightColor` for 80 ms on
     every tap.
  5. Help line `smallFont`, `disabledTextColor`: "Press Space at the start of each highlighted
     syllable. Hold it for the note length if you like. Backspace takes the last tap back."
- Lane (1 px border above, 10 px padding, 70 px): label "now" with the current notes as
  6 x 14 px blocks in `negativeTextColor`, label "taps" with each tap as a 2 px vertical
  tick in `textColor`, time labels every 2 s.
- Status bar: "Taps 12 / 57", "Playback 0.5x, pitch kept", `<->`, [Stop], [Use taps]
  (default button, enabled when at least one tap exists).
- The latency is real time: a tap records the playback position minus the latency times the
  playback speed (35 ms at 0.5x moves a tap 17.5 ms of audio back; user decision 2026-12-19,
  "Scale by speed, both").

### 4.9 Song properties (`song-properties`)

Page pushed from the editor. Layout: toolbar, then two columns: the form (rest, scrolls) and
the checks panel (380 px, view background, 1 px border left).

- Toolbar: `[Editor (go-previous)] <-> [Upgrade to format 1.1.0… (go-up)] [Save]`. Upgrade
  opens the upgrade dialog (5.6). It is disabled with the tooltip "Nothing to upgrade" when
  the upgrade plan is empty, and with "The upgrade applies to format 1 songs that can be
  edited" for a song of another major version or a read-only song.
- Form (gate G-05: Kirigami Addons `FormCard`, user decision 2026-12-16): one
  `FormCard.FormHeader` + `FormCard.FormCard` per section "Song", "Timing", "Media", the
  delegates separated by `FormCard.FormDelegateSeparator`; every field is a
  `FormCard.FormTextFieldDelegate` with the tag as its label above the field. The cards keep
  FormCard's own width limit and centring.
  - #ARTIST, #TITLE, #LANGUAGE, #GENRE: text fields; empty shows the placeholder "empty".
  - #BPM: field with the description "one beat = 40.63 ms". Changing BPM asks in a
    `Kirigami.PromptDialog` titled "Keep the notes at the same time in the audio?" with the
    subtitle "#BPM changes from 369.14 to 300." (Keep times / Change tempo only / Cancel;
    Cancel and Esc keep the old value in the field).
  - #GAP: field with "ms" and a flat button "Set to playhead" trailing it.
  - #START / #END: two fields side by side in one row (placeholder "-").
  - #MP3, #AUDIO, #VOCALS, #INSTRUMENTAL: text fields; a missing file shows the delegate's
    Warning status message "File not found in the song folder" under the field.
  - Below the cards, a `FormCard.FormSectionText`:
    `Other tags: #COVER, #COVERURL, … · kept as they are`, listing the song's other header
    tags in file order; it is left out when there are none.
  - Every edit is one undo step, applied when the field loses focus or Enter is pressed.
- Checks panel: section "CHECKS" with one InlineMessage per issue (Information, Warning or
  Error by severity): the validator's issues with the validator's text, then the line health
  issues of the lines pane (Warning for a warning line, Error for a racing one) with the health
  reason; clicking an issue with a line jumps to that line in the editor. "No problems found."
  (`disabledTextColor`) when there are none. Section "ON SAVE": "Backup"
  `….txt.bak (once per session)`, "Encoding" `UTF-8, no BOM, LF (as read)` (`(upgraded)`
  instead of `(as read)` while the encoding facts differ from the file on disk, after an
  upgrade), "Changed rows" `63 of 612 file lines`. Section "UPGRADE": the bullet list of the
  changes the upgrade would make, or "Nothing to upgrade: format 1.2.0, UTF-8 without BOM, LF
  line endings, ends with E." when the plan is empty ("The upgrade applies to format 1 songs
  only." for another major version).

### 4.10 Settings (`settings`)

`Kirigami.ScrollablePage` pushed onto the stack like the About page (created once, pushed as
an item), opened by the main menu's Settings and Ctrl+,. Header toolbar:
`[Editor (go-previous)] Settings <-> [Restore defaults (view-refresh)]`; Esc returns to the
editor while the page is on top. A `Kirigami.FormLayout` with sections
(`Kirigami.FormData.isSection`; labels right aligned, field column left aligned, units as
labels right of the field, spin boxes 90 px wide, combo 230 px):

| Section | Label | Control | Default |
|---|---|---|---|
| Playback | Track when a song opens | ComboBox: "Vocals if present, else Mix", "Mix", "Instrumental if present, else Mix" | first |
| | Time added before and after a played line | SpinBox, step 0.1, 0.0-2.0, unit "s" | 0.3 |
| | Play each line you move to | Switch (the same value Shift+A toggles) | off |
| | Follow the playhead while playing | Switch (the same value as the main menu's Follow Playhead) | off |
| Tap-along | Tap latency | SpinBox 0-300, unit "ms", button "Calibrate…" (opens 5.7) | 35 |
| | Pre-roll before the first line | SpinBox 0.0-10.0 step 0.5, unit "s" | 2.0 |
| | Speed when tap-along starts | [0.5x 0.75x 1x] (exclusive buttons) | 0.5x |
| Timing health | Suspicious above | SpinBox 1.0-30.0 step 0.5, unit "syllables per second" | 7.0 |
| | Racing above | SpinBox 1.0-30.0 step 0.5, unit "syllables per second" | 10.0 |
| | Suspicious when faster than neighbours by | SpinBox 1.0-10.0 step 0.1, unit "times" | 2.0 |
| | Suspicious when vocals are heard less than | SpinBox 0-100, unit "% of the note time" | 40 |
| | Racing when vocals are heard less than | SpinBox 0-100, unit "% of the note time (0 turns it off)" | 0 |
| | Vocals count as heard above the noise floor by | SpinBox 1-40, unit "dB" | 12 |
| New songs | Warn when a lyrics line has more than | SpinBox 4-40, unit "syllables" (4.13 step 3; user decision 2026-12-19) | 12 |
| Saving | Backup | Label: "The first save of each session copies the song to "<song>.txt.bak" first." | |

The timing health defaults are the values tuned in task P7-10 (user decision 2026-11-18).
Changes apply and are saved at once: the line health, the lines pane and the repair page
follow a changed threshold; a changed noise-floor margin recomputes the vocal activity from
the cached levels (no new decoding; user decision 2026-12-15) for the activity lane and the
line health. Restore defaults asks with a PromptDialog "Restore all settings to their
defaults?" (buttons "Restore", "Cancel"); recent songs and the window size are kept.

### 4.11 Keyboard shortcuts (`shortcuts`)

User decision 2026-11-19 (round R-08): a separate page listing every key binding and mouse
gesture, opened from the main menu's Keyboard Shortcuts, F1 and Ctrl+?; Esc or the header's
back button ("Editor", `go-previous`) closes it.

- `Kirigami.ScrollablePage`, title "Keyboard Shortcuts", pushed like the About page (created
  once, pushed as an item).
- Under the header, a `smallFont`, `disabledTextColor` line: "The keys work in the editor
  window. They stand back while a text field has the focus; the text field keys are listed
  under Text."
- Groups in this order, each with a section label (the "RECENT SONGS" style of 4.1):
  Playback, Navigation, Notes, Text, Timing repair and tap-along, Files and window, Mouse.
- One row per entry: the keys on the left in a 300 px column, the action on the right
  (`defaultFont`, word-wrapped). A key is a key cap: `smallFont`, 1 px border in text colour
  at 30 %, radius 3, 1 / 6 px padding, view background; the parts of a combination are
  separate caps joined by "+" (`disabledTextColor`); alternatives are joined by " / ".
  Mouse entries show their gesture as plain text instead of caps.
- One data source (`qml/shortcuts.js`) feeds the page; the self-test compares its shortcut
  entries with every `Shortcut` and `Kirigami.Action` shortcut of the window in both
  directions, so the page cannot drift from the code.

### 4.12 Repair: shift #GAP (`gap-shift-start`, `gap-shift`, `gap-shift-range`)

User request and decisions 2026-12-15 (round R-11): a fourth mode of the repair page for a
song whose notes are all off by the same time. The user sets the true time of the first
note of a range of lines (the anchor, badge "G"); the distance between the old and the new
first note is the shift of every line in the range.

- **Mode button**: "Shift #GAP", the fourth exclusive mode button after "Tap-along" (user
  decision: entry point as mocked). Layout as 4.6: toolbar, overview strip, three columns
  (lines pane 260 px, sheet, side panel 280 px), status bar.
- **Toolbar**: `[Editor] | [mode buttons] | [Play] [Set first note here (pin)] "Track" [ComboBox]`.
  The A key does what Set first note here does while the page is on top in this mode: it
  sets the anchor at the playhead. The tooltip names the key.
- **Range**: the lines that move, a range of whole lines of the current voice (user
  decision: the handles snap to lines). It starts as the whole voice. The anchor is the
  first note of the range's first line (user decision: a range that starts later carries
  the anchor on its own first line). Changing the range's first line clears the anchor;
  changing its last line keeps it.
- **Overview strip**: as in 4.6, with the caption "Whole song: one block per line, the vocal
  activity of the #VOCALS track below. Drag the handles to choose the lines that move." The
  range is a band over the strip from 3 px before its first block to 3 px after its last
  block, `highlightColor` at 12 % with a 1 px `highlightColor` border, radius 3, from y 2 to
  y 46; two handles 8 x 36 px, radius 3, `textColor`, centred on the band's edges at y 6.
  Line blocks keep their health colours; outside the range a `backgroundColor` overlay at
  45 % opacity dims them. The G flag (anchor colour, 16 x 12 px, radius 2, white bold "G") with its
  1.6 px line marks the new first note, or the old one at 45 % opacity while unset.
  Dragging a handle snaps it to the line under the pointer: the start handle to that line's
  first note, the end handle to that line's last note end; the start handle cannot pass the
  end handle's line and the other way round. While a handle is dragged, a 1 px `textColor`
  line at 70 % opacity marks the pointer. The release sets the range.
- **Readout** under the strip (`alternateBackgroundColor`, radius 3, 4 / 8 px padding,
  `defaultFont`): without pointer "Range" (`disabledTextColor`) + "Lines 1 - 46" (DemiBold)
  + "whole song · 0:14.12 - 3:20.38" (`disabledTextColor`; "whole song · " only for the whole
  voice) and, with a pending preview, " becomes 0:14.94 - 3:21.20". With the pointer over
  the strip: "Pointer" + time `m:ss.ss` (`fixedWidthFont`, DemiBold) + "line 22" + the line's
  text (DemiBold); while a handle is dragged, right-aligned "release here: lines 1 - 22 move,
  lines 23 - 46 stay" (the part about staying lines only when some stay).
- **Lines pane**: as in 4.6; the anchor line carries a "G" chip (anchor colour, 50 % opacity
  while unset); the lines outside the range draw at 50 % opacity and the first line after
  the range carries a "stays" chip (`disabledTextColor` background).
- **Sheet column**: header "Line 1" (the anchor line) + pill "shift +0.82 s" (positive, while
  the anchor is set) + "first note 0:14.12 → 0:14.94" (or "first note 0:14.12" while unset)
  + `<->` + Preview toggle. Sheet as in 4.6 with the waveform and activity lanes: ghost notes
  for the preview; the G flag (22 x 14 px) with its 2 px anchor line at the new first note,
  draggable sideways by its head (the drag sets the anchor; the notes under its line keep
  their own presses); while the anchor is set, a 1 px dashed `disabledTextColor` line at the old first
  note and a 1.6 px anchor-colour arrow from the old to the new position with the label
  "+0.82 s" (DemiBold, anchor colour) right of the flag; while unset, the flag sits on the
  old first note at 45 % opacity. When the range does not reach a voice end, its boundary
  inside the view is a 2 px `highlightColor` edge with the range side tinted
  (`highlightColor` 12 %), the label "range end" (or "range start", DemiBold) on the range
  side and "stays" (`disabledTextColor`) on the other. The sheet follows a dragged handle
  (the dragged edge's line becomes current). Caption: "Solid: the notes as they are now.
  Dashed: where they land after Apply. Flag G: the new first note." (unset: "Notes: as they
  are now. Flag G: the first note; set its true time with A or drag it.")
- **Side panel**:
  1. While the anchor is unset, an information InlineMessage: "Play and press A when the
     first note is sung, or drag flag G onto the singing in the waveform. Every
     line in the range then moves by the same amount."
  2. Section label "FIRST NOTE", one card as in 4.6: badge "G" (anchor colour; dashed card
     border and `disabledTextColor` badge while unset), "Line 1 Look into the mirror",
     second row `0:14.12 → 0:14.94 (+0.82 s)` or `0:14.12 → not set yet`.
  3. Section label "SHIFT", a form (label column 96 px):
     - "Range": "lines 1 - 46 (whole song)" or "lines 1 - 22".
     - "Distance": the whole song "+817 ms (later)" / "-120 ms (earlier)"; a part of the song
       "+20 beats = +813 ms", and under it (`disabledTextColor`) "rounded to whole beats
       (wanted +817 ms)" when the two differ; "-" while unset.
     - "Saved as": the whole song "#GAP 14120 → 14937" plus a row "Notes" "keep their beats";
       a part "notes of lines 1 - 22 move, #GAP stays"; "-" while unset.
     - For a part, "Lines before" "lines 1 - 9 stay" and "Lines after" "lines 23 - 46 stay"
       (each only when such lines exist).
     - "Collisions": pill "none" (positive) or "none · 2.48 s to line 23" (positive, the
       smallest distance to a staying neighbour) or "overlaps line 23" (negative; Apply is
       disabled).
  4. `<->`, right-aligned "Cancel" (clears the anchor and the preview, the range keeps) and
     "Apply shift" (default button, enabled while a preview is pending).
- **Status bar**: unset "#GAP 14120 ms" + "Playhead 0:14.71"; the whole song "#GAP 14120
  becomes 14937 ms"; a part "Lines 1 - 22 move +20 beats"; then "Apply is one undo step",
  `<->`, pill "preview".

**What Apply writes** (user decision: only the selected range moves):

- The range is the whole voice of a song with one voice: only `#GAP` changes, to the old
  value plus the distance rounded to a whole millisecond. The notes keep their beats, so no
  rounding happens.
- Otherwise (a part of the voice, or any voice of a duet): the notes and phrase ends of the
  range move by the distance rounded to whole beats; `#GAP` and every other line stay. The
  phrase end before the range and the range's last phrase end keep their place as a fraction
  of their gap (the collision pass's rule). A moved line that would overlap a staying line,
  or a first note that would go below beat 0, blocks Apply.
- A relative-mode song refuses with the relative-mode text of section 6.
- Apply is one undo step. The anchor then sits where it pins, so nothing is pending.

### 4.13 New song (`new-song-start`, `new-song-audio`, `new-song-info`, `new-song-lyrics`, `new-song-timing`, `new-song-tap`, `new-song-create`, `new-song-editor`)

User request 2026-12-19: create a new song from an audio file and its lyrics. User decisions
2026-12-19: notes from the lyrics and the tap-along; a step-by-step page that ends in the
editor; a new folder "Artist - Title" with the media copied in; the tempo detected from the
audio; the lyrics split by hyphenation rules and corrected by hand; the pitch per note from
the detected vocal pitch, notes without one marked; tapping over the whole song, resumable.

**Entry** (`new-song-start`):

- Main menu: "New Song…" (`document-new`, Ctrl+N) is the first item, above Open… (4.2).
- Toolbar of the start screen and the editor: a "New" button (`document-new`) before Open.
- Start screen (4.1): the placeholder's `explanation` becomes "Open an UltraStar song file
  (.txt), drop one onto this window, or create a new song from an audio file."; next to the
  helpful action "Open song…" a second button "New song…" (`document-new`).
- With a song open and unsaved changes, the Save changes? dialog (5.1) comes first.
- Dropping an audio file (`.opus`, `.mp3`, `.ogg`, `.m4a`, `.flac`, `.wav`) on the start
  screen opens the New song page with that file as the song audio. On the editor, dropping
  an audio file keeps the message of section 6.

**The page** (all steps): a `Kirigami.Page` pushed onto the stack like the settings page; the
window title is "New song · USDX Song Editor". Layout top to bottom: header toolbar, step bar,
the step's body, footer.

- Header toolbar: `[Cancel (go-previous)]`, the step's own items, `<->`, "Step 3 of 6"
  (`smallFont`, `disabledTextColor`). Cancel opens 5.8.
- Step bar (window background, 1 px border below, 8 / 16 px padding, 6 px spacing): six
  steps "1 Audio", "2 Song info", "3 Lyrics", "4 Timing", "5 Tap", "6 Create", joined by a
  flexible 2 px line. A step is a 22 px circle with its number (`smallFont`, DemiBold) and
  its name (`defaultFont`): a step already done has a filled `highlightColor` circle with the
  number in `highlightedTextColor` and is a link (pointing-hand cursor) that goes back to it;
  the current step has a 2 px `highlightColor` ring, the number in `highlightColor` and its
  name in DemiBold; later steps have a 2 px ring in the strong grid colour and their number
  and name in `disabledTextColor`, and are not clickable. The line after a done step is
  `highlightColor`, the others the strong grid colour.
- Footer (window background, 1 px border above, 8 / 16 px padding): on the left the
  background job line (`smallFont`, `disabledTextColor`): "Detecting the pitch of the vocals
  track… 47 %" while it runs, "Pitch of the vocals track ready" when done ("of the song
  audio" without a vocals track); `<->`; [Back (go-previous)] (disabled on step 1),
  [Next] (the default button, no icon; step 6: "Create song" with `dialog-ok-apply`).
- Next is enabled when the step is complete (below). Back and the step links keep every
  input. Nothing is written to disk before Create song.
- Esc opens 5.8 except on step 5 while recording, where it stops the recording.

**Step 1 Audio** (`new-song-audio`): a `FormCard` page (the properties page style, 4.9).

- Card "Audio": rows "Song audio (required)", "Vocals track", "Instrumental track". Card
  "Pictures and video": rows "Cover", "Background", "Video". Each row is a read-only field
  with the path (`~` for the home folder; "none" as the placeholder) and a "Browse…" button
  (`document-open`) that opens a `FileDialog` with the matching name filters ("Audio files
  (*.opus *.mp3 *.ogg *.m4a *.flac *.wav)", "Images (*.jpg *.jpeg *.png)", "Videos (*.mp4
  *.mkv *.webm *.avi)", plus "All files (*)"). A filled optional row has a trailing clear
  button (`edit-clear`).
- Under an audio row, the probe result as its description: "Opus · 3:41 · 48 kHz stereo ·
  becomes #AUDIO and #MP3" for the song audio, "· gives the notes their pitch" for the vocals
  track; the instrumental track shows the format and length only. The format is a short name
  (user decision 2026-12-19, "Short names"): Opus, Vorbis, MP3, AAC, FLAC, WAV (any
  uncompressed PCM), else GStreamer's codec description. The rate reads "48 kHz", "44.1 kHz",
  "22.05 kHz"; the channels "mono", "stereo" or "6 channels". A file that cannot be played
  shows the delegate's Error status "This file cannot be played" instead.
- Under the cards a `FormSectionText`: "The files are copied into the new song folder when the
  song is created; the originals stay where they are. Drop files onto this page to fill the
  fields." Dropping a file fills the first empty row whose filter matches it (audio: song
  audio, then vocals, then instrumental; a file name containing "[Vocals]" or
  "[Instrumental]" goes to that row).
- Choosing another song audio while taps exist asks first (user decision 2026-12-19, "Drop
  taps and tempo"): `PromptDialog` type Warning, title "Use another song audio?", text "The
  112 taps and the detected tempo belong to the current song audio and are dropped.", buttons
  "Use the new file", "Cancel". The tempo is detected again for the new file.
- When the vocals track is set (else the song audio), the pitch detection of that file starts
  in the background (the R-13 detection and cache); a changed file restarts it. Without a
  vocals track the job line adds " (no vocals track: the pitches will be less reliable)". A
  failed detection reads "The pitch of the vocals track could not be detected: <reason>";
  the song is then created without detected pitches (every note marked, P10-08).
- Complete: the song audio is set and playable.

**Step 2 Song info** (`new-song-info`):

- Card "Song": #ARTIST and #TITLE in one row (required, placeholder "required"; the
  description "Filled from the audio file's tags"), #LANGUAGE (editable combo of the
  languages with hyphenation rules, English names as UltraStar writes them, any text allowed)
  and #YEAR in one row (description "The language picks the syllable rules for the lyrics"),
  #GENRE and #CREATOR in one row (placeholder "empty").
- Artist and title come from the song audio's tags (`artist`, `title`) when it has them, else
  from its file name split at the first " - "; the language is preset from the tags'
  `language-code` when present (a two-letter code; a code without a known language presets
  nothing). A file name without " - " fills neither. Typed values are never overwritten.
- Card "Song folder": "Songs folder" (field + "Browse…", a folder dialog; description "Chosen
  for each new song; starts empty"); then "The new folder and its files", a `fixedWidthFont`
  block listing the folder and every file it will hold, each followed by "new" or "copied"
  (`disabledTextColor`): `Artist - Title.txt` (new), `Artist - Title.<ext>` (song audio),
  `Artist - Title [Vocals].<ext>`, `Artist - Title [Instrumental].<ext>`,
  `Artist - Title [CO].<ext>`, `Artist - Title [BG].<ext>`, `Artist - Title.<ext>` (video;
  user decisions 2026-12-19: the Factory's suffixes, `[BG]` for the background). The
  characters `/ \ : * ? " < > |` and control characters become `_`; leading and trailing dots
  and spaces are removed. The preview follows every keystroke. A file chosen for two rows
  (for example one video file as song audio and video) is copied once and both headers name
  it; two different files that would get the same name (a song audio and a video that are
  both `.mp4`) show the error line "The song audio and the video would get the same file
  name." and Next stays disabled (user decision 2026-12-19, "Use one file").
- When the folder exists, the card shows the error line "A folder with this name already
  exists in <songs folder>" and Next stays disabled.
- Complete: artist, title and songs folder set, the folder does not exist yet.

**Step 3 Lyrics** (`new-song-lyrics`):

- Toolbar items: `[Load from file… (document-open)] [Split again (view-refresh)] "Rules"
  [ComboBox: the hyphenation languages and "None"]`. Rules is preset from #LANGUAGE ("None"
  when the language has no rules). Load from file opens a .txt (UTF-8 or Windows-1252 as the
  byte layer decides) and replaces the text after asking when the text is not empty
  ("Replace the lyrics?" PromptDialog, Replace / Cancel).
- Body: two columns. Left (rest): section label "LYRICS, ONE LINE PER SUNG PHRASE", a
  `QQC2.TextArea` in `fixedWidthFont` with the text, `|` drawn in `highlightColor` and bold
  (a syntax highlighter), then a help line (`smallFont`, `disabledTextColor`): "| splits a word
  into syllables: type one to split, delete one to join. A ~ after a word holds its vowel on
  one more note. Empty lines are skipped." Right (360 px, 1 px border left): section label
  "NOTES TO TAP · 42 LINES · 318 SYLLABLES" and the preview: one row per line, the line
  number (`smallFont`, `disabledTextColor`, 24 px), the syllables as chips (the note chip
  style of the lyrics lane, 3.6) with 6 px between words and 1 px inside a word, and the
  syllable count right aligned. A held syllable (`~`) is a chip in the freestyle note colour
  (2.3). The row of the line under the text cursor has the `highlightColor` at 15 %
  background.
- The syntax is the line text syntax of the line text editor (5.4, plan 6.5): white space
  separates words, `|` splits syllables, `~` starts a held syllable. Each non-empty line is one
  sung line.
- When text arrives (paste into an empty field, Load from file), every word without a `|` or
  `~` is split with the Rules language's hyphenation patterns (plan 6.13); the `|` are
  written into the text. Split again removes every `|` and splits the whole text anew; it asks
  first when the text already has splits ("Split all words again? Your own splits
  are replaced.", Split / Cancel). Typing never splits on its own.
- Changing the lyrics after tapping keeps the taps up to the first changed syllable (user
  decision 2026-12-19, "Keep up to the change"; a new line break changes no syllable). When
  an edit drops taps, an Information `InlineMessage` under the preview says so: "This change
  dropped 3 taps. Tapping goes on from the first changed syllable." (singular "1 tap"); it
  closes with the next edit that drops none.
- A line with more syllables than the setting "Warn when a lyrics line has more than" (4.10,
  default 12) shows a Warning `InlineMessage` under the preview for the first such line:
  "Line 23 has 15 syllables. Long lines are hard to read while singing; an Enter in the text
  splits it into two lines." It does not block Next.
- Complete: at least one syllable.

**Step 4 Timing** (`new-song-timing`):

- Card "Tempo": "Detected tempo"; the tempo in 20 pt DemiBold "112.0" and "beats per
  minute"; the buttons "Play with clicks" (`media-playback-start`, checkable) and "Tap tempo"
  (`input-keyboard`, checkable). A row "Half or double:" with three exclusive buttons (half,
  detected, double, one decimal) and "or type" with a field (one decimal, 30.0-300.0). Then
  the description, always shown: "Check the tempo with the clicks before you go on." (user
  decision 2026-12-19: no beat pill; the detector's confidence does not tell a right tempo
  from a wrong one, plan 7.3). Under it a 60 px strip: the song audio's waveform
  of the first 10 s from the first beat with a 1 px tick per beat (every fourth tick full
  height in `textColor`, the others half height in `disabledTextColor`) and time labels
  every 2 s on even seconds under it, the strip's start included ("0:12.0"; `smallFont`,
  `disabledTextColor`; a label that does not fit is left out).
- While the tempo is detected (when the step opens the first time and when the song audio
  changes): a `Kirigami.LoadingPlaceholder` "Detecting the tempo…" with progress replaces the
  card.
- When no tempo is found (the detection finds none, or refuses the audio, for example a
  silent file; plan 7.3): "Detected tempo" reads "No tempo found in the song audio." in
  `disabledTextColor`, the tempo and the half/double buttons are empty and disabled, the
  description reads "Tap the tempo or type it." and the strip shows the waveform without
  ticks; Tap tempo and the typed value set the tempo, after which the card works as above.
- "Play with clicks" plays 10 s of the song audio from the first beat with a short click on
  every beat at the chosen tempo; pressing it again stops. The song plays at half level and
  the click at half level, so the sum never clips (user decision 2026-12-19, "Song at half,
  click at half").
- "Tap tempo" (user decision 2026-12-19) plays the song audio from the first beat; the user
  presses Space on the beat; after 8 presses the median interval sets the tempo (one
  decimal), the playback stops and the button unchecks. The description shows "Tap tempo:
  press Space on every beat · 5 of 8" meanwhile. Esc or pressing the button again stops
  without a change. The beat ticks of the strip then follow the tapped tempo from the first
  press, and the half / detected / double buttons follow it too (the tapped tempo is the
  middle one; user decision 2026-12-19, "Follow the tap").
- Card "Note grid": description "How finely the tapped notes snap"; three exclusive buttons
  "Coarse · 133.9 ms", "Fine · 67.0 ms", "Very fine · 33.5 ms" (the length of one UltraStar
  beat at the chosen tempo, one decimal, a tie rounded up: "31.3 ms" at 120.0; user decision
  2026-12-19: Fine is the default). Under it:
  "Writes #BPM:224 (two grid beats per sixteenth note). Fine suits most songs; very fine keeps
  fast syllables apart." (Coarse: #BPM = tempo, "one grid beat per sixteenth note"; Fine: 2 x
  tempo; Very fine: 4 x tempo, "four grid beats per sixteenth note"; the #BPM written with up
  to two decimals.) Then a row "#GAP" with "Set from the first tapped syllable in the next
  step."
- Complete: a tempo above 0.

**Step 5 Tap** (`new-song-tap`): the tap-along of 4.8 for a song without notes.

- Toolbar items: `"Speed" [0.5x | 0.75x | 1x] "Track" [ComboBox: Song audio, Vocals,
  Instrumental (missing ones disabled)] <-> "Latency" [field, read-only] [Calibrate…]`.
  Speed starts at the settings' tap speed. Speed, Track and Calibrate change whenever no
  run plays, also with taps (the taps stay; user decision 2026-12-19, "Whenever not
  playing"); during a run they are disabled. Calibrate opens the Measure tap latency dialog
  (5.7); a used latency applies to the next run.
- Main area as in 4.8: status line "Line 3 of 42 · 0:18.4 · recording" (states "ready -
  press Space to start", "pre-roll", "recording", "stopped - press Space to go on",
  "finished"); the current line in 22 pt with the next syllable highlighted; "next: …"; the
  Space key cap; the help line "Press Space at the start of each highlighted syllable and
  hold it for the note length. Backspace takes the last tap back. Esc stops; the taps are
  kept."
- Lane (70 px, as 4.8): the tapped notes as 10 px high bars in `highlightColor` on a time
  axis of 18 s centred on the playhead (a 1 px line in `negativeTextColor`; the held press
  is a bar up to it), a line break as a 1 px dashed vertical line in the strong grid colour
  at the midpoint between the lines, time labels every 2 s.
- Space starts the playback 2 s (the settings' pre-roll) before the first untapped
  syllable's expected place: the song start for the first syllable, else the last tap's
  release. Every press starts the highlighted syllable at the press time, the release ends it.
  A line is done after its last syllable; the next press starts the next line. Backspace
  takes the last tap back (and steps back across a line start). Stop (status bar button) or
  Esc stops and keeps the taps; Back and Next keep them too. The latency of the settings is
  subtracted as in 4.8 (times the playback speed). Presses during the pre-roll record
  nothing; Backspace while Space is held drops that press; Stop while Space is held ends the
  syllable at the stop.
- Status bar: "Taps 19 / 318" (a held press counts), "Playback 0.75x, pitch kept", `<->`,
  [Stop] (enabled during a run); Back and Next in the footer. A run stops at the end of the
  audio with the taps kept; leaving the step stops it too.
- Complete: every syllable has a tap (user decision 2026-12-19).

**Step 6 Create** (`new-song-create`): three cards.

- "Song": "Lumen Harbor - Paper Lanterns" and "English · 42 lines · 318 notes · 0:12.48 to
  3:29.10"; "#BPM 224 (one beat = 67.0 ms)" and "#GAP 12480 ms (the first tap)".
- "Pitch": "From the detected pitch of the vocals track" (or "of the song audio"); a 10 px bar
  split into the share of notes with a detected pitch (`positiveTextColor`) and the share with
  a borrowed one (`neutralTextColor`), then two rows: "291 notes: the median detected pitch
  under the note" and "27 notes: no pitch detected under them, the pitch of the note before;
  marked for review in the editor". While the detection still runs: "Waiting for the pitch
  detection… 81 %" and Create song stays disabled.
- "Files": the folder path (`fixedWidthFont`) and "1 new song file (format 1.1.0, UTF-8, LF)
  and 3 copied files, 9.8 MB" (the size of the copies and the song file in SI units: kB
  below 1 MB, one decimal, floored to the tenth; user decision 2026-12-19, "1 MB = 1,000,000
  bytes").
- Footer left: "The song is saved and opened in the editor." Create song: makes the folder,
  copies the files, writes the song file and opens it (user decision 2026-12-19: saved at
  once). It is added to the recent songs. A failed step removes everything already written
  (the folder included), shows the Error `InlineMessage` "Could not create the song: <reason>.
  Nothing was written; your input is still here." at the top of the step, and stays on step 6.
  While the song is written, Back, Create song, Cancel and Esc are disabled, and closing the
  window is refused with the passive notification "The song is being written." (user
  decision 2026-12-22, "Block while writing"). On success the page closes
  without asking (the input is in the song now) and the editor opens the song.

**After Create** (`new-song-editor`): the editor (4.3) with the new song, saved and with an
empty undo history; the pitch overlay is switched on for this song: it shows whatever the
`show_pitch` setting says until another song opens, the toolbar's pitch switch shows it on,
and pressing the switch writes the setting as usual and ends the override (user decision
2026-12-19, "This song only").

- Notes whose pitch was borrowed are "marked for review": a 1.5 px dashed outline in
  `neutralTextColor` around the note (inside the note's own border), and their lines a 6 px
  dot in `neutralTextColor` right of the line text in the lines pane, before the health dot,
  which stays (tooltip "2 notes to review"; user decision 2026-12-19, "Second dot"). The line
  header shows a pill "2 notes to review" (`neutralTextColor` on `neutralBackgroundColor`,
  as the health pill) after the health pill, which stays (user decision 2026-12-19, "Both
  pills").
- An Information `InlineMessage` at the top of the editor column: "27 notes got the pitch of a
  neighbour because no pitch was detected under them. They are outlined until you change
  them." with actions "Previous" (`go-previous`), "Next marked note" (`go-next`) and "Clear
  marks" (`edit-clear-all`). Previous and Next select the marked note and bring its line into
  view; they go in song order from the selection (Next from its last note, Previous from its
  first; without a selection Next starts at the first mark and Previous at the last) and stop
  at the ends, where the action is disabled (user decision 2026-12-19, "Stop at the ends").
  Above the line header, with the editor column's other banners.
- A mark goes away when that note's pitch changes (any edit or undo that leaves the note with
  another pitch than the borrowed one) and does not come back when the pitch returns; a
  deleted note takes its mark with it, a split keeps it on the left part, and inserts and
  deletes before a mark move it with its note (also the repair page's Apply). The message
  goes away with the last mark or Clear marks. Marks last for the session only and are never
  written to the file (user decision 2026-12-19).

---

## 5. Dialogs

All dialogs are modal, centred on the window, close with Esc (= Cancel). Prompt dialogs are
`Kirigami.PromptDialog` with the given `dialogType`; larger ones are `Kirigami.Dialog`.
Buttons are listed in the order they must appear; the first is the default button
(Enter). Use the dialog's `customFooterActions` or `standardButtons`; if the platform reorders
standard buttons, the platform order wins.

### 5.1 Save changes? (`unsaved-changes`)

- Type Warning. Title "Save changes?". Text:
  `"<Title>" has 2 unsaved changes. If you continue without saving, they are lost.`
  (singular "1 unsaved change").
- Buttons: "Save" (`document-save`), "Discard" (`edit-delete`), "Cancel".
- Shown before: closing the window, Open…, opening a recent song, dropping a file, Reload from
  Disk. Save saves and then continues; a failed save stops (section 6) and nothing continues.

### 5.2 Song changed on disk (`changed-on-disk`)

- Type Warning. Title "Song changed on disk". Text:
  `Another program changed "<file name>" after you opened it.` and, in `disabledTextColor`:
  `Overwrite replaces those changes with yours. Reload discards your 2 unsaved changes and opens the file as it is now.`
  (without unsaved changes the second sentence is "Reload opens the file as it is now.").
- Buttons: "Overwrite" (`document-save`), "Reload" (`view-refresh`), "Cancel".
- Checked before every save and when the window becomes active again. Without unsaved
  changes, a change found on activation reloads silently and shows the passive notification
  "Reloaded: the file changed on disk."

### 5.3 Open song (file dialog)

`QtQuick.Dialogs.FileDialog` (verified available, 6.2+), title "Open song", name filters
"UltraStar songs (*.txt)" and "All files (*)", starting folder: the folder of the current
song, else of the most recent song, else the home folder.

### 5.4 Line text editor (`line-text`)

User decision 2026-11-18 ("Inline line field"): the line text is edited in the lyrics lane,
not in a dialog. The editor is a non-modal popup of the note sheet whose top edge lies on
the lyrics lane's top; the notes stay visible above it.

- Opens: the lyrics lane's Edit line text button (3.6) and Ctrl+E, for the current line.
  The current line cannot change while it is open (it closes first).
- Row 1, over the lyrics lane from the gutter's right edge to the sheet's right edge: a
  `QQC2.TextField` with the line text (build plan 6.5 syntax: a space separates words, |
  splits a word into syllables, ~ continues the previous syllable on a new note), lane
  height minus 2 px, its placeholder the help sentence. Enter applies, Esc cancels.
- Below, a panel in the window background colour with a 1 px separator border on top,
  spanning the whole sheet width, gutter included (it overlaps the gap and waveform lanes and, when taller, the
  inspector; 6 px padding, 6 px spacing):
  1. The preview strip, 24 px high: one chip per syllable at `x(beat)` of the sheet, so it
     lines up with the notes above (1 px border, radius 4, 0 / 4 px padding, `smallFont`),
     elided on the right at the next chip's x minus 2 px. Unchanged: neutral border on the
     window background; changed syllable: `highlightColor` border on highlight at 20 %;
     new note: `positiveTextColor` border on positive background. A chip left of the view
     sits at the gutter edge; a chip narrower than 12 px is hidden.
  2. The count message (Information InlineMessage) and the refusal (Error InlineMessage),
     each hidden while empty; the texts are those of the "Local to the edit" rule below.
  3. "Ask me per note": one row per count change (see below).
  4. A row: "When counts differ" (`disabledTextColor`) [Split / merge longest notes | Ask
     me per note], then right aligned "Apply" (`dialog-ok-apply`, default look, disabled
     when the text cannot apply) and "Cancel" (`dialog-cancel`).
- Apply is one undo step ("Edit line text"); an unchanged text just closes.
- Count fixes (user decision 2026-11-15, "Local to the edit"): only the stretches of notes
  whose syllables changed are re-mapped (plan 6.5); the info message names each stretch:
  `<S> syllables for <N> notes.` then per stretch `"<syllables>" now has <m> syllables on
  <n> notes. The editor will split "<note>" (<L> beats) into <k> notes of <a>, <b> and <c>
  beats at the same pitch.` or `... The editor will merge "<a>" and "<b>" (<L> beats) into
  one note.` Counts up to twelve are words, the totals digits. The mockup's example text
  (13 syllables, "three syllables on two notes" for a one-note stretch) is not consistent
  with its own input; the implemented text follows the rule above (recorded in PROGRESS
  P6-02).
- "Ask me per note" (user decision 2026-11-15, "Pick note per change"): under the message,
  one row per count change: "Split note" or "Merge notes" (`disabledTextColor`) and a
  ComboBox of the candidates (split: `"<note>" (<L> beats)` for every note of the stretch
  long enough; merge: `"<a>" + "<b>" (<L> beats)` for every run that can merge), preset to
  the automatic choice; a pick updates the chips and the message.
- A text that cannot apply (no syllable, notes too short, a count change in a relative-mode
  song) shows its reason in an Error InlineMessage under the info message and disables
  Apply; the chips are empty then.

### 5.5 Export anchors for the Factory (`export-anchors`)

- `Kirigami.Dialog`, title "Export anchors for the Factory", preferred width 640 px. The
  window owns it (user decision 2026-11-20, round R-09): the main menu's Export Anchors opens
  it over the page on top, the repair page's Export anchors.txt button opens the same one.
- Contents: an Information InlineMessage "9 lines: 7 whose timing you changed, 2 pinned
  anchors. No end pin." (counts from the export content, decision D-12); the exact file text
  in a read-only `QQC2.TextArea` with `fixedWidthFont` 9 pt, comment lines in
  `disabledTextColor`; one Warning InlineMessage per check finding (build plan 6.11) with the
  action "Leave it out" where leaving the line out resolves it; a row "Save to" + read-only
  field with the path (elided in the middle) + "Change…" (`folder-open`, opens a save
  FileDialog).
- Buttons: "Export" (`document-export`, default), "Cancel". Export is disabled when the file
  would have no anchor line.
- If the target exists: PromptDialog type Warning "Replace the existing anchors.txt?" with
  "Replace" and "Cancel". After writing: passive notification "Anchors exported".

### 5.6 Upgrade to format 1.1.0 (`upgrade`)

- `Kirigami.Dialog`, title "Upgrade to format 1.1.0", preferred width 640 px.
- Contents: a `smallFont` line describing the file ("An unversioned song, Windows-1252, CRLF
  line endings."); a bullet list of the planned changes (wording as in the image, one bullet
  per change from build plan 6.12); the diff in a read-only `fixedWidthFont` area: added lines
  prefixed `+` in `positiveTextColor`, removed lines `-` in `negativeTextColor`, two context
  lines around each change, longer unchanged runs collapsed to one `disabledTextColor` line
  "… 412 unchanged lines …"; then "Nothing is written until you save. Undo reverts the
  upgrade." (`smallFont`, `disabledTextColor`).
- Buttons: "Upgrade" (`go-up`, default), "Cancel". Upgrade applies the whole plan as one
  undo step (the encoding, BOM and line endings included).
- As built (task P8-01): the diff compares the text lines, so the encoding, BOM and line
  ending changes appear only in the bullet list. The bullets, in this order: "Set #VERSION
  to 1.1.0" / "Change #VERSION from 1.0.0 to 1.1.0", "Add #AUDIO with the value of #MP3
  (#MP3 stays, format 1 still requires it)", "Remove #RELATIVE:no" / "Convert the relative
  beats to absolute beats and remove #RELATIVE:yes", "Remove #ENCODING:CP1252", "Convert the
  text from Windows-1252 to UTF-8", "Remove the byte order mark", "Change line endings from
  CRLF to LF" / "Change the mixed line endings to LF", "Add the missing E at the end" / "Add
  the line break after E", "Remove the 3 empty lines after E".

### 5.7 Measure tap latency (`latency-calibration`)

- `Kirigami.Dialog`, title "Measure tap latency", preferred width 470 px.
- Text: "Eight clicks play, one per second. Press Space exactly on each click." A row of 8
  circles (18 px, 2 px border in the strong grid colour, 10 px spacing): filled
  `highlightColor` when that click got a valid tap, `highlightColor` border for the click now
  playing. Under it, centred, `smallFont`, `disabledTextColor`:
  "Click 6 of 8 · measured so far: 34, 38, 36, 31, 37 ms · median 36 ms".
- Buttons: "Use 36 ms" (default, enabled after all 8 clicks have a tap; the number is the
  current median), "Start again" (`view-refresh`), "Cancel".
- A tap more than 300 ms from its click is ignored (its circle stays empty).

### 5.8 Discard the new song? (`new-song-cancel`)

- Type Warning. Title "Discard the new song?". Text: `The lyrics and the 112 taps so far
  will be lost. Nothing has been written to disk yet.` (without taps: `The lyrics will be
  lost. Nothing has been written to disk yet.`; singular "1 tap").
- Buttons: "Keep editing" (default), "Discard" (`edit-delete`).
- Shown on Cancel, Esc (outside the tap recording) and closing the window while the New song
  page holds lyrics or taps; without them the page closes at once. Discard returns to where
  the workflow started: the start screen or the song that was open.

---

## 6. Messages and notifications (`errors-and-notifications`)

| Situation | Form | Text |
|---|---|---|
| Save failed | Error `InlineMessage` at the top of the editor column, stays until a save succeeds; actions "Try again" (`document-save`) and "Save as…" (`document-save-as`) | `Could not save: <reason>. Your changes are still here.` with reasons such as `no permission to write "<file name>"`, `the disk is full`, `the folder no longer exists` |
| Open failed | `PromptDialog` type Error, title "Cannot open song", button "OK"; the current song stays open | `"<file name>" is not an UltraStar song: it has no #BPM header.` / `"<file name>" could not be read: <reason>.` |
| Editing action refused | Passive notification (`showPassiveNotification`, 4000 ms) | `Notes cannot move before the song start. Lower #GAP in Song properties first.` / `A note needs a length of at least 1 beat.` / `Notes in different lines cannot be merged.` / `Phrase ends must stay between two notes.` / `The shifted lines would overlap the lines that stay. Shorten the range or move the first note less.` / `This tag needs a number such as 300 or 12.5; #BPM needs one above 0.` (Song properties) |
| Saved | Passive notification, 2000 ms | `Saved` (first save of a session: `Saved. Backup written to "<file name>.bak".`) |
| Anchors exported | Passive notification, 2000 ms | `Anchors exported` |
| Reloaded after external change | Passive notification, 4000 ms | `Reloaded: the file changed on disk.` |
| Dropped file not a .txt | Passive notification, 4000 ms | `Only UltraStar song files (.txt) can be opened.` |
| New song not created | Error `InlineMessage` at the top of step 6 of the New song page (4.13), stays until the next try | `Could not create the song: <reason>. Nothing was written; your input is still here.` with reasons such as `no permission to write in "<songs folder>"`, `the disk is full`, `a folder with this name already exists` |
| Audio playback error | Warning `InlineMessage` like 4.4 | `The audio file "<name>" could not be played: <GStreamer message>.` |

Error texts say what happened and what still works or what to do; no apologies.

---

## 7. Enablement matrix

| Control | No song | Song, no audio | Read-only | Repair page | Tap recording |
|---|---|---|---|---|---|
| Open, Open Recent | ✅ | ✅ | ✅ | ✅ | ❌ |
| Save, Save As | ❌ | ✅ | ❌ | ✅ | ❌ |
| Undo, Redo | ❌ | ✅ (when available) | ❌ | ✅ | ❌ |
| Play, Play line, Loop, Track, Speed | ❌ | ❌ | ✅ | ✅ | ❌ (tap controls playback) |
| Repair timing | ❌ | ✅ (tap-along needs audio) | ❌ | - | - |
| Song properties | ❌ | ✅ | ✅ (read-only form) | ✅ | ❌ |
| Note editing (mouse, keys, inspector, line type, line text, Add note) | ❌ | ✅ | ❌ | ❌ (repair tools only) | ❌ |
| Export anchors | ❌ | ✅ | ✅ | ✅ | ❌ |
| Settings | ✅ | ✅ | ✅ | ✅ | ❌ |
| New song | ✅ | ✅ | ✅ | ❌ (leave the repair page first) | ❌ |

---

## 8. Screenshot harness and acceptance procedure

### 8.1 Harness (build plan task P3-06)

Debug builds of `usdx-song-editor` accept:

```
usdx-song-editor --screenshot <out.png> --demo-state <name> [--song <file.txt>] [--size 1280x800]
```

- Runs with `QT_QPA_PLATFORM=offscreen`, `QT_QUICK_CONTROLS_STYLE=org.kde.desktop`,
  `QT_QPA_PLATFORMTHEME=kde`, opens the song (a copy in a temp folder, never the original),
  puts the app into the named demo state, waits until the window is idle (no pending
  analysis; at most 10 s), saves an image of the window's root item with `grabToImage` and
  `saveToFile`, and exits 0. (Verified on this machine: an item in an offscreen window grabs
  and saves correctly with real Breeze controls.)
- Theme: by default the user's colour scheme. For Breeze Light, run with `XDG_CONFIG_HOME`
  pointing to a temp folder that holds a `kdeglobals` copied from
  `/usr/share/color-schemes/BreezeLight.colors`; for Breeze Dark, the same with
  `BreezeDark.colors`. (Verified: this switches `Kirigami.Theme` between `#eff0f1` and
  `#202326` window backgrounds without touching the user's desktop settings.) The temp
  `XDG_CONFIG_HOME` also isolates the app settings, which is wanted.
- Pixel check (P3-06, measured correction of the original assumption): the page header
  toolbar covers the top edge of the window, so the pixel at (5, 5) is the toolbar
  background (`#dee0e2` light, `#292c30` dark) and the window background of the theme
  (`#eff0f1` light, `#202326` dark) shows at every point below it, for example (5, 60).
  The test asserts both pixels.
- Demo states reproduce the reference images: `editor` (aequitaS - Realize The Real Lies from
  the test songs, line 3 current, note 3 selected, playhead at beat 181, track Vocals, two
  committed edits), `repair-anchor` and `repair-block` (lines 15-22 compressed to 1:06.18 -
  1:12.00 as in the build plan's synthetic fault, anchors on lines 15 and 23), `tap-along`
  (12 taps recorded), `line-text`, `song-properties`, `start-screen` (three recent songs
  from the test folders), `main-menu` (Open Recent open), `audio-states-missing`,
  `audio-states-loading`, `audio-states-no-vocals`, `read-only` (a fixture with
  `#VERSION:2.0.0`), `unsaved-changes`, `changed-on-disk`, `export-anchors`, `upgrade` (fixture
  `cp1252_unversioned.txt`), `settings`, `latency-calibration` (5 taps), `save-error`,
  `refused-action`, `open-error`, and for 4.13 `new-song-start` (main menu open),
  `new-song-audio`, `new-song-info`, `new-song-lyrics`, `new-song-timing`, `new-song-tap`
  (19 taps), `new-song-create`, `new-song-editor` and `new-song-cancel`, all from a fixture
  draft (a test tone as the song audio, the lyrics of the mock page).
- A script `scripts/ui-shots.sh` renders every demo state in both themes into
  `target/ui-shots/<name>-<theme>.png`, with the memory guard of `scripts/dev.sh`.

### 8.2 Acceptance for every UI task

1. Render the task's screens with `scripts/ui-shots.sh <names>` in light and dark.
2. Open each image next to `Plan/mockups/<name>-<theme>.png` (an agent reads both PNG files)
   and check, in this order:
   - the same elements are present, in the same order and grouping;
   - every text matches this document exactly (`qsTr` source strings);
   - colours follow the roles in 2.3 in both themes (no hard-coded light-only colour);
   - the app-drawn parts (sheet, lanes, list rows, chips, pills, dots, flags, key cap) match
     the sizes in this document within 2 px;
   - native controls look like Breeze controls (they will differ from the mock by a few
     pixels; that is expected);
   - nothing is clipped, overlaps or wraps where this document says one line.
3. Write the result into `Plan/PROGRESS.md` for the task: the screens checked, both themes,
   and every deviation with its reason. A deviation without a reason in this document fails
   the task.
4. The user does a final visual check on the real desktop (Wayland, Plasma) for each phase;
   agents do not change the user's desktop theme or settings for this.
