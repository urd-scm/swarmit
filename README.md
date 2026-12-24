# swarmit

A software factory: it takes a project from an idea to a running product, by putting agents,
commands and people on the steps of processes that each project defines.

This first version reads, checks, explains and draws. It starts no agent and changes nothing.

## Try it

You need Rust 1.99 and Node 22.

```console
$ (cd web && npm ci && npm run build)      # the interface, which the binary then carries
$ cargo run -- map examples/tidelog examples/urd examples/forge
The map is at http://localhost:4600
```

- **Map**: each package is a thread through its steps, joined to what it needs. The heavier
  shade marks the longest chain of work left.
- **Processes**: each process as a line, what its steps change in the world, and what the
  world sends back. Choose a target to see its own loop.
- **Replay**: the bar at the bottom shows the factory at any moment of its history.

Edit a file of an example while it is open: the page follows.

`tidelog` is an invented product with stores, payments and marketing. `urd` shows real work
and its real times. In `forge`, what follows the first two packages is a proposal.

## Your own project

```console
$ swarmit init software        # or quick, or product
$ swarmit check                # what is wrong with the files
$ swarmit explain first-change # where a package is, why, and what it waits for
$ swarmit map
```

`check` ends with 0 when all is well, 3 when a rule refuses the files and 1 when they can't be
read. `check` and `explain` take `--json`.

### `factory.toml`

```toml
[project]
name = "My project"

[limits]
waiting = 3                    # start nothing new while this many packages wait for a person

[default]                      # which process a package follows, by the paths it touches;
"*" = "feature"                # the most precise pattern wins
"billing/**" = "careful"

[process.feature]
steps = ["build", "check", "approve"]

[step.build]
does = "agent"                 # agent, command or human
role = "roles/build.md"        # an agent's instructions
gives = "change:written"       # the evidence that ends the step: always needed

[step.check]
does = "command"
run = "make test"
gives = "tests:pass"
back = "build"                 # where a failure returns; the step before, if not said

[step.deploy]
does = "command"
run = "make deploy"
needs = "change:approved"      # evidence it can't start without
gives = "site:healthy"
effect = "reversible"          # or permanent, or money (with a budget)
target = "site"
rollback = "make rollback"

[target.site]
about = "The site people use."

[signal.alert]                 # what comes back from the world, and the process it opens
from = "site"
opens = "incident"
```

A step that is `permanent` or spends `money` needs a person's step before it, or a reason in
`unattended`. A failure may not return to where such a step would be done again with nobody
asked.

### A package

A file in `packages/`, whose name is the package's:

```markdown
+++
title = "Sign in by email"
needs = ["accounts"]
touches = ["server/login/**"]
log = [
  { at = 2026-12-24T09:30:00Z, step = "build", result = "started", by = "atlas" },
]
+++

The plan.
```

`result` is `started`, `passed` or `failed`. Where the package stands is computed from this
log and stored nowhere. `process` names a process, `paused` gives a reason to stop, and `done`
gives the time of work finished before anything kept a log.

## Layout

| | |
|---|---|
| `crates/swarmit-core` | the format, its checks, and where each package stands |
| `crates/swarmit-server` | factories as JSON, a stream of changes, and the interface |
| `crates/swarmit-cli` | the `swarmit` command |
| `web` | the interface, in Svelte and TypeScript |
| `examples` | three factories |

The types in `web/src/lib/gen` are written by `cargo test`. To work on the interface, run
`cargo run -- map …` and `npm run dev` in `web/`.
