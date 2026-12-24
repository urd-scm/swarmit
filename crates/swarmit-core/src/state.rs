//! Where each package stands. Nothing stores it: it is computed from the packages' logs, so
//! it can always be computed again, for now or for any moment before.

use crate::glob;
use crate::load::Read;
use crate::model::{Does, Factory, Outcome, Package, Problem, Process, Status};
use jiff::Timestamp;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn settle(factory: &mut Factory, read: Vec<Read>, moment: Option<Timestamp>) {
    let past = |at: &Timestamp| moment.is_none_or(|moment| *at <= moment);

    let mut moments = BTreeSet::new();
    let mut reasons = BTreeMap::new();
    let mut problems = Vec::new();
    let mut packages = Vec::new();
    for Read {
        mut package,
        paused,
        done,
        times,
    } in read
    {
        moments.extend(times.iter().copied().chain(done));
        package
            .log
            .truncate(times.iter().filter(|at| past(at)).count());
        if let Some(process) = factory.processes.iter().find(|p| p.id == package.process) {
            if let Some(reason) = replay(&mut package, process, factory.attempts, &mut problems) {
                reasons.insert(package.id.clone(), reason);
            }
            if done.as_ref().is_some_and(past) {
                package.step = process.steps.len();
                package.status = Status::Done;
            }
        }
        // A pause has no time of its own: it is only true of now.
        if let Some(reason) = paused.filter(|_| moment.is_none() && package.status != Status::Done)
        {
            package.status = Status::Paused;
            reasons.insert(package.id.clone(), reason);
        }
        packages.push(package);
    }
    factory.problems.append(&mut problems);
    factory.moments = moments.iter().map(ToString::to_string).collect();

    let order = needs(factory, &packages);
    hold(factory.waiting_limit, &mut packages);
    longest(&factory.processes, &mut packages, &order);
    for index in 0..packages.len() {
        packages[index].explain = explain(factory, &packages, index, &reasons);
    }
    factory.packages = packages;
}

/// Follows a package's log through its process. Gives why it is paused or stuck, if it is.
fn replay(
    package: &mut Package,
    process: &Process,
    attempts: u32,
    problems: &mut Vec<Problem>,
) -> Option<String> {
    let mut at = 0;
    let mut started = false;
    let mut failures = 0;
    let mut stuck: Option<String> = None;
    let mut paused: Option<String> = None;
    for entry in &package.log {
        // A pause is about the whole package, wherever it is.
        match entry.result {
            Outcome::Paused => {
                paused = Some(
                    entry
                        .note
                        .clone()
                        .unwrap_or_else(|| "a person asked".into()),
                );
                continue;
            }
            Outcome::Resumed => {
                paused = None;
                continue;
            }
            _ => {}
        }
        let Some(step) = process.steps.get(at).filter(|step| step.id == entry.step) else {
            let expected = process
                .steps
                .get(at)
                .map_or("done", |step| step.id.as_str());
            problems.push(Problem::error(
                format!("package {}", package.id),
                format!(
                    "its log at {} is about \"{}\", but it was at \"{expected}\" then",
                    entry.at, entry.step
                ),
            ));
            break;
        };
        started = entry.result == Outcome::Started;
        let was_stuck = stuck.take().is_some();
        match entry.result {
            Outcome::Started | Outcome::Paused | Outcome::Resumed => {}
            Outcome::Retried => failures = 0,
            Outcome::Stopped => {
                stuck = Some(
                    entry
                        .note
                        .clone()
                        .unwrap_or_else(|| "it was stopped".into()),
                );
            }
            Outcome::Passed => {
                at += 1;
                if step.does == Does::Human || was_stuck {
                    failures = 0;
                }
            }
            Outcome::Failed => {
                failures = if step.does == Does::Human {
                    0
                } else {
                    failures + 1
                };
                // Said of a step that is stuck, it is a person sending the work back.
                if was_stuck {
                    failures = 0;
                } else if step.is_final() {
                    // Going anywhere from here could do it a second time.
                    stuck = Some(format!(
                        "\"{}\" failed, and what it did can't be undone",
                        step.title
                    ));
                    continue;
                } else if failures >= attempts {
                    stuck = Some(format!("it failed {failures} times in a row"));
                }
                at = process
                    .steps
                    .iter()
                    .position(|s| s.id == step.back)
                    .unwrap_or(at);
            }
        }
    }
    package.step = at;
    package.status = match process.steps.get(at) {
        None => Status::Done,
        Some(step) if step.does == Does::Human => Status::Waiting,
        Some(_) if stuck.is_some() => Status::Stuck,
        Some(_) if started => Status::Running,
        Some(_) => Status::Ready,
    };
    // What is running goes on to the end of its step.
    if paused.is_some() && !matches!(package.status, Status::Done | Status::Running) {
        package.status = Status::Paused;
        return paused;
    }
    stuck
}

