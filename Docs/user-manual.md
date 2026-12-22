# USDX Song Editor - User manual

This manual describes the application as specified; sections note where a feature is not
part of the current development build yet (see `Docs/status.md` for the exact list).
Everything described here follows the binding specification in `Plan/UI_SPEC.md`.

- Application: USDX Song Editor (`io.github.ueda_ichitaka.UsdxSongEditor`)
- Version this manual describes: 0.9.6

## Contents

1. Starting and quitting
2. The start screen
3. Opening songs
4. The editor window
5. Repair timing
6. Saving and backups
7. Read-only songs
8. Audio states
9. Dialogs and messages
10. Main menu
11. Keyboard shortcuts
12. Settings
13. The About page
14. Where the settings live
15. Creating a new song

## 1. Starting and quitting

Start the application from the KDE menu ("USDX Song Editor") or run `usdx-song-editor` in
a terminal. With a song path as argument the application opens straight into the editor:

```sh
usdx-song-editor /path/to/song.txt
```

The window opens at the size it had when you last closed it (1280 x 800 the first time);
the minimum is 960 x 600. The title bar always tells you where you are:

```
<Artist> - <Title> · USDX Song Editor
```

with a `* ` prefix while the song has unsaved changes and a ` (read-only)` suffix for
read-only songs. Without a song the title is just `USDX Song Editor`.

**Quitting:** Ctrl+Q or the main menu's Quit. If the song has unsaved changes the Save
changes? dialog asks first (section 9); the window size is remembered only when the window
really closes.

## 2. The start screen

Without a song the editor page shows a placeholder: "No song open" with the hint "Open an
UltraStar song file (.txt), drop one onto this window, or create a new song from an audio
file." and the buttons **Open song...** and **New song...** (section 15). Dropping an audio
file on the start screen opens the New song page with it.

Below it sits the recent songs list (up to 10 entries). Each row shows:

- first line: `Artist - Title`, read from the song file itself; a song without those
  headers is listed under its file name
- right of it: when you last opened it - "today", "yesterday", or the date
- second line: the folder path with `~` for your home folder

Missing files stay in the list but are greyed out and show "File not found". Click a row
to open the song. "Clear List" in the Open Recent submenu empties the list.

## 3. Opening songs

Four ways, all guarded the same way (section 9):

- **Open** in the toolbar or Open... in the main menu (Ctrl+O). The file dialog starts in
  the folder of the current song, else of the most recent song, else your home folder.
- A row in the recent songs list.
- **Drag and drop**: drop a `.txt` file anywhere on the window. Dropping something else
  shows "Only UltraStar song files (.txt) can be opened."
- The command line (section 1).

A file that cannot be read or is not a song shows the Cannot open song dialog (section 9)
and keeps the previously loaded song open.

## 4. The editor window

The editor page is a toolbar on top, the song area below and a status bar at the bottom.

### 4.1 Toolbar

Left to right:

| Control | Does |
|---|---|
| Main menu (icon) | opens the main menu drawer (section 10) |
| New | opens the New song page (Ctrl+N, section 15) |
| Open | opens the file dialog |
| Save | saves to the song's own file (enabled with unsaved changes on an editable song) |
| Undo / Redo | undo and redo of every edit step, unlimited |
| Play | plays the song from the current position (Space) |
| Play line | plays the current line with the padding of the settings before and after, 0.3 s by default (P) |
| Loop | repeats the current line or selection (L) |
| Add note | the next click or drag on the note sheet places one new note (Esc cancels) |
| Track | picks Mix, Vocals or Instrumental; missing tracks are greyed out (V). A newly opened song starts on the track the settings choose (Vocals when the song has a vocals file) |
| Waveform | the track the waveform lane under the notes shows: **Same as playback** (default) or a fixed Mix, Vocals or Instrumental, for example the vocals while the mix plays. Remembered; a song without that file shows the playing track |
| Detected pitch (curve icon) | draws the pitch sung in the waveform track as a line over the notes (on by default, remembered; section 4.4). A song you just created shows it whatever the setting says; pressing the button then saves your choice as usual |
| Speed | 0.5x, 0.75x or 1x ([ and ]) |
| Repair timing | opens the repair page (Ctrl+R, section 5) |
| Song properties | opens the song properties page (section 4.6) |

Without a song the toolbar keeps only Play of the playback controls. When the window is too
narrow for every label, New, Play line, Loop, Add note, Repair timing and Song properties show
only their icons (hover them for the name); the labels come back on a wider window.

