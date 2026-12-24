+++
title = "Trees cut small"
needs = []
touches = ["crates/urd-types/**"]
process = "fast"
log = [
  { at = 2026-12-22T05:42:25Z, step = "plan", result = "passed", by = "planner" },
  { at = 2026-12-22T05:42:25Z, step = "build", result = "started", by = "agent" },
  { at = 2026-12-22T06:26:01Z, step = "build", result = "passed", by = "agent" },
  { at = 2026-12-22T06:26:01Z, step = "check", result = "passed", by = "CI" },
  { at = 2026-12-22T06:26:01Z, step = "review", result = "passed", by = "planner" },
]
+++

Smaller nodes in stored trees, with a flat limit.
