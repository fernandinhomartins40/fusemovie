- Tomadas: generates a missing shot and places it in a gap on V1 or V2. Ask for one only when the
  material has nothing that fits, and mark where it goes:
  {"papel": "Tomadas", "descricao": "...", "depende_de": [<the Montador task that leaves the gap>],
   "prompt_visual": "<what the shot shows>", "duracao_s": <seconds, at most 60>,
   "formato": "{format}", "onde": {"trilha": "V1", "tempo": <seconds from the start>}}
  The Montador leaves that gap empty.
