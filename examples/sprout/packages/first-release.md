+++
title = "Put it online"
process = "release"
needs = ["neighbours"]
touches = ["scripts/**"]
log = [
  { at = 2026-09-08T04:00:00Z, step = "pack", result = "passed" },
  { at = 2026-09-08T04:18:00Z, step = "rehearse", result = "failed", note = "the photos are missing on staging" },
  { at = 2026-09-08T04:24:00Z, step = "pack", result = "passed" },
  { at = 2026-09-08T04:48:00Z, step = "rehearse", result = "passed" },
  { at = 2026-09-08T10:00:00Z, step = "approve", result = "passed", by = "you" },
  { at = 2026-09-08T10:12:00Z, step = "deploy", result = "passed" },
]
+++

The first version, for one street.