/// Whether work on it has begun: being paused or resumed is not work.
fn begun(package: &Package) -> bool {
    package.log.iter().any(|e| {
        matches!(
            e.result,
            Outcome::Started | Outcome::Passed | Outcome::Failed
        )
    })
}

/// Checks what packages need, and gives them in an order where each follows what it needs.
/// The packages of a circle are in no such order, and left out.
fn needs(factory: &mut Factory, packages: &[Package]) -> Vec<usize> {
    let index: BTreeMap<&str, usize> = packages
        .iter()
        .enumerate()
        .map(|(i, p)| (p.id.as_str(), i))
        .collect();
    let mut left: Vec<BTreeSet<usize>> = Vec::new();
    for package in packages {
        for need in package
            .needs
            .iter()
            .filter(|need| !index.contains_key(need.as_str()))
        {
            factory.problems.push(Problem::error(
                format!("package {}", package.id),
                format!("needs \"{need}\", and no package has that name"),
            ));
        }
        left.push(
            package
                .needs
                .iter()
                .filter_map(|n| index.get(n.as_str()).copied())
                .collect(),
        );
    }
    let mut order: Vec<usize> = Vec::new();
    while let Some(next) = (0..packages.len())
        .find(|i| !order.contains(i) && left[*i].iter().all(|need| order.contains(need)))
    {
        order.push(next);
    }
    // From any package left, following what is left of its needs must come back on itself.
    if let Some(start) = (0..packages.len()).find(|i| !order.contains(i)) {
        let mut path = vec![start];
        while let Some(next) = path
            .last()
            .and_then(|i| left[*i].iter().find(|need| !order.contains(need)))
        {
            if let Some(from) = path.iter().position(|i| i == next) {
                let mut names: Vec<&str> = path[from..]
                    .iter()
                    .map(|i| packages[*i].id.as_str())
                    .collect();
                names.push(&packages[*next].id);
                factory.problems.push(Problem::error(
                    format!("package {}", names[0]),
                    format!(
                        "can never start, its needs go in a circle: {}",
                        names.join(" needs ")
                    ),
                ));
                break;
            }
            path.push(*next);
        }
    }
    order
}

/// Says which packages can't go on. One whose needs aren't done waits for them, even if its
/// first steps, such as a plan, were taken ahead. One that has not begun also waits when its
/// paths meet those of one in progress, or when too much waits for a person already.
fn hold(limit: Option<u32>, packages: &mut [Package]) {
    let done: BTreeSet<String> = packages
        .iter()
        .filter(|p| p.status == Status::Done)
        .map(|p| p.id.clone())
        .collect();
    for package in packages.iter_mut() {
        // What someone is on already, or waits for a person's answer, is not taken back.
        let free =
            package.status == Status::Ready || package.status == Status::Waiting && !begun(package);
        if free {
            package.blockers = package
                .needs
                .iter()
                .filter(|n| !done.contains(*n))
                .cloned()
                .collect();
            if !package.blockers.is_empty() {
                package.status = Status::Blocked;
            }
        }
    }

    let going = |p: &&Package| begun(p) && !matches!(p.status, Status::Done | Status::Blocked);
    let in_progress: Vec<(String, Vec<String>)> = packages
        .iter()
        .filter(going)
        .map(|p| (p.id.clone(), p.touches.clone()))
        .collect();
    let waiting: Vec<String> = packages
        .iter()
        .filter(going)
        .filter(|p| matches!(p.status, Status::Waiting | Status::Stuck))
        .map(|p| p.id.clone())
        .collect();
    for package in packages {
        if package.status != Status::Ready || begun(package) {
            continue;
        }
        package.blockers = in_progress
            .iter()
            .filter(|(_, paths)| {
                paths
                    .iter()
                    .any(|a| package.touches.iter().any(|b| glob::overlap(a, b)))
            })
            .map(|(id, _)| id.clone())
            .collect();
        if package.blockers.is_empty() && limit.is_some_and(|limit| waiting.len() >= limit as usize)
        {
            package.blockers.clone_from(&waiting);
        }
        if !package.blockers.is_empty() {
            package.status = Status::Held;
        }
    }
}

