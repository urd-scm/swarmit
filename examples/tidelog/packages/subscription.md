+++
title = "A yearly subscription"
needs = ["accounts"]
touches = ["billing/plans/**"]
log = [
  { at = 2026-11-05T10:00:00Z, step = "tests", result = "passed", by = "birch" },
  { at = 2026-11-05T10:30:00Z, step = "build", result = "started", by = "atlas" },
  { at = 2026-11-05T17:00:00Z, step = "build", result = "passed", by = "atlas" },
  { at = 2026-11-05T17:20:00Z, step = "check", result = "passed" },
  { at = 2026-11-06T09:00:00Z, step = "review", result = "passed", by = "birch" },
  { at = 2026-11-06T09:30:00Z, step = "test-purchase", result = "failed", note = "a refund leaves the subscription on" },
  { at = 2026-11-06T10:00:00Z, step = "build", result = "started", by = "atlas" },
]
+++

Unlimited entries for 18 EUR a year, cancelled in two taps.
