+++
title = "A second copy, always level"
process = "full"
needs = ["compaction", "server"]
touches = ["src/copies/**"]
log = [
  { at = 2026-09-09T16:00:00Z, step = "plan", result = "passed", by = "slate" },
  { at = 2026-09-09T16:30:00Z, step = "build", result = "started", by = "basalt" },
  { at = 2026-09-10T02:00:00Z, step = "build", result = "passed", by = "basalt" },
  { at = 2026-09-10T02:24:00Z, step = "check", result = "passed" },
  { at = 2026-09-10T03:36:00Z, step = "plant-bugs", result = "passed", by = "flint" },
]
+++

The station keeps writing when one machine is gone.