### 4.2 The lines pane (left)

The pane lists every lyric line of all voices with:

- the global line number (1-based across all voices)
- the start time (m:ss.s)
- a type chip before the text for lines that are not all normal notes: `*` golden, `F`
  freestyle, `R` rap, `G` rap golden, "mixed" when the line mixes types
- the joined syllable text, elided when too long
- a health dot on the right: green "timing looks plausible", amber "suspicious", red
  "racing" with a red bar at the row's left edge; hovering shows the reason
- after creating a song (section 15): a small amber dot before the health dot on lines with
  notes marked for review; hovering shows "2 notes to review"

The search field filters the rows case-insensitively by lyric text. The current line is
highlighted and the list follows it; clicking a row jumps to that line.

### 4.3 The line header (right, above the sheet)

Shows for the current line: its position ("Line 5 of 23"), the time span in m:ss.ss, the
duration, the note count, the syllable rate (syllables per second), the timing health as a
coloured pill, an amber "2 notes to review" pill on a line with notes marked for review
(section 15) and the line type selector. The line's text is edited in the lyrics lane (see
"Editing text" below).

### 4.4 The note sheet (right, centre)

The sheet shows the notes of the song on their pitch rows (the current line opaque, the
other lines faded), each note with its syllable written inside (shortened on narrow notes,
hidden on very narrow ones), with the ruler, the lyrics lane and the waveform lanes, all
drag- and keyboard-editable. It opens on the current line with at least 1.5 s around it (half the
line's length for long lines) and stays put while you step through lines that are already
visible.

**Editing notes with the mouse.** Click a note to select it; Ctrl+click adds a note to the
selection, Shift+click selects every note from the last clicked one to this one. Drag on the
empty sheet to select every note inside the rectangle. Drag a note to move it (a note that is
not selected becomes the selection when you let go); Shift keeps the drag on the first
direction you moved, Alt turns the snapping to neighbouring notes off. A selected note shows
small handles at both ends: within 5 px of an end the cursor turns into a double arrow, and a
drag there moves only that end. The note follows the pointer while a thin outline shows where
it lands; letting go applies the change as one undo step. While you drag, two blue dashed
lines drop from the outline's lower corners down to the waveform, so you can line the note
up with where the singing actually starts and ends (a resize shows only the dragged end).
The dashed line between two lines is the phrase end: drag it between the last note of one
line and the first note of the next.

**Adding notes.** Shift+drag on empty space of the sheet draws a new note: it sits on the
row where you pressed and spans from the beat where you pressed to the beat where you let
go (whole beats). A Shift+click on empty space makes a 4-beat note. Or click **Add note** in
the toolbar: the cursor becomes a crosshair, and the next click (a 4-beat note) or drag
anywhere on the pitch rows places one note, then the mode ends; Esc or a second click on the
button cancels. A new note carries the text `~`, joins the line whose phrase end comes after
it (the dashed line), becomes the selection, and is one undo step. The Insert key adds a
note right after the selected one instead.

**Song start, song end and endcards.** The sheet scrolls from 0:00 to 2 s after the end of
the audio or the last note, whichever is later. **Go to song start** and **Go to song end**
in the toolbar (or Home and End) move the playhead and the view to 0:00 and to the song's
end. To cut off what follows the singing, for example a video endcard, move the playhead
to where the song should end and choose **End Song at Playhead** in the main menu: the
editor writes `#END` there, which makes
UltraStar stop the song at that time, and deletes the notes after it, in one undo step. The
audio file stays untouched. The area after `#END` is shaded; its **Remove song end** button
(or **Remove Song End** in the main menu) takes `#END` out again, and the song end jump
and the scroll limit follow `#END` while it is set.

The inspector below the sheet edits the selected note: **Start** moves the note to another
beat and keeps its length, **Length** changes where it ends, **Pitch** transposes. The
**Line type** box in the line header shows the type of the current line ("Mixed" when its
notes differ); choosing a type there sets it for every note of the line in one undo step.

**Editing text.** Double-click a note, or its syllable in the lyrics lane, or press Enter
with one note selected: a small text field opens over the syllable. Type the new syllable
and press Enter (one undo step); Esc cancels, Tab and Shift+Tab save and move on to the next
or previous note of the line, and clicking elsewhere saves. The word space of the note stays
where it was, so you only type the syllable itself.

To edit a whole line, click the pencil at the left end of the lyrics lane or press Ctrl+E.
The lyrics lane turns into one text field with the line, written the way syllabified lyrics
are written: a space separates words, `|` splits a word into syllables, and `~` continues
the previous syllable on a new note (a held note). For example `the~ au|tho|ri|ties?`. Under
the field, one chip per syllable sits right below the note it lands on: blue for a changed
syllable, green for a new note. Only the notes whose syllables you changed are touched;
everything else keeps its exact text.

When a changed word has more syllables than notes, the editor splits its longest note in
halves (the new notes keep the pitch and type); with fewer syllables it merges the
neighbouring notes with the shortest span. A word added between two notes goes into the
note before it (the first note at the start of the line); a deleted word's note merges into
its neighbour. A blue message explains each split or merge before you apply it. Choose **Ask
me per note** to pick the note to split or the notes to merge yourself, one choice per
change. A note needs at least one beat per syllable; if the notes are too short, the dialog
says so and Apply stays disabled. Apply (or Enter in the field) changes the line as one undo
step; Cancel or Esc closes the field without a change.

**Playhead.** A dotted red line with a small triangle on the ruler marks the playback
position. It runs from the ruler through the notes and the lyrics down to the waveform, so
you can line up a note's start with what you hear and see. To move it, press anywhere in the
ruler or in the waveform lanes; keep the button down and drag to scrub. This works before the
first Play, while playing and while paused; Play then starts where the playhead stands.
The playhead stops at the end of the audio; Play pressed there starts again from 0:00.
While the whole song plays, the current line follows the playback: the lines pane and the
sheet move on to the line being sung. Play line, Loop and autoplay keep the current line.

**Follow Playhead.** With **Follow Playhead** checked in the main menu (or "Follow the
playhead while playing" on the Settings page), the sheet scrolls continuously while the audio
plays: the playhead stays a third of the way into the view and the notes move under it, at
the zoom you had. Near the song start and end the view stops at its limits and the playhead
moves instead. Pressing in the ruler or the waveform lanes holds the scroll until you let
go. The choice is remembered; it is off by default.

The waveform lanes at the bottom of the sheet show:

- the waveform of the playing track, or of the track the toolbar's **Waveform** combo fixes
  (the gutter names it: Mix, Vocals or Instr.), scaled so the loudest moment of the song
  fills the lane; the repair page's sheet and overview strip show the same track;
- below it a thin green lane where the `#VOCALS` track is singing.

**Detected pitch.** With the curve button in the toolbar checked (the default), the pitch
sung in the waveform lane's track draws as a thin magenta line over the notes, so you can
see where the singer is above, below or off the notes. The line:

- follows the **Waveform** combo: Vocals by default when the song has a vocals file; when the
  vocal separation of the song is poor, switch the combo to Mix (the line gets fainter and
  noisier there, instruments add stray pieces);
- is moved by whole octaves to the note sung at that time (the nearest note outside notes),
  so a singer an octave below the notes still draws on them;
- fades where the detection is unsure, and breaks in pauses and big jumps;
- takes no clicks: notes under it stay editable.

The first time a track's pitch is needed, a "Detecting the pitch... N %" badge shows at the
top right of the notes (about 4 seconds per minute of audio); later the result comes from the
cache. The repair page's sheet shows the same line, with the same button.

While a song's audio is read the first time, the lane shows "Reading the waveform... N %";
later openings are instant because the result is cached. Without an audio file it says "No
audio", and without a vocals track a note explains that vocal activity is off.

### 4.5 Status bar (bottom)

The song facts on the left: **BPM** (two decimals), **GAP** (whole milliseconds),
**Playhead** (the playback position in m:ss.ss and its beat), **Format** (the `#VERSION`
value, or "unversioned"); without a song it says "No song open". On the right the state
pills:

- `N unsaved changes` - blue while the song differs from its file
- `read-only` - red; the song cannot be saved
- `audio missing` - grey; the named audio file is not in the song folder

### 4.6 Song properties

The Song properties button, the main menu's Song Properties and the Song properties action
of the missing-audio warning open a page with the song's header tags on the left and the
checks on the right. **Editor** (or Esc) returns to the editor; **Save** saves like the
toolbar's.

The form groups the tags in three cards:

- **Song**: #ARTIST, #TITLE, #LANGUAGE, #GENRE.
- **Timing**: #BPM with the length of one beat under it, #GAP in milliseconds with **Set
  to playhead** (sets #GAP to the playback position), #START and #END side by side.
- **Media**: #MP3, #AUDIO, #VOCALS, #INSTRUMENTAL. A file that is not in the song folder
  shows "File not found in the song folder" under its field.

An edit applies when the field loses focus or you press Enter, and each edit is one undo
step. Emptying a field removes the tag from the file. #GAP, #START and #END take numbers
such as `1200` or `12.5` (a comma works too); anything else is refused with a notice.
Changing #BPM asks "Keep the notes at the same time in the audio?": **Keep times** rescales
every note so it stays where it is sung, **Change tempo only** keeps the beats (the notes
move in time), **Cancel** keeps the old tempo. Every other header line of the file (for
example #COVER, #VIDEO, #CREATOR) is listed under the cards and kept exactly as it is.

The **Checks** panel lists what the format check finds (missing tags, files not found,
overlapping notes, phrase ends inside notes and more) and the lines whose timing health is
suspicious or racing (section 5.1), as information, warning or error messages; a message
that names a line jumps to that line in the editor when clicked. **On save** tells what
saving does: the backup file written once per session, the encoding, BOM and line endings
the file keeps (marked "as read", or "upgraded" after an upgrade), and how many file lines
are changed. **Upgrade** lists what the format upgrade would change, or says there is
nothing to upgrade.

#### Upgrade to format 1.1.0

**Upgrade to format 1.1.0...** in the page's toolbar opens a dialog that describes the file
(for example "An unversioned song, Windows-1252, CRLF line endings."), lists the planned
changes and shows them as a line diff: added lines start with `+` (green), removed lines
with `-` (red), and long unchanged stretches are collapsed. The upgrade:

- sets #VERSION to 1.1.0 when the song has no version or an older 1.0 one; a song that
  already says 1.1.0 or higher (UltraSinger writes 1.2.0) keeps its version;
- adds #AUDIO with the value of #MP3 when #AUDIO is missing (#MP3 stays);
- removes #ENCODING and #RELATIVE; a song in relative mode is converted to absolute beats
  first, after which its notes can be edited;
- converts the text to UTF-8 without BOM and the line endings to LF;
- makes the file end with an `E` line followed by a line break; empty lines after the `E`
  are removed, lines with text after it are kept.

**Upgrade** applies all of it as one undo step; nothing is written until you save, and Undo
reverts the upgrade, the encoding and the line endings included. The button is disabled
with the tooltip "Nothing to upgrade" when there is nothing left to change, and for a song
of another format version or a read-only song.

## 5. Repair timing

**Repair timing** in the toolbar (or Ctrl+R) opens the repair page for the open song. It
fixes lines whose notes run too fast or sit at the wrong time, typically after an automatic
transcription. The **Editor** button returns to the editor. The toolbar's four exclusive
mode buttons switch between **Anchor + stretch**, **Block move/scale**, **Tap-along** and
**Shift #GAP**.
Every Apply (or Use taps) is one undo step.

### 5.1 Timing health

The editor marks every line with a health dot in the lines pane and a pill in the line
header: green "timing looks plausible", amber "suspicious", red "racing". Hovering the dot
shows the reason. The signals are the syllable rate (syllables per second), a rate far
above the neighbouring lines, and, when the song has a `#VOCALS` track, how much of the
note time the vocals are actually heard. The thresholds are on the Settings page
(section 12).

### 5.2 Anchor + stretch

For a section that is too fast or too slow: you pin where lines really start, and the
notes between two pins are stretched to fit.

- At the top, the **overview strip** shows the whole song as one block per line, coloured
  by health, with racing sections underlaid in red, the vocal activity below and the anchor
  flags. Clicking it jumps to the line under the pointer.
- Below it are the lines pane, the sheet (without the lyrics lane) and the side panel.
- To pin a line start: make the line current, play the song, and at the moment the line
  really starts press **A** (or **Pin line start here** in the toolbar). The anchor is set
  at the playhead. Pin the first line of the section and the first line after it.
- The side panel lists the anchors as cards with the old and the pinned time and the
  offset; the small button on a card removes it. While a racing section is selected with
  fewer than two anchors, a warning names the section and what to pin.
- **Note lengths**: **Keep** (default) keeps the note lengths and moves the starts;
  **Scale** stretches the lengths with the section. The panel shows the stretch factor and
  whether notes had to be shortened to avoid collisions.
- With **Preview** checked, dashed outlines show where the notes land after Apply; the
  solid notes are where they are now. **Apply stretch** changes the song; **Cancel** drops
  the pending anchors.

### 5.3 Block move/scale

For a block of lines that is shifted or uniformly too fast: select notes of the lines in the
editor first, then switch to **Block move/scale**; the block covers the lines of the
selection.

- The sheet shows the block as a selection band with a handle on each edge. Drag the band
  to move the block; drag an edge to scale it from the opposite edge. The snapping follows
  the toolbar's **Snap** toggle (Beat by default); holding Shift turns it off for a drag.
- The bar under the sheet shows the selection, its start, its old and new end and the
  scale factor; you can type a time or a factor there too.
- **Following lines**: **Stay** leaves the lines after the block where they are; **Move
  along** shifts them with the block's end.
- **Play selection** plays the block's old span. **Apply** changes the song.

### 5.4 Tap-along

For lines whose timing you want to tap in by ear. **T** (in the editor or on the repair
page) or the Tap-along mode button opens the tap-along page for the racing section around
the current line, else for the current line.

- The toolbar chooses what a tap pins: **Line starts** or **Syllables**, and the speed
  (0.5x, 0.75x, 1x, pitch kept; the page opens at the speed of the settings). Both can be
  changed until the first tap.
- Press **Space** to start: a pre-roll plays before the first line (2 s by default, see the
  settings), then press Space at the start of each highlighted syllable (or line). Holding
  Space marks the note length too. **Backspace** takes the last tap back.
- The lane at the bottom shows the current notes and your taps on a time axis.
- **Use taps** applies the taps as one undo step and returns to the repair page; **Stop**
  ends the playback.
- The tap latency (how late you press compared to what you hear) is subtracted from every
  tap. **Calibrate...** opens **Measure tap latency**: eight clicks play, press Space on
  each; **Use N ms** stores the median. The same dialog is on the Settings page.

### 5.5 Shift #GAP

For a song whose notes are all early or late by the same amount, typically a wrong `#GAP`:
you set the true time of the first note, and every line of the chosen range moves by the
distance between the old and the new first note.

- The overview strip shows the range as a band with a handle on each edge. Drag a handle to
  choose the lines that move; it snaps to whole lines. Under the strip, the readout names
  the line under the pointer with its time and lyrics, and while you drag it says which
  lines move and which stay. The range starts as the whole voice.
- To set the first note: play the song and press **A** (or **Set first note here**) when
  the range's first note is sung, or drag the **G** flag on the sheet onto the singing in
  the waveform. The first note of the range is the anchor, also when the range starts
  later in the song.
- The side panel shows the first note's old and new time, the distance and what Apply
  writes. The lines pane marks the range's first line with **G**, dims the lines outside
  the range and marks the first line after it with **stays**.
- What **Apply shift** changes:
  - The whole song of a song with one voice: only `#GAP`, by the exact distance (rounded to
    1 ms). The notes keep their beats.
  - A part of the song, or one voice of a duet: the notes of the range move by whole beats
    (the distance rounded to the nearest beat); `#GAP` stays.
  - Apply stays disabled when the moved lines would overlap a line that stays, or when a
    note would fall before beat 0. Songs in relative mode cannot be shifted.
- **Cancel** clears the first note's new time and keeps the range.

### 5.6 Export anchors for the Factory

**Export anchors.txt...** on the repair page (or **Export Anchors for the Factory...** in the
main menu) opens a dialog with the exact `anchors.txt` text before anything is written: the
lines whose timing you changed and the pinned anchors, with counts at the top. A warning
appears for every line the Factory could bind to a different place; **Leave it out** drops
that line. **Save to** is the song folder's `anchors.txt` by default; **Change...** picks
another file. Export asks before replacing an existing file; it stays disabled while the file
would hold no anchor line.

## 6. Saving and backups

**Save** (Ctrl+S) writes the song to its own file, **Save As...** (Ctrl+Shift+S) writes to
a file you pick and switches the editor to it. A save:

1. refuses read-only songs (they show the read-only banner instead),
2. checks the file on disk: if another program changed it since you opened it, the Song
   changed on disk dialog asks first (section 9),
3. on the first save of a session copies the file as it is to `<song>.txt.bak` (the banner
   note says so; the notification mentions the backup),
4. writes atomically: the file is written to a temporary name and renamed over the
   original, so a crash mid-save cannot destroy your song,
5. clears the unsaved-changes state.

A failed save shows the save error banner above the sheet with the exact reason (for
example `Could not save: no permission to write "song.txt". Your changes are still here.`)
and **Try again** and **Save as...** actions. The banner stays until a save succeeds;
nothing is lost. There is no auto-save: the unsaved-changes pill and the `*` in the title
tell you what is not written yet.

## 7. Read-only songs

A song opens read-only when its `#VERSION` has a major version the editor cannot write
back losslessly (anything above 1), or when writing it back would change bytes you did not
edit. Read-only songs show:

- the red error banner above the sheet ("can show and play it, but cannot change or save
  it"),
- `read-only` in the status bar, ` (read-only)` in the window title,
- disabled editing: Save, Save As, Undo/Redo, Repair timing and all editing keys.

You can still navigate, play and export anchors from a read-only song.

## 8. Audio states

The toolbar's play controls depend on the audio files in the song folder:

| State | Banner | Toolbar |
|---|---|---|
| Audio file present | none | Play, Play line, Loop, Track, Speed enabled |
| Song names an audio file that is not in the folder | warning: "The audio file `<name>` is not in the song folder..." with a Song properties action | playback disabled |
| Song names no audio file at all | warning: "This song names no audio file..." | playback disabled |
| Song has an instrumental track | none | Instrumental track selectable |

The Mix track is the `#AUDIO` header value, falling back to `#MP3`; Vocals and
Instrumental come from `#VOCALS` and `#INSTRUMENTAL`.

## 9. Dialogs and messages

### Save changes? (type Warning)

Shown before closing the window, opening another song, opening a recent song, dropping a
file, or reloading, when the song has unsaved changes:

> "Song Title" has 2 unsaved changes. If you continue without saving, they are lost.

Buttons: **Save** (saves and then continues; a failed save stops the action and keeps the
banner), **Discard** (continues without saving), **Cancel** (stays where you were).
Esc is Cancel.

### Song changed on disk (type Warning)

Shown when a save hits an external change or the window regains focus and the file differs
from the last known state:

> Another program changed "song.txt" after you opened it.
> Overwrite replaces those changes with yours. Reload discards your 2 unsaved changes and
> opens the file as it is now.

Buttons: **Overwrite** (saves your version and continues), **Reload** (drops your changes
and opens the file as it is now), **Cancel**. Without unsaved changes the second sentence
is shorter.

### Cannot open song (type Error)

> "song.txt" is not an UltraStar song: it has no #BPM header.
> "song.txt" could not be read: <reason>.

Button OK. The previously loaded song stays open.

### Passive notifications (4 s, 2 s for "Saved")

- `Saved` and, on the first save of a session, `Saved. Backup written to "song.txt.bak".`
- `Reloaded: the file changed on disk.` (after a silent reload on window focus)
- `Only UltraStar song files (.txt) can be opened.` (wrong drop)
- `Notes cannot move before the song start. Lower #GAP in Song properties first.` and the
  other refused-edit texts, such as `This tag needs a number such as 300 or 12.5; #BPM needs
  one above 0.` on the song properties page

## 10. Main menu

The toolbar's leftmost button opens the menu drawer:

| Item | Shortcut | Notes |
|---|---|---|
| New Song... | Ctrl+N | the New song page (section 15) |
| Open... | Ctrl+O | |
| Open Recent | | submenu with one entry per recent song plus Clear List |
| Save | Ctrl+S | enabled with unsaved changes on an editable song |
| Save As... | Ctrl+Shift+S | |
| Reload from Disk | | drops unsaved changes (asks first) and re-opens the file |
| Follow Playhead | | checkable; the sheet scrolls with the playhead during playback (section 4.4), remembered |
| End Song at Playhead | | writes `#END` at the playhead and removes the notes after it |
| Remove Song End | | drops `#END` |
| Song Properties | | the song properties page (section 4.6) |
| Repair Timing | Ctrl+R | |
| Export Anchors for the Factory... | | opens the export dialog over the current page; it writes `anchors.txt` in the Factory's format |
| Settings | Ctrl+, | the Settings page (section 12) |
| Keyboard Shortcuts | F1, Ctrl+? | every key binding and mouse gesture |
| About USDX Song Editor | | name, version, licence, repository |
| Quit | Ctrl+Q | |

## 11. Keyboard shortcuts

The full, always current list is in the app: press F1 or Ctrl+? (or choose **Keyboard
Shortcuts** in the main menu) to open the Keyboard Shortcuts page; Esc or its back button
returns to the editor. The editor's own shortcuts (menu shortcuts in section 10; Esc closes a
dialog, leaves a pushed page, ends Add note, stops playback, or clears the selection) work in
the editor and on the repair page; the other pages (tap-along, New song, Settings, Song
properties, About, Keyboard Shortcuts) keep their keys to themselves, so Space taps on the
tap-along page and does not play the song:

| Key | Action |
|---|---|
| Space | play / pause |
| Home / End | go to song start / song end |
| P | play line |
| Shift+P | play the selected notes (with the same padding as P); nothing without a selection |
| L | loop line on/off |
| V | next track (skips missing ones) |
| [ / ] | slower / faster (0.5, 0.75, 1.0) |
| Up / Down | previous / next line |
| Left / Right | previous / next note; left of the first note selects the whole line |
| N, G, F, R, Shift+R | normal, golden, freestyle (toggle), rap, rap golden |
| Ctrl+Left / Ctrl+Right | move selection by 1 beat; with Shift also everything after it |
| Ctrl+Up / Ctrl+Down | pitch +1 / -1; with Shift an octave |
| Alt+Left / Alt+Right | length -1 / +1 |
| S / M / Delete / Insert | split at playhead / merge with next / delete / insert after |
| B | phrase end before the selected note on/off |
| Enter / Ctrl+E | edit syllable / edit line text |
| Shift+A | autoplay each line reached (the same remembered setting as "Play each line you move to") |
| T | tap-along for the racing section, else the current line |
| A | on the repair page: pin the current line's start at the playhead (Anchor + stretch), set the first note at the playhead (Shift #GAP) |
| F1 / Ctrl+? | the Keyboard Shortcuts page |
| Ctrl+Z / Ctrl+Shift+Z | undo / redo |
| Ctrl+N | new song from an audio file (section 15) |

With the mouse: Shift+drag on empty sheet space draws a new note, Shift+click there adds a
4-beat note (section 4.4).

## 12. Settings

The Settings page (Ctrl+, or **Settings** in the main menu) has the sections Playback,
Tap-along, Timing health, New songs and Saving. The **Editor** button or Esc returns to the editor.
Everything applies and is saved at once; **Restore defaults** asks first and keeps the
recent songs and the window size. Defaults:

| Setting | Default |
|---|---|
| Track when a song opens | Vocals if present, else Mix |
| Time added before and after a played line | 0.3 s |
| Play each line you move to | off (the same value Shift+A switches) |
| Follow the playhead while playing | off (the same value as the main menu's Follow Playhead) |
| Tap latency | 35 ms (with a Calibrate... dialog) |
| Pre-roll before the first line | 2.0 s |
| Speed when tap-along starts | 0.5x |
| Suspicious above | 7.0 syllables per second |
| Racing above | 10.0 syllables per second |
| Suspicious when faster than neighbours by | 2.0 times |
| Suspicious when vocals are heard less than | 40 % of the note time |
| Racing when vocals are heard less than | 0 % of the note time (0 turns it off) |
| Vocals count as heard above the noise floor by | 12 dB |
| Warn when a lyrics line has more than | 12 syllables (4-40) |

What the values do:

- **Time added before and after a played line** pads P (play line), Shift+P and the autoplay.
- **Speed when tap-along starts** is the speed the tap-along page opens with; its toolbar
  still changes it for the session.
- The **Timing health** values decide the dots in the lines pane and the repair page at
  once.
- **Vocals count as heard above the noise floor by**: a larger value counts only louder
  singing as heard. A change recomputes the green vocal activity lane and the line health
  from the cached levels; nothing is decoded again.

## 13. The About page

"About USDX Song Editor" in the main menu pushes the About page with the application name,
version, the MIT licence and the repository URL. The **Editor** button (or Esc) returns.

## 14. Where the settings live

`~/.config/io.github.ueda_ichitaka.UsdxSongEditor/settings.toml`. It is read at start (a
missing or broken file gives the defaults with a warning in the log) and written on every
change. The recent songs list and the window size live there too.

## 15. Creating a new song

**New Song...** in the main menu (Ctrl+N), the **New** button of the toolbar, **New song...**
on the start screen, or an audio file dropped on the start screen opens the New song page.
With unsaved changes the Save changes? dialog asks first. The page leads through six steps;
the step bar on top shows where you are, and a step already done is a link back to it.
**Next** is enabled once the step has what it needs, **Back** and the links keep everything
you entered, and nothing is written to disk before **Create song**. **Cancel** (or Esc)
leaves the page; once you typed lyrics or tapped, the Discard the new song? dialog asks
first. The footer line shows the pitch detection running in the background.

### 15.1 Audio

Choose the **Song audio** (required) and, if you have them, a **Vocals track**, an
**Instrumental track**, a **Cover**, a **Background** and a **Video**. Each audio row shows
its format, length and rate under it. You can also drop files onto the page: a file goes to
the first empty row it fits (a name with "[Vocals]" or "[Instrumental]" goes to that row).
The files are copied into the new song folder at the end; the originals stay where they are.

The pitch of the vocals track (else of the song audio) is detected in the background from
here on; the notes get their pitch from it. Without a vocals track the pitches are less
reliable.

### 15.2 Song info

Artist and title come from the song audio's tags, else from its file name ("Artist -
Title"); the language from the tags when they name one. Fill in or correct #ARTIST, #TITLE,
#LANGUAGE, #YEAR, #GENRE and #CREATOR, and choose the **Songs folder**. The card below lists
the new folder "Artist - Title" and every file it will hold, marked "new" or "copied". A
folder that already exists, or two files that would get the same name, block Next.

### 15.3 Lyrics

Paste or type the lyrics, one sung line per text line (or **Load from file...**). Pasted text
is split into syllables with the hyphenation rules of the **Rules** language; `|` marks a
syllable break: type one to split, delete one to join. A `~` after a word holds its vowel on
one more note. **Split again** splits the whole text anew (it asks when you made your own
splits). The preview on the right shows the notes you will tap, line by line. A line with
more syllables than the settings allow (12 by default) gets a warning; it does not block
Next. Changing the lyrics after tapping keeps the taps up to the first changed syllable.

### 15.4 Timing

The tempo of the song audio is detected when the step opens. Check it: **Play with clicks**
plays 10 s from the first beat with a click on every beat. If the clicks are off, pick half
or double the tempo, type it (30.0 to 300.0), or press **Tap tempo** and press Space on
eight beats; the tapped tempo then becomes the middle button and the first beat moves to
your first press. The strip under it shows the waveform with a tick per beat.

**Note grid** decides how finely the tapped notes snap: Coarse, **Fine** (default) or Very
fine, each with the length of one beat. The text under it names the #BPM written. #GAP comes
from your first tap in the next step.

### 15.5 Tap

The tap-along of section 5.4 for the whole song. Press Space: the song plays from a short
pre-roll, then press Space at the start of each highlighted syllable and hold it for the note
length. Backspace takes the last tap back (also across a line start); **Stop** or Esc stops,
and Space goes on where you stopped. The taps stay when you go back or forward. **Speed**
(0.5x, 0.75x, 1x), **Track** (song audio, vocals, instrumental) and **Calibrate...** (the tap
latency) change whenever nothing plays. The lane at the bottom shows your taps around the
playhead; the footer counts them ("Taps 19 / 318"). The step is complete when every syllable
has its tap.

### 15.6 Create

The summary shows the song (lines, notes, the tapped span), #BPM and #GAP, how many notes got
their pitch from the detection and how many borrowed the pitch of the note before (no pitch
detected under them), and the new folder with the file sizes. While the pitch detection still
runs, Create song waits. **Create song** makes the folder, copies the files, writes the song
file (format 1.1.0, UTF-8) and opens it in the editor, saved and added to the recent songs.
While the song is written, the page stays: Back, Cancel and Esc are off, and closing the
window waits ("The song is being written."). If something fails, nothing is left on disk and
the reason shows at the top; your input stays.

### 15.7 Notes marked for review

In the editor, the notes that borrowed their pitch carry a dashed amber outline, their lines
an amber dot in the lines pane and a "2 notes to review" pill in the line header. The message
on top ("27 notes got the pitch of a neighbour...") has **Previous** and **Next marked note**
(they select the note and show its line; they stop at the first and the last mark) and
**Clear marks**. A mark goes away as soon as the note gets another pitch, by an edit or an
undo, and does not come back; the message goes with the last mark. The marks are never
written to the file and are gone when another song opens. The detected pitch line shows for
the new song so you can match the marked notes to it.

