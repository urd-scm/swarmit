+++
title = "Readings as bytes"
needs = []
touches = ["src/format/records/**"]
log = [
  { at = 2026-09-07T08:00:00Z, step = "plan", result = "passed", by = "slate" },
  { at = 2026-09-07T08:30:00Z, step = "build", result = "started", by = "basalt" },
  { at = 2026-09-07T14:00:00Z, step = "build", result = "passed", by = "basalt" },
  { at = 2026-09-07T14:24:00Z, step = "check", result = "passed" },
  { at = 2026-09-07T15:30:00Z, step = "plant-bugs", result = "failed", by = "flint", note = "a flipped checksum went unseen" },
  { at = 2026-09-07T15:42:00Z, step = "build", result = "started", by = "basalt" },
  { at = 2026-09-07T17:36:00Z, step = "build", result = "passed", by = "basalt" },
  { at = 2026-09-07T18:00:00Z, step = "check", result = "passed" },
  { at = 2026-09-07T19:12:00Z, step = "plant-bugs", result = "passed", by = "flint" },
  { at = 2026-09-07T20:12:00Z, step = "three-systems", result = "passed" },
  { at = 2026-09-07T20:48:00Z, step = "review", result = "passed", by = "slate" },
]
+++

One layout for every sensor, with a checksum.
