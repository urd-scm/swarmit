+++
title = "The command, through a server"
needs = ["urdd-serve", "auth-tokens", "objects-batch"]
touches = ["crates/urd-cli/**"]
log = [
  { at = 2026-12-23T01:25:22Z, step = "plan", result = "passed", by = "planner" },
  { at = 2026-12-23T01:25:22Z, step = "build", result = "started", by = "agent" },
  { at = 2026-12-23T02:32:37Z, step = "build", result = "passed", by = "agent" },
  { at = 2026-12-23T02:32:37Z, step = "check", result = "passed", by = "CI" },
  { at = 2026-12-23T02:32:37Z, step = "review", result = "passed", by = "planner" },
]
+++

Publish, clone and sync, and every command on a remote repository.
