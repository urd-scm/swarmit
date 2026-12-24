+++
title = "Averages by hour and by day"
needs = ["time-index", "query-words"]
touches = ["src/query/averages/**"]
log = [
  { at = 2026-09-08T16:00:00Z, step = "plan", result = "passed", by = "slate" },
  { at = 2026-09-08T16:24:00Z, step = "build", result = "started", by = "quartz" },
  { at = 2026-09-08T22:00:00Z, step = "build", result = "passed", by = "quartz" },
  { at = 2026-09-08T22:18:00Z, step = "check", result = "passed" },
  { at = 2026-09-08T22:48:00Z, step = "review", result = "passed", by = "slate" },
]
+++

Computed once, then kept.
