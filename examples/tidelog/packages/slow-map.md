+++
title = "The map is slow in the evening"
needs = ["tides"]
touches = ["server/tides/cache/**"]
process = "incident"
log = [
  { at = 2026-11-06T07:00:00Z, step = "find-cause", result = "passed", by = "cedar", note = "every harbour asked for its tides again" },
  { at = 2026-11-06T08:00:00Z, step = "fix", result = "started", by = "cedar" },
]
+++

Opened by the signal "down": the server took nine seconds.
