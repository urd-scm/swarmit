+++
title = "A key for each station"
needs = ["server"]
touches = ["src/server/keys/**"]
log = [
  { at = 2026-09-09T10:00:00Z, step = "plan", result = "passed", by = "slate" },
  { at = 2026-09-09T10:24:00Z, step = "build", result = "started", by = "quartz" },
  { at = 2026-09-09T14:00:00Z, step = "build", result = "passed", by = "quartz" },
  { at = 2026-09-09T14:18:00Z, step = "check", result = "failed", note = "a revoked key still writes for a minute" },
  { at = 2026-09-09T14:30:00Z, step = "build", result = "started", by = "quartz" },
  { at = 2026-09-09T16:12:00Z, step = "build", result = "passed", by = "quartz" },
  { at = 2026-09-09T16:30:00Z, step = "check", result = "passed" },
  { at = 2026-09-09T17:00:00Z, step = "review", result = "passed", by = "slate" },
]
+++

A lost station is shut out without touching the others.
