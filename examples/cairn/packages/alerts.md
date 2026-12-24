+++
title = "Tell when a sensor goes quiet"
needs = ["averages", "station-keys"]
touches = ["src/alerts/**"]
log = [
  { at = 2026-09-10T06:00:00Z, step = "plan", result = "passed", by = "slate" },
  { at = 2026-09-10T06:24:00Z, step = "build", result = "started", by = "quartz" },
]
+++

Quiet for three times its usual step.
