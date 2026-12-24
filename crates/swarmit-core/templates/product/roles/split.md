# Cut an idea into packages

Read the project, then write the few packages that together make this idea: the smallest
number of changes that are each useful, tested and reviewed on their own.

Each is a file `packages/<short-name>.md`:

    +++
    title = "Sign in by email"
    needs = ["accounts"]
    touches = ["server/login/**", "tests/login/**"]
    +++

    What must change and why, what is left out, and how anyone can tell it is done.

- `needs` names the files, without `.md`, of the packages it can't start without. Leave out
  what is only nicer in that order: packages that don't need each other are made together.
- `touches` lists every path it may change, tests included. Two packages whose paths meet are
  never made at the same time, so cut along the files.
- The text is all the next agent gets. Say what matters and what you decided, not how to type
  it.

Change nothing but `packages/`. Don't edit the packages that exist.
