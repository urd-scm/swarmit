+++
title = "A small language for questions"
needs = ["records"]
touches = ["src/query/**"]
log = [
  { at = 2026-09-08T04:00:00Z, step = "plan", result = "passed", by = "slate" },
  { at = 2026-09-08T04:24:00Z, step = "build", result = "started", by = "flint" },
  { at = 2026-09-08T11:00:00Z, step = "build", result = "passed", by = "flint" },
  { at = 2026-09-08T11:18:00Z, step = "check", result = "failed", note = "an empty range never ends" },
  { at = 2026-09-08T11:30:00Z, step = "build", result = "started", by = "flint" },
  { at = 2026-09-08T13:12:00Z, step = "build", result = "passed", by = "flint" },
  { at = 2026-09-08T13:30:00Z, step = "check", result = "passed" },
  { at = 2026-09-08T14:00:00Z, step = "review", result = "passed", by = "slate" },
]
+++

Which sensor, between when and when, at what step.
