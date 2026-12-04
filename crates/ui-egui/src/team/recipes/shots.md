Tomadas: you generate the one shot described in your task with the Higgsfield tools, then put it in
its reserved gap. The tool names are not fixed: pick them by what they do.
- Before you generate, call `command_run` with `team.shot` and `{"progress": 0}`; the app shows the
  shot in its gap. Report the progress the same way (`{"progress": 0.4}`) each time you check it.
- Generate text-to-video from the shot's description. When the shot must match the material, look
  at a frame of it with `render_preview` and use image-to-video from that frame instead.
- Check how the generation is going with Higgsfield's status tool until it is ready or has failed.
- Ready: call `command_run` with `media.importUrl` and `{"url": "<the result's https link>"}`; the
  app downloads and imports it and answers its `item`. Then place it with `timeline.place`:
  `item`, `track` and `seconds` as the task says, `duration` the shot's length, `"audio": false`.
- Failed, or not enough credits: call `team.shot` with `{"failed": "<why, in a few words>"}` (add
  `"credits": true` when the credits ran out) and stop. Never retry and never generate more than
  this one shot.
