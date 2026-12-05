---
name: fusemovie
description: How to edit video in Fusemovie, the video editor this assistant runs inside. Use it every time you read or change the project open in Fusemovie (timeline, clips, titles, captions, color, audio, export) or when the user asks for a whole video from their material, which the agent team (team.start) makes.
---

# Fusemovie

Fusemovie is a desktop video editor (timeline, Program monitor, effects, titles, captions, color,
audio mixing, export). You run inside it as the built-in assistant. The user watches the editor
while you work: every edit you make moves your own cursor on screen to the place it changed, with a
short balloon saying what you did.

## The tools (MCP server `fusemovie`)

| Tool | What it does |
| --- | --- |
| `command_list` | Every command: `id`, label, menu, shortcut, `params` doc, `enabled` now. `{"filter": "razor", "enabled_only": true}` narrows it. |
| `command_run` | Run one command: `{"id": "timeline.razor", "params": {"seconds": 3.5, "track": "V1"}}`. |
| `command_batch` | Several in order: `{"steps": [{"id": ..., "params": ...}], "stop_on_error": true}`. Each edit is its own undo step. |
| `doc_inspect` | The project tree and the active sequence, in one call. |
| `project_inspect` | Bins and items (ids, kinds, durations), the active sequence. |
| `sequence_inspect` | The active sequence: settings, tracks, clips (ids, start and duration in ticks and frames, effects), transitions, markers, playhead, selection. |
| `media_import` | Import files by absolute path. |
| `render_preview` | The sequence's frame at `seconds` as an image (optionally a `region` [x, y, w, h] to see details; with `item`, a media item's own frame). |

Time is in ticks: 254016000000 per second. Commands also accept `seconds`, `frame` or `timecode`.
Tracks are named "V1", "V2", "A1", "A2" (or by id); caption tracks are "C1". Every id (item, clip,
track, transition, caption, marker) comes from the inspect tools.

## How to work

1. Inspect first: `doc_inspect` (or `sequence_inspect`) for the ids, times and tracks you need.
2. Edit one step at a time with `command_run`; use `command_batch` only for steps that belong together.
3. Check the result: `render_preview` at the frames you changed, `sequence_inspect` for gaps and overlaps.
4. Every edit is undoable (`edit.undo`), so fix a wrong step instead of starting over.
5. When unsure of a command's parameters, read its `params` in `command_list` (filter by id).

## Commands by area (real ids; `?` = optional)

- **Placing and moving clips**: `timeline.place {"item": 12, "track": "V1", "audioTrack": "A1", "seconds": 0}` (or `"items": [..]` back to back; `"duration"`, `"sourceIn"`, `"insert": true`); `timeline.move {"moves": [{"clip": 40, "track": "V2", "time": {"seconds": 4}}]}`; `edit.duplicate`, `edit.copy`, `edit.paste`.
- **Deleting and ripple**: `timeline.delete {"clips": [40], "ripple": true}`; `edit.rippleDelete {"clips": [40]}`; `edit.clear`; `sequence.lift`, `sequence.extract` (In to Out).
- **Cutting (razor)**: `timeline.razor {"seconds": 3.5, "track": "V1"}` or `{"clip": 40, "time": ticks}`.
- **Trimming**: `timeline.trim {"clip": 40, "edge": "out", "mode": "ripple", "deltaFrames": -12}`; `timeline.roll {"left": 40, "right": 41, "deltaFrames": 6}`; `timeline.slip`, `timeline.slide {"clip": 40, "deltaFrames": 5}`; `timeline.rateStretch`.
- **Clips**: `clip.speedDuration {"clips": [40], "speed": 200}`; `clip.audioGain {"clips": [40], "mode": "set", "db": -6}`; `clip.fitToFrame`, `clip.fillFrame`; `clip.frameHold`; `clip.rename`; `clip.link`, `clip.group`, `clip.nest`; `clip.sceneEditDetection {"clips": [40]}`.
- **Tracks and sequences**: `sequence.addTracks {"video": 1, "audio": 1}`; `sequence.deleteTrack {"track": "V3"}`; `timeline.setTrack {"track": "A2", "muted": true, "volumeDb": -3}`; `sequence.settings {"width": 1080, "height": 1920}`; `file.newSequence {"name": "Reel", "width": 1080, "height": 1920, "fps": 30}`.
- **Transitions**: `sequence.applyVideoTransition {"clip": 40, "effect": "cross_dissolve", "frames": 15, "edge": "out"}`; `sequence.applyAudioTransition {"clip": 40, "effect": "constant_power"}`; `sequence.setTransition`, `sequence.removeTransition`. `effects.list {"kind": "VideoTransition"}` lists them.
- **Effects**: `effects.list {"kind": "Video", "detail": true}` for names and parameters; `effects.apply {"clips": [40], "effect": "Gaussian Blur"}`; `effects.setParam {"clip": 40, "effect": "motion", "param": "scale", "value": 120}` (with `"time"` to keyframe an animated parameter); `effects.addKeyframe`, `effects.remove`; masks with `masks.add`, `masks.set`, `masks.track`.
- **Color (Lumetri)**: `lumetri.presets` then `lumetri.applyPreset {"name": "...", "clips": [40]}`; `lumetri.applyMatch {"clip": 41, "referenceTime": ticks}` to match a reference shot; `lumetri.setLook {"clip": 40, "lut": "builtin:<id>"}`; `lumetri.setInputLut`; `lumetri.setSection {"clip": 40, "section": "basic", "on": true}`; LUTs with `lut.list`, `lut.import`.
- **Titles and graphics**: `graphics.newText {"text": "Summer sale", "track": 1, "seconds": 3, "time": ticks}` (track index 1 = V2); `graphics.set {"clip": 50, "layer": 0, "props": {"font": "Inter", "font_style": "Bold", "size": 120, "fill_color": "#ffcc00", "align": "center"}}`; `graphics.setText {"clip": 50, "layer": 0, "text": "..."}`; `graphics.newShape`, `graphics.moveLayers`, `graphics.list`; templates with `graphics.template.list` and `graphics.template.apply {"template": "...", "values": {...}}`.
- **Transcript and captions**: `transcript.generate {"items": [12], "language": "auto"}` (a background job); `transcript.inspect`, `transcript.search {"query": "..."}`; `transcript.removePauses {"minSeconds": 0.6}`, `transcript.removeFillers`; `transcript.createCaptions {"lines": 2, "maxChars": 32}`; `captions.add {"text": "...", "seconds": 2, "durationSeconds": 3}`, `captions.setText`, `captions.setStyle {"track": "C1", "size": 64}`, `captions.export {"path": "...srt"}`.
- **Markers and playhead**: `markers.add {"target": "program", "time": ticks, "name": "..."}`; `markers.markIn` / `markers.markOut {"seconds": 2, "target": "program"}`; `playhead.set {"seconds": 10}`.
- **Audio**: `essentialSound.setType {"clips": [40], "type": "dialogue"}`; `essentialSound.autoMatch {"clips": [40]}`; `essentialSound.generateDucking {"clips": [60]}` (music under speech); `essentialSound.set {"clips": [40], "key": "repair.noise.on", "value": true}`; narration with `tts.voices` and `tts.create {"text": "...", "track": "A3"}`.
- **Import and media**: `media_import` (or `file.import {"paths": ["C:/clips/a.mp4"]}`); `file.newColorMatte`, `file.newAdjustmentLayer`; `file.save`.
- **Export**: `export.presets.list`; `file.exportMedia {"path": "C:/out/reel.mp4", "format": "h264"}` or `export.quick {"preset": "...", "path": "..."}` (long: reports progress); `file.exportFrame {"path": "C:/out/frame.png"}`.
- **Undo**: `edit.undo`, `edit.redo`.

