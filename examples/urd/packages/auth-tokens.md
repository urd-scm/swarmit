+++
title = "Tokens"
needs = ["rpc-repoapi", "urdd-serve"]
touches = ["crates/urd-auth/**"]
log = [
  { at = 2026-12-22T19:48:19Z, step = "plan", result = "passed", by = "planner" },
  { at = 2026-12-22T19:48:19Z, step = "build", result = "started", by = "agent" },
  { at = 2026-12-22T20:14:26Z, step = "build", result = "passed", by = "agent" },
  { at = 2026-12-22T20:14:26Z, step = "check", result = "passed", by = "CI" },
  { at = 2026-12-22T20:14:26Z, step = "review", result = "passed", by = "planner" },
]
+++

Signed tokens, narrowed by their holders, checked on every call.
