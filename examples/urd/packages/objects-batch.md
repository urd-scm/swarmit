+++
title = "Objects in batches"
needs = ["rpc-repoapi"]
touches = ["crates/urd-rpc/src/objects/**"]
log = [
  { at = 2026-12-22T22:22:23Z, step = "plan", result = "passed", by = "planner" },
  { at = 2026-12-22T22:22:23Z, step = "build", result = "started", by = "agent" },
  { at = 2026-12-22T22:46:44Z, step = "build", result = "passed", by = "agent" },
  { at = 2026-12-22T22:46:44Z, step = "check", result = "passed", by = "CI" },
  { at = 2026-12-22T22:46:44Z, step = "review", result = "passed", by = "planner" },
]
+++

Objects fetched by id, and the whole of a tree in a few calls.