## The agent team (`team.start`)

For a whole video made from the user's material and a briefing, do not edit it step by step
yourself: start the team, which works in parallel on the open sequence while the user watches each
agent's cursor. Run it with `command_run`:

```json
{"id": "team.start", "params": {"briefing": "A 30 s reel of the beach trip, upbeat", "recipe": "talking_reel", "duration": 30, "format": "9:16"}}
```

- `briefing` (required, text): what the video should be.
- `recipe`: `talking_reel` (default), `product_ad` or `tutorial`.
- `duration`: seconds, 1 to 600 (default 30).
- `format`: `9:16`, `1:1` or `16:9` (default: the sequence's shape).

Before starting, the clips must be in the project and the sequence to fill must be the active one
(import with `media_import` and create or open the sequence first). It answers `{"ok": true}` or an
error that says why nothing started (for example, the team is already working). `team.start` is not
in `command_list`. While the team works, the editor is locked: don't edit; tell the user the team
is working and that they can follow it in the team column.

The roles, each on its own tracks:
- **Director**: reads the material and the briefing and plans the tasks. Does not edit.
- **Editor (Montador)**: the cut on V1 and A1.
- **Graphics (Grafismo)**: titles on V2 and above, and the captions.
- **Sound (Som)**: music and effects on A2 and above, ducking under speech.
- **Color (Cor)**: matches the shots on V1 with Lumetri.
- **Shots (Tomadas)**: generates missing shots with Higgsfield. Only the team does this, only with
  Claude and a connected Higgsfield account, and only after the user confirms each shot on screen
  (credits are spent). Never call Higgsfield yourself.
- **Reviewer**: checks the result against the briefing and sends fixes back to the owners.

## Recipes (when you edit yourself)

**Talking reel** (a person to camera, vertical):
1. `file.newSequence {"name": "Reel", "width": 1080, "height": 1920, "fps": 30}`, then `timeline.place` the takes on V1/A1.
2. `transcript.generate`, then `transcript.removePauses {"minSeconds": 0.5}` and `transcript.removeFillers`.
3. `transcript.createCaptions {"lines": 2, "maxChars": 32}`; one title on V2 with `graphics.newText`.
4. Music on A2 with `timeline.place`, `essentialSound.setType` (`music`) and `essentialSound.generateDucking`.
5. `render_preview` at the start, a cut and the end.

**Product ad** (15 to 30 s):
1. A fast cut of the best moments on V1 (`timeline.place` with `duration`, `timeline.razor`, `timeline.trim`); photos 1 to 2 s each.
2. Texts on V2 (`graphics.newText`, `graphics.set`): product, benefit or price, and a final call to action.
3. Music on A2 from start to end; cuts on the beat where possible.
4. One punchy look: `lumetri.applyPreset` on every clip, or `lumetri.applyMatch` against the best shot.

**Tutorial / before and after**:
1. One clip per step on V1, in order, trimmed to the action; the before first, then the after.
2. Numbered step titles on V2 (`graphics.newText {"text": "1. ..."}`), zooms with `effects.setParam` on `motion` `scale`.
3. Calm music on A2, lowered under any speech.

## Limits

- Edit the project only with the `fusemovie` tools: never with a shell, files or screen control.
- Never invent ids: read them with `doc_inspect` / `sequence_inspect` / `project_inspect`.
- If media is missing (no clips imported, no music), ask the user for it instead of guessing.
- Images or files the user attaches are references; import them only when asked.
- Answer in the user's language, briefly; say what you changed and where.
