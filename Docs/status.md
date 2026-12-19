# USDX Song Editor - Feature status

Where the application stands, task by task. The work plan is `Plan/IMPLEMENTATION_PLAN.md`,
the task checklist `Plan/PROGRESS.md`; this page translates them into user-visible terms.

Version 0.9.6, development build (19 December 2026).

## In the current build

| Feature | Where |
|---|---|
| Open songs losslessly: encodings (UTF-8 with or without BOM, CP1252, CP1250), line endings, relative mode, duets, unknown headers and note types | Open, drag and drop, command line |
| Refusal of non-songs with exact messages (`no #BPM header`, `could not be read`) | open flow |
| Read-only handling for format versions above 1.x and files that would not round trip | editor |
| Lines pane: every line of all voices, global numbering, type chips, search filter, click to jump | editor |
| Line navigation with Up/Down and clamping | editor |
| Line header: time span, duration, note count, syllable rate, timing health pill, line type selector | editor |
| Status bar: BPM, GAP, format version, unsaved / read-only / audio missing pills | editor |
| Start screen with the 10 most recent songs, relative dates, `~` paths, missing-file handling | start screen |
| Undo and redo with descriptive labels | toolbar, Ctrl+Z / Ctrl+Shift+Z |
| Save, Save As, first-save `.bak` backup, atomic write, external-change detection | save flow |
| Save changes? and Song changed on disk guards on close, open, reload and drop | dialogs |
| Cannot open song error dialog with the exact texts | dialogs |
| Window size persistence, activation check with silent reload on window focus | window |
| Main menu drawer with Open Recent submenu, Clear List, shortcuts | menu |
| Settings persistence (recent songs, window size, the full 4.10 field set) | settings file |
| Settings page: track, line padding, autoplay, Follow Playhead, tap latency with Calibrate, pre-roll, tap-along start speed, timing health thresholds, noise-floor margin of the vocal activity; applied and saved at once, Restore defaults | menu, Ctrl+, |
| About page with version and licence | menu |
| Playback: Play, Play line (padding from the settings, 0.3 s by default), Loop of the current line, Track (Mix, Vocals, Instrumental, chosen per song from the settings), Speed (0.5x, 0.75x, 1x, pitch kept), playhead time and beat in the status bar | toolbar, Space / P / L / V / [ / ] |
| Dotted playhead across ruler, notes, lyrics and waveform; seek by pressing or dragging in the ruler or the waveform lanes; the current line follows the playback while the whole song plays; Follow Playhead scrolls the sheet with the playhead | mouse, main menu |
| Note sheet: every line of the song on pitch rows (current line opaque), ruler, lyrics lane, zoom, pan and scrollbar | editor |
| Note editing with mouse and keyboard: select, rubber band, drag, resize, split, merge, insert, delete, type keys, phrase ends, inspector, line type | editor |
| Song start / end: scroll limited to 0:00 .. audio or song end + 2 s, Go to song start / end (Home / End), End Song at Playhead in the main menu (#END at the playhead, notes after it deleted), shaded #END area with Remove song end; dashed drag guides down to the waveform | editor |
| Text editing: inline syllable field (double click, Enter) and the Edit line dialog with syllable chips and local split / merge (Ctrl+E) | editor |
| Waveform lane (selected track) and vocal activity lane (#VOCALS) under the note sheet, for the current line's time view; "Reading the waveform... N %", "No audio" and the no-vocals note; analysis in the background with an on-disk cache | editor |
| Timing health of every line (syllable rate, neighbour comparison, vocals heard during the notes): dots and reasons in the lines pane, pill in the line header | editor |
| Waveform combo: the waveform lane shows the playing track or a fixed one (for example the vocals while the mix plays), remembered | toolbar |
| Detected pitch over the notes: the waveform track's pitch (pyin, cached) as a line folded to the notes' octaves, faded by confidence; "Detecting the pitch... N %" badge; one toolbar switch, remembered, also on the repair sheet | toolbar |
| Song properties page (Kirigami Addons FormCard): Song, Timing and Media tags, one undo step per edit, #BPM with the keep-times question, #GAP set to the playhead, missing media files flagged, other tags kept; checks panel with the format check and the line health (click jumps to the line) and the On save facts | toolbar, main menu |
| Upgrade to format 1.1.0: #VERSION, #AUDIO from #MP3, #ENCODING and #RELATIVE removed (relative beats made absolute), UTF-8 without BOM, LF, the closing E; a dialog with the change list and the line diff, one undo step; the page's Upgrade section lists the pending changes | song properties page |
| New song from an audio file in six steps: audio and media files (probe line, drop to fill), song info from the tags with the new folder's file names, lyrics split by hyphenation rules with a syllable preview, tempo detection with clicks, Tap tempo and the note grid, the tap step over the whole song (speed, track, latency), and Create song (folder, copies, song file, opened in the editor); the pitch per note from the detected vocals, notes without one marked for review in the editor (dashed outline, lines pane dot, header pill, Previous / Next / Clear marks) | main menu, Ctrl+N, toolbar New, start screen |
| Repair timing page: overview strip, anchor + stretch with preview (A pins a line start), block move/scale with snapping, one undo step per Apply | Ctrl+R |
| Shift #GAP repair mode: the first note's true time moves the whole song (#GAP) or a range of lines chosen on the overview strip (whole beats) | repair page, A |
| Tap-along page (line starts or syllables, 0.5x to 1x, latency correction) and the Measure tap latency dialog | T, repair page |
| Export anchors for the USDX Song Factory with the exact file preview and binding checks | repair page, main menu |
| Keyboard Shortcuts page | F1, Ctrl+? |
| Offscreen self-test (`--self-test [SONG]`) that opens the song through the window's open guard, drives the dialogs, the recent menu and quit, and fails on any Qt warning | command line |
| Screenshot harness (`--screenshot`, `--demo-state`, debug builds) for the UI acceptance check | command line, `scripts/ui-shots.sh` |

The lossless file model underneath is complete and corpus-tested: 136 real songs from the
USDX Song Factory output round trip byte-identically.

## Not yet (later phases of the plan)

| Feature | Planned phase |
|---|---|
| Packaging (PKGBUILD), documentation polish | P8 |
| Stronger timing analysis: vocal pitch track, offset signal, missing and merged lines | P7-12 to P7-16 |
| Pinning an anchor by dragging a line onto the waveform (the anchor panel already names it) | open |
