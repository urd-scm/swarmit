//! What a project may not write: a process nobody could follow, or one that would act on
//! the world with nobody's word.

use crate::model::{Does, Effect, Factory, Problem, Process, Status, Step};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(crate) fn factory(
    factory: &mut Factory,
    steps: &BTreeMap<String, Step>,
    rules: &BTreeMap<String, String>,
    folder: &Path,
) {
    let mut problems = std::mem::take(&mut factory.problems);
    if factory.processes.is_empty() {
        problems.push(Problem::error(
            "project".into(),
            "defines no process: add one, or start from `swarmit init`",
        ));
    }
    let targets: BTreeSet<&str> = factory.targets.iter().map(|t| t.id.as_str()).collect();
    for step in steps.values() {
        for message in one_step(step, &targets, folder) {
            problems.push(Problem::error(format!("step {}", step.id), message));
        }
        if !factory
            .processes
            .iter()
            .any(|p| p.steps.iter().any(|s| s.id == step.id))
        {
            problems.push(Problem::warning(
                format!("step {}", step.id),
                "is in no process",
            ));
        }
    }
    for process in &factory.processes {
        for message in one_process(process) {
            problems.push(Problem::error(format!("process {}", process.id), message));
        }
    }
    for agent in &factory.agents {
        if agent.cli.is_some() == agent.run.is_some() {
            problems.push(Problem::error(
                format!("agent {}", agent.id),
                "needs either `cli`, a program swarmit knows, or `run`, a command",
            ));
        }
    }
    for step in steps.values().filter(|s| s.does == Does::Agent) {
        if factory.agent_of(step).is_none() {
            problems.push(Problem::error(
                format!("step {}", step.id),
                match &step.agent {
                    Some(name) => format!("is for \"{name}\", which has no [agent.{name}]"),
                    None => "doesn't say which agent does it, and none is named \"default\"".into(),
                },
            ));
        }
    }
    let known = |name: &str| factory.processes.iter().any(|p| p.id == name);
    for signal in &factory.signals {
        let about = format!("signal {}", signal.id);
        if !known(&signal.opens) {
            problems.push(Problem::error(
                about.clone(),
                format!(
                    "opens the process \"{}\", which does not exist",
                    signal.opens
                ),
            ));
        }
        if let Some(from) = signal
            .from
            .as_deref()
            .filter(|from| !targets.contains(from))
        {
            problems.push(Problem::error(
                about,
                format!("comes from \"{from}\", which has no [target.{from}]"),
            ));
        }
    }
    for (pattern, name) in rules {
        if !known(name) {
            problems.push(Problem::error(
                "default".into(),
                format!("sends \"{pattern}\" to the process \"{name}\", which does not exist"),
            ));
        }
    }
    factory.problems = problems;
}

/// Checks the packages that go on with a process as it was: what they have left to do must
/// still exist, and still ask a person where it must.
pub(crate) fn begun(factory: &mut Factory, steps: &BTreeMap<String, Step>) {
    let mut problems = Vec::new();
    for package in &factory.packages {
        let Some(process) = package.began.as_ref() else {
            continue;
        };
        let left = process.steps.iter().skip(package.step);
        let mut wrong: Vec<String> = left
            .filter(|step| !steps.contains_key(&step.id))
            .map(|step| {
                let id = &step.id;
                format!("began a process with the step \"{id}\", which has no [step.{id}] now")
            })
            .collect();
        if package.status != Status::Done && wrong.is_empty() {
            let process = one_process(process).into_iter();
            wrong = process
                .map(|w| format!("goes on with the process it began, which now {w}"))
                .collect();
        }
        for message in wrong {
            problems.push(Problem::error(format!("package {}", package.id), message));
        }
    }
    factory.problems.append(&mut problems);
}

fn one_step(step: &Step, targets: &BTreeSet<&str>, folder: &Path) -> Vec<String> {
    let mut wrong = Vec::new();
    if step.gives.is_empty() {
        wrong.push("ends on nothing: say what proves it, such as gives = \"tests:pass\"".into());
    }
    match (step.does, &step.role, &step.run) {
        (Does::Command, _, None) => wrong.push("is a command with no `run`".into()),
        (Does::Agent, None, _) => {
            wrong.push("is an agent's with no `role`, the file of its instructions".into());
        }
        _ => {}
    }
    if step.does != Does::Command && step.run.is_some() {
        wrong.push("has a `run`, which only a command does".into());
    }
    if step.does != Does::Agent && step.agent.is_some() {
        wrong.push("names an agent, and none does it".into());
    }
    if step.does == Does::Command && step.role.is_some() {
        wrong.push("has a `role`, which a command doesn't read".into());
    }
    if let Some(role) = step
        .role
        .as_deref()
        .filter(|role| !folder.join(role).is_file())
    {
        wrong.push(format!("has the role {role}, a file that does not exist"));
    }
    if let Some(target) = step.target.as_deref().filter(|t| !targets.contains(t)) {
        wrong.push(format!(
            "acts on \"{target}\", which has no [target.{target}]"
        ));
    }
    if step.effect != Effect::None && step.target.is_none() {
        wrong.push("changes something outside the repository: say where, with `target`".into());
    }
    if step.effect == Effect::Reversible && step.rollback.is_none() {
        wrong.push("is reversible: say how to undo it, with `rollback`".into());
    }
    if step.effect == Effect::Money && step.budget.is_none() {
        wrong.push("spends money: say how much at most, with `budget`".into());
    }
    wrong
}

fn one_process(process: &Process) -> Vec<String> {
    let mut wrong = Vec::new();
    if process.steps.is_empty() {
        wrong.push("has no step".into());
    }
    let mut proven: BTreeSet<&str> = BTreeSet::new();
    let mut approved = false;
    for (index, step) in process.steps.iter().enumerate() {
        for need in &step.needs {
            if !proven.contains(need.as_str()) {
                wrong.push(format!(
                    "reaches \"{}\", which needs {need}, and no step before gives it",
                    step.id
                ));
            }
        }
        if !process.steps[..=index].iter().any(|s| s.id == step.back) {
            wrong.push(format!(
                "sends a failed \"{}\" back to \"{}\", which is not before it",
                step.id, step.back
            ));
        }
        if let Some(repeated) = repeated(&process.steps[..index], &step.back) {
            wrong.push(format!(
                "sends a failed \"{}\" back to \"{}\", which would do \"{repeated}\" a second time \
                 with nobody asked: return to a person's step before it, or to \"{}\" itself",
                step.id, step.back, step.id
            ));
        }
        approved |= step.does == Does::Human;
        if step.is_final() && !approved && step.unattended.is_none() {
            wrong.push(format!(
                "reaches \"{}\", which can't be undone, with no person before it: add a step a \
                 person does, or say why none is needed with `unattended`",
                step.id
            ));
        }
        proven.extend(step.gives.iter().map(String::as_str));
    }
    wrong
}

/// The first step that can't be undone and that a return would do again with no person asked
/// on the way.
fn repeated<'a>(before: &'a [Step], back: &str) -> Option<&'a str> {
    let from = before.iter().position(|s| s.id == back)?;
    before[from..]
        .iter()
        .take_while(|s| s.does != Does::Human)
        .find(|s| s.is_final() && s.unattended.is_none())
        .map(|s| s.id.as_str())
}
