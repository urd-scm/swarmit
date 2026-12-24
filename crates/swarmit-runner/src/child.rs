//! Running a program to its end, or to its time limit, with everything it started.

use rustix::process::{Pid, Signal, kill_process_group, test_kill_process_group};
use std::io::{BufRead as _, BufReader, Read, Write as _};
use std::os::unix::process::CommandExt as _;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

pub(crate) enum Ending {
    Code(i32),
    TooLong,
    Stopped,
}

/// A command line, as the person wrote it.
pub(crate) fn shell(line: &str) -> Command {
    let mut command = Command::new("sh");
    command.args(["-c", line]);
    command
}

/// Runs a command, giving each line it prints to `hear`. `mark` is a file that names the
/// process while it runs, so that a swarmit started later can find it.
pub(crate) fn run(
    mut command: Command,
    input: &str,
    limit: Duration,
    stop: &AtomicBool,
    mark: &Path,
    hear: &(dyn Fn(bool, &str) + Sync),
) -> Result<Ending, String> {
    let program = command.get_program().to_string_lossy().into_owned();
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        // Its own group, so that ending it ends all it started.
        .process_group(0)
        .spawn()
        .map_err(|e| format!("can't start {program}: {e}"))?;
    let pid = child.id();
    let _ = std::fs::write(mark, format!("{pid} {}", born(pid)));
    let (stdin, stdout, stderr) = (child.stdin.take(), child.stdout.take(), child.stderr.take());

    thread::scope(|scope| {
        scope.spawn(move || {
            // A program that doesn't read its task is free not to.
            stdin.map(|mut stdin| stdin.write_all(input.as_bytes()))
        });
        scope.spawn(|| listen(stdout, |line| hear(true, line)));
        scope.spawn(|| listen(stderr, |line| hear(false, line)));
        let start = Instant::now();
        let ending = loop {
            match child.try_wait() {
                Ok(Some(status)) => break Ok(Ending::Code(status.code().unwrap_or(-1))),
                Ok(None) => {}
                Err(e) => break Err(e.to_string()),
            }
            if stop.load(Ordering::Relaxed) {
                break Ok(Ending::Stopped);
            }
            if start.elapsed() > limit {
                break Ok(Ending::TooLong);
            }
            thread::sleep(Duration::from_millis(50));
        };
        // Also after a normal end: something left behind would hold the output open.
        end(pid);
        let _ = child.wait();
        ending
    })
}

fn listen(stream: Option<impl Read>, hear: impl Fn(&str)) {
    let Some(stream) = stream else { return };
    let mut stream = BufReader::new(stream);
    let mut line = Vec::new();
    while stream.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
        hear(String::from_utf8_lossy(&line).trim_end());
        line.clear();
    }
}

/// Ends a group of processes: asks, then insists.
fn end(pid: u32) {
    let Some(group) = i32::try_from(pid).ok().and_then(Pid::from_raw) else {
        return;
    };
    let _ = kill_process_group(group, Signal::TERM);
    for _ in 0..40 {
        if test_kill_process_group(group).is_err() {
            return;
        }
        thread::sleep(Duration::from_millis(50));
    }
    let _ = kill_process_group(group, Signal::KILL);
}

/// When a process began: with its number, it names one process and no later one.
fn born(pid: u32) -> String {
    let output = Command::new("ps")
        .args(["-o", "lstart=", "-p", &pid.to_string()])
        .env("LC_ALL", "C")
        .output();
    output.map_or_else(
        |_| String::new(),
        |o| String::from_utf8_lossy(&o.stdout).trim().to_owned(),
    )
}

/// Ends the process a mark names if a swarmit that is gone left it running. One that `keep`
/// protects is let finish. Says whether it was still there.
pub(crate) fn left_behind(mark: &Path, keep: bool) -> bool {
    let Ok(text) = std::fs::read_to_string(mark) else {
        return false;
    };
    let Some((pid, time)) = text.split_once(' ') else {
        return false;
    };
    let Ok(pid) = pid.parse::<u32>() else {
        return false;
    };
    let alive = !time.is_empty() && born(pid) == time;
    if alive && !keep {
        end(pid);
    }
    alive
}
