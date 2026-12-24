# swarmit

A software factory: it takes a project from an idea to a running product, by putting agents,
commands and people on the steps of processes that each project defines.

You say what you want. An agent cuts it into packages, you approve them, and agents make
them side by side, each in its own copy of the repository. Every step ends on evidence, and
nothing that can't be undone happens without you.

## Try it

You need Rust 1.99, Node 22 or later, git, and [Claude Code](https://claude.com/claude-code)
signed in as you.

```console
$ (cd web && npm ci && npm run build)      # the interface, which the binary then carries
$ cargo install --path crates/swarmit-cli
$ swarmit map examples/tidelog examples/cairn examples/sprout
The map is at http://localhost:4600
```

`map` only shows. To manage projects and have the work done:

```console
$ swarmit work
Open http://localhost:4600/key/…
```

Open that address. **Start a project** writes its plans in a new folder or in a repository you
have, and **Open a folder** takes one that is there. Then say what you want in a package that
follows the process `idea`, put your own commands in the place of `make test`, and choose
**Start work**. swarmit remembers which projects are open.

**Processes** is where you shape how the work goes: choose a step to change it, move it or
take it out, and `+` to add one. **Settings** has the limits, and the files for the rest. A
change that would break the project is refused with the reason, and what you wrote by hand in
`factory.toml` keeps its order and its comments.

The page shows each step as it runs, and turns
orange where it waits for you: read the change, then approve it or send it back with a
reason. `Ctrl-C` ends the agents, and the next `swarmit work` goes on from there.

- **Map**: each package is a thread through its steps, joined to what it needs. The heavier
  shade marks the longest chain of work left.
- **Processes**: each process as a line, what its steps change in the world, and what the
  world sends back. Choose a target to see its own loop.
- **Replay**: the bar at the bottom shows the factory at any moment of its history.

Edit a file of an example while it is open: the page follows.

All three are invented: `tidelog` is an app with stores, payments and marketing, `cairn` a
database with long processes and gates, and `sprout` a small site with a release.

## Commands

| | |
|---|---|
| `init` | write a factory to start from |
| `check` | what is wrong with its files; ends with 0, 3 when a rule refuses them, 1 when they can't be read |
| `explain <package>` | where a package is, why, and what it waits for |
| `new <title>` | write a package |
| `signal <name> <title>` | something happened in the world: proposes the package it opens, for you to accept |
| `work` | manage projects from the browser, and do their work |
| `map` | only show |
| `land` | in a process: put the change on the base branch, as one commit |

`check` and `explain` take `--json`.

### `factory.toml`

An extract that shows every key. `swarmit init product` writes a whole one.

```toml
[project]
name = "My project"
repository = "../code"         # where the code is, when the plans are kept apart from it
base = "main"                  # where work starts and lands; the branch checked out, if not said
setup = "npm ci"               # prepares each fresh copy of the repository

[limits]
waiting = 3                    # start nothing new while this many packages wait for a person
workers = 2                    # steps that may run at once
attempts = 3                   # failures in a row before a person is asked

[agent.claude]
cli = "claude"                 # Claude Code; `model` and `effort` are optional
allow = ["Bash(npm test)"]     # what it may run: nobody is there to answer a prompt

[agent.other]
run = "my-agent --stdin"       # any program that reads its task and prints its answer

[default]                      # which process a package follows, by the paths it touches;
"*" = "feature"                # the most precise pattern wins
"billing/**" = "careful"

[process.feature]
steps = ["build", "check", "review", "approve", "land"]

[step.build]
does = "agent"                 # agent, command or human
role = "roles/build.md"        # an agent's instructions
agent = "claude"               # needed when there are several and none is named "default"
minutes = 60
gives = "change:written"       # the evidence that ends the step: always needed

[step.review]
does = "agent"
role = "roles/review.md"
changes = false                # it reads; anything it changes is thrown away
gives = "review:passed"
back = "build"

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
secrets = ["DEPLOY_KEY"]       # variables only the commands on this target are given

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

swarmit never edits this file. It adds what happens to `packages/<name>.jsonl` beside it, one
line at a time, and where the package stands is computed from that log and stored nowhere.
Commit both: they are the project's memory.
The log also keeps the process the package began, so you can change a process at any time: what
is in progress goes on with the old one, and new packages take the new one. `process` names a process, `paused` gives a reason
to stop, and `done` gives the time of work finished before anything kept a log.

A command gets `SWARMIT_PACKAGE`, `SWARMIT_TITLE`, `SWARMIT_BASE`, `SWARMIT_ROOT`, the
folder of `factory.toml`, and `SWARMIT_REPOSITORY`, the folder of the code. One that ends with code 75 asks for a person instead of failing.

With `repository`, plans can be private while the code is public. A process with `plans = true`
then works on the packages' own repository: that is how an agent cuts an idea into packages.

## What it guarantees, and what it does not

- A step that is `permanent` or spends `money` is started once. If it fails, or swarmit ends
  during it, a person says whether it happened.
- A `reversible` step that fails is undone with its `rollback`.
- What an agent changes outside its package's `touches` is thrown away.
- When the base moved, `land --check` tests the two together before anything lands.
- Agents run without your own connectors and permissions, and never get a target's secrets.
- Only a browser that opened the address with the key can act.

It is **not a sandbox**. Agents and commands run as you, on your machine, so a hostile one
could read your files. `budget` is shown to you and passed to nobody: the command itself must
respect it.

## Layout

| | |
|---|---|
| `crates/swarmit-core` | the format, its checks, and where each package stands |
| `crates/swarmit-runner` | what does the work: copies, agents, commands, landing |
| `crates/swarmit-server` | factories as JSON, a stream of changes, and the interface |
| `crates/swarmit-cli` | the `swarmit` command |
| `web` | the interface, in Svelte and TypeScript |
| `examples` | three factories |

The types in `web/src/lib/gen` are written by `cargo test`. To work on the interface, run
`cargo run -- map …` and `npm run dev` in `web/`.

## Licence

Copyright (C) 2026 Cédric Legendre. swarmit is free software under the
[GNU Affero General Public License, version 3](LICENSE): who offers a modified version over a
network must offer its source to the people who use it.

The files `swarmit init` writes into your project, those of `crates/swarmit-core/templates`,
are an exception: they are under [CC0](https://creativecommons.org/publicdomain/zero/1.0/),
so your project keeps its own licence.
