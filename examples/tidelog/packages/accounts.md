+++
title = "Accounts"
needs = ["journal"]
touches = ["server/accounts/**", "billing/customer/**"]
log = [
  { at = 2026-11-03T10:00:00Z, step = "tests", result = "passed", by = "birch" },
  { at = 2026-11-03T10:30:00Z, step = "build", result = "started", by = "atlas" },
  { at = 2026-11-03T16:00:00Z, step = "build", result = "passed", by = "atlas" },
  { at = 2026-11-03T16:20:00Z, step = "check", result = "passed" },
  { at = 2026-11-04T09:00:00Z, step = "review", result = "failed", by = "birch", note = "a link to sign in works twice" },
  { at = 2026-11-04T10:00:00Z, step = "build", result = "started", by = "atlas" },
  { at = 2026-11-04T12:00:00Z, step = "build", result = "passed", by = "atlas" },
  { at = 2026-11-04T12:20:00Z, step = "check", result = "failed", note = "the test of an old link" },
  { at = 2026-11-04T13:00:00Z, step = "build", result = "passed", by = "atlas" },
  { at = 2026-11-04T13:20:00Z, step = "check", result = "passed" },
  { at = 2026-11-04T14:00:00Z, step = "review", result = "passed", by = "birch" },
  { at = 2026-11-04T14:30:00Z, step = "test-purchase", result = "passed" },
  { at = 2026-11-05T09:00:00Z, step = "try", result = "passed", by = "Mara" },
]
+++

Sign in by email; the journal follows from phone to phone.