/// Marks the chain with the most steps left: a day lost on it is a day lost on the whole.
fn longest(processes: &[Process], packages: &mut [Package], order: &[usize]) {
    let steps = |p: &Package| {
        processes
            .iter()
            .find(|x| x.id == p.process)
            .map_or(0, |x| x.steps.len() - p.step)
    };
    let mut chain: BTreeMap<usize, (usize, Option<usize>)> = BTreeMap::new();
    for &index in order.iter().rev() {
        let next = (0..packages.len())
            .filter(|i| packages[*i].needs.contains(&packages[index].id))
            .filter_map(|i| chain.get(&i).map(|(length, _)| (*length, i)))
            .filter(|(length, _)| *length > 0)
            .max_by_key(|(length, i)| (*length, std::cmp::Reverse(*i)));
        let length = steps(&packages[index]) + next.map_or(0, |(length, _)| length);
        chain.insert(index, (length, next.map(|(_, i)| i)));
    }
    let mut at = chain
        .iter()
        .filter(|(_, (length, _))| *length > 0)
        .max_by_key(|(i, (length, _))| (*length, std::cmp::Reverse(**i)))
        .map(|(i, _)| *i);
    while let Some(index) = at {
        packages[index].longest = packages[index].status != Status::Done;
        at = chain.get(&index).and_then(|(_, next)| *next);
    }
}

fn reason<'a>(reasons: &'a BTreeMap<String, String>, package: &Package) -> &'a str {
    reasons.get(&package.id).map_or("", |r| gist(r))
}

/// The first sentence of a note, without its full stop. The whole is in the history.
fn gist(note: &str) -> &str {
    let line = note.lines().next().unwrap_or_default();
    let sentence = line.split(". ").next().unwrap_or_default();
    sentence.trim_end_matches(['.', ':'])
}

fn explain(
    factory: &Factory,
    packages: &[Package],
    index: usize,
    reasons: &BTreeMap<String, String>,
) -> Vec<String> {
    let package = &packages[index];
    let Some(process) = factory.processes.iter().find(|p| p.id == package.process) else {
        return Vec::new();
    };
    let mut lines = vec![format!(
        "It follows the process \"{}\": {}.",
        process.id, package.process_reason
    )];
    let Some(step) = process.steps.get(package.step) else {
        lines.push("Every step passed.".into());
        return lines;
    };
    lines.push(format!(
        "It is at step {} of {}, \"{}\".",
        package.step + 1,
        process.steps.len(),
        step.title
    ));
    if let Some(failed) = package
        .log
        .iter()
        .rev()
        .find(|e| matches!(e.result, Outcome::Passed | Outcome::Failed))
        && failed.result == Outcome::Failed
    {
        let note = failed
            .note
            .as_ref()
            .map_or_else(String::new, |note| format!(": {}", gist(note)));
        lines.push(format!(
            "It came back there because \"{}\" failed{note}.",
            process
                .steps
                .iter()
                .find(|s| s.id == failed.step)
                .map_or(&failed.step, |s| &s.title)
        ));
    }
    let blockers = package.blockers.join(", ");
    lines.push(match package.status {
        Status::Done => return lines,
        Status::Running => {
            let by = package
                .log
                .last()
                .and_then(|e| e.by.as_deref())
                .unwrap_or("someone");
            format!("{by} is on it. It ends with {}.", step.gives.join(" and "))
        }
        Status::Ready => format!(
            "Nothing keeps it from starting. It ends with {}.",
            step.gives.join(" and ")
        ),
        Status::Waiting => format!(
            "It waits for a person, to give {}.",
            step.gives.join(" and ")
        ),
        Status::Blocked => format!("It can't go on before {blockers}."),
        Status::Held => {
            let meets = packages
                .iter()
                .filter(|p| package.blockers.contains(&p.id))
                .any(|p| {
                    p.touches
                        .iter()
                        .any(|a| package.touches.iter().any(|b| glob::overlap(a, b)))
                });
            if meets {
                format!("It could start, but changes the same files as {blockers}.")
            } else {
                format!("It could start, but enough waits for a person already: {blockers}.")
            }
        }
        Status::Stuck => format!("It needs you: {}.", reason(reasons, package)),
        Status::Paused => format!("It is paused: {}.", reason(reasons, package)),
    });
    if package.longest {
        lines.push(
            "It is on the longest chain of work left: a delay here delays everything.".into(),
        );
    }
    lines
}
