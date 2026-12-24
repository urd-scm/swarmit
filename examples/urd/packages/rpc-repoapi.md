+++
title = "A repository over the network"
needs = ["tree-cut"]
touches = ["crates/urd-proto/**", "crates/urd-rpc/**"]
log = [
  { at = 2026-12-22T15:34:25Z, step = "plan", result = "passed", by = "planner" },
  { at = 2026-12-22T15:34:25Z, step = "build", result = "started", by = "agent" },
  { at = 2026-12-22T16:10:39Z, step = "build", result = "passed", by = "agent" },
  { at = 2026-12-22T16:10:39Z, step = "check", result = "passed", by = "CI" },
  { at = 2026-12-22T16:10:39Z, step = "review", result = "passed", by = "planner" },
]
+++

The interface of a repository served over Connect and gRPC, and a client that is one.
