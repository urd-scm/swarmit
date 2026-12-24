+++
title = "Workspaces on the server"
needs = ["cli-remote"]
touches = ["crates/urd-engine/**", "crates/urd-cli/**"]
log = [
  { at = 2026-12-23T08:59:57Z, step = "plan", result = "passed", by = "planner" },
  { at = 2026-12-23T08:59:57Z, step = "build", result = "started", by = "agent" },
  { at = 2026-12-23T12:36:45Z, step = "build", result = "passed", by = "agent" },
  { at = 2026-12-23T12:36:45Z, step = "check", result = "passed", by = "CI" },
  { at = 2026-12-23T12:36:45Z, step = "review", result = "passed", by = "planner" },
]
+++

Each with an owner, a base and a log of its versions; undo and restore.
