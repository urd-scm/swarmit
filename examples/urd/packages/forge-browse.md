+++
title = "The forge, read only"
needs = ["urdd-serve", "api-views"]
touches = ["../forge/**"]
log = [
  { at = 2026-12-22T19:53:30Z, step = "plan", result = "passed", by = "planner" },
  { at = 2026-12-22T19:53:30Z, step = "build", result = "started", by = "agent" },
  { at = 2026-12-22T20:04:45Z, step = "build", result = "passed", by = "agent" },
  { at = 2026-12-22T20:04:45Z, step = "check", result = "passed", by = "CI" },
  { at = 2026-12-22T20:04:45Z, step = "review", result = "passed", by = "planner" },
]
+++

Files, history, changesets with their diffs, refs and tags.
