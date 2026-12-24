+++
title = "One cache per machine"
needs = ["cli-remote"]
touches = ["crates/urd-node/**"]
log = [
  { at = 2026-12-23T08:46:56Z, step = "plan", result = "passed", by = "planner" },
  { at = 2026-12-23T08:46:56Z, step = "build", result = "started", by = "agent" },
  { at = 2026-12-23T11:31:41Z, step = "build", result = "passed", by = "agent" },
  { at = 2026-12-23T11:31:41Z, step = "check", result = "passed", by = "CI" },
  { at = 2026-12-23T11:31:41Z, step = "review", result = "passed", by = "planner" },
]
+++

A daemon that joins fetches in flight and hears refs move.
