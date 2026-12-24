+++
title = "Tide times"
needs = []
touches = ["server/tides/**"]
log = [
  { at = 2026-11-02T09:30:00Z, step = "build", result = "started", by = "cedar" },
  { at = 2026-11-02T14:00:00Z, step = "build", result = "passed", by = "cedar" },
  { at = 2026-11-02T14:20:00Z, step = "check", result = "failed", note = "two harbours are an hour off in summer time" },
  { at = 2026-11-02T15:00:00Z, step = "build", result = "started", by = "cedar" },
  { at = 2026-11-02T17:00:00Z, step = "build", result = "passed", by = "cedar" },
  { at = 2026-11-02T17:20:00Z, step = "check", result = "passed" },
  { at = 2026-11-03T08:00:00Z, step = "review", result = "passed", by = "atlas" },
  { at = 2026-11-03T09:30:00Z, step = "try", result = "passed", by = "Mara" },
]
+++

High and low water for the harbours of the coast.
