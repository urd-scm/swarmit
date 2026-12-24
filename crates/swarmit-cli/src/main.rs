//! The `swarmit` command.

use clap::{Parser, Subcommand};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{fs, io};
use swarmit_core::templates::TEMPLATES;
use swarmit_core::{Factory, Severity};
use swarmit_runner::{ASK, Draft, Landing, Runner};
use swarmit_server::Work;
use tokio::sync::broadcast;

/// A software factory whose processes each project defines.
#[derive(Parser)]
#[command(version)]
struct Arguments {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Write a factory to start from, in a folder.
    Init {
        /// quick, software or product.
        #[arg(default_value = "quick")]
        template: String,
        /// The project's folder.
        #[arg(long, default_value = ".")]
        folder: PathBuf,
    },
    /// Say what is wrong with a factory's files.
    Check {
        /// The project's folder.
        #[arg(default_value = ".")]
        folder: PathBuf,
        /// Answer with one JSON document.
        #[arg(long)]
        json: bool,
    },
    /// Say where a package is, why, and what it waits for.
    Explain {
        /// The package's name: its file's, without `.md`.
        package: String,
        /// The project's folder.
        #[arg(long, default_value = ".")]
        folder: PathBuf,
        /// Answer with one JSON document.
        #[arg(long)]
        json: bool,
    },
    /// Do the work of factories, and steer it from the browser.
    Work {
        /// The projects' folders.
        #[arg(default_value = ".")]
        folders: Vec<PathBuf>,
        /// The port of this machine to serve on.
        #[arg(long, default_value_t = 4600)]
        port: u16,
        /// Start working at once, without waiting for the button.
        #[arg(long)]
        start: bool,
    },
    /// Write a new package.
    New {
        /// Its title.
        title: String,
        /// Its plan.
        #[arg(long, default_value = "")]
        plan: String,
        /// A package it needs first. Can be given again.
        #[arg(long)]
        needs: Vec<String>,
        /// A path it may change. Can be given again.
        #[arg(long)]
        touches: Vec<String>,
        /// Its process; the project's rules choose, if not said.
        #[arg(long)]
        process: Option<String>,
        /// The project's folder.
        #[arg(long, default_value = ".")]
        folder: PathBuf,
    },
    /// Tell a factory that something happened in the world. It proposes the package.
    Signal {
        /// The signal's name in factory.toml.
        name: String,
        /// What happened, in a few words.
        title: String,
        /// Everything known about it.
        #[arg(long, default_value = "")]
        note: String,
        /// The project's folder.
        #[arg(long, default_value = ".")]
        folder: PathBuf,
    },
    /// In a process: put a package's change on the base branch, as one commit.
    Land {
        /// Run on the two together when the base moved since.
        #[arg(long)]
        check: Option<String>,
    },
    /// Show factories in the browser, live, and change nothing.
    Map {
        /// The projects' folders.
        #[arg(default_value = ".")]
        folders: Vec<PathBuf>,
        /// The port of this machine to serve on.
        #[arg(long, default_value_t = 4600)]
        port: u16,
    },
}

/// 0 done, 1 failed, 3 refused by the project's own rules.
fn main() -> ExitCode {
    let result = match Arguments::parse().command {
        Command::Init { template, folder } => init(&template, &folder),
        Command::Check { folder, json } => check(&folder, json),
        Command::Explain {
            package,
            folder,
            json,
        } => explain(&package, &folder, json),
        Command::Map { folders, port } => serve(folders, port, None),
        Command::Work {
            folders,
            port,
            start,
        } => serve(folders, port, Some(start)),
        Command::New {
            title,
            plan,
            needs,
            touches,
            process,
            folder,
        } => {
            let draft = Draft {
                title,
                body: plan,
                needs,
                touches,
                process,
            };
            swarmit_runner::create(&folder, &draft).map(|id| written(&folder, &id))
        }
        Command::Signal {
            name,
            title,
            note,
            folder,
        } => swarmit_runner::signal(&folder, &name, &title, &note).map(|id| written(&folder, &id)),
        Command::Land { check } => land(check.as_deref()),
    };
    result.unwrap_or_else(|message| {
        eprintln!("swarmit: {message}");
        ExitCode::FAILURE
    })
}

type Answer = Result<ExitCode, String>;

fn init(name: &str, folder: &Path) -> Answer {
    let template = TEMPLATES.iter().find(|t| t.name == name).ok_or_else(|| {
        TEMPLATES.iter().fold(
            format!("no template is named \"{name}\". There are:"),
            |mut text, t| {
                let _ = write!(text, "\n  {:<10}{}", t.name, t.about);
                text
            },
        )
    })?;
    // Look at every file before writing one: a project is never left half made.
    if let Some((path, _)) = template
        .files
        .iter()
        .find(|(path, _)| folder.join(path).exists())
    {
        return Err(format!(
            "{} already exists; nothing was written",
            folder.join(path).display()
        ));
    }
    for (path, text) in template.files {
        let path = folder.join(path);
        let write = || -> io::Result<()> {
            fs::create_dir_all(path.parent().unwrap_or(folder))?;
            fs::write(&path, text)
        };
        write().map_err(|e| format!("can't write {}: {e}", path.display()))?;
        println!("wrote {}", path.display());
    }
    println!("\nNext: put your own commands in factory.toml, then run `swarmit work`.");
    Ok(ExitCode::SUCCESS)
}

fn check(folder: &Path, json: bool) -> Answer {
    let factory = Factory::load(folder, None).map_err(|e| e.to_string())?;
    if json {
        print_json(&factory.problems)?;
    } else {
        for problem in &factory.problems {
            let severity = match problem.severity {
                Severity::Error => "error",
                Severity::Warning => "warning",
            };
            println!("{severity}: {}: {}", problem.about, problem.message);
        }
        if factory.problems.is_empty() {
            println!(
                "{}: {} processes and {} packages, nothing wrong",
                factory.name,
                factory.processes.len(),
                factory.packages.len()
            );
        }
    }
    Ok(if factory.is_broken() {
        ExitCode::from(3)
    } else {
        ExitCode::SUCCESS
    })
}

fn explain(id: &str, folder: &Path, json: bool) -> Answer {
    let factory = Factory::load(folder, None).map_err(|e| e.to_string())?;
    let Some(package) = factory.packages.iter().find(|p| p.id == id) else {
        let about = format!("package {id}");
        return Err(match factory.problems.iter().find(|p| p.about == about) {
            Some(problem) => format!("{about}: {}", problem.message),
            None => format!("no package is named \"{id}\" in {}", folder.display()),
        });
    };
    if json {
        print_json(package)?;
        return Ok(ExitCode::SUCCESS);
    }
    println!("{}\n", package.title);
    for line in &package.explain {
        println!("{line}");
    }
    if let Some(process) = factory.processes.iter().find(|p| p.id == package.process) {
        println!();
        for (index, step) in process.steps.iter().enumerate() {
            let mark = match index.cmp(&package.step) {
                std::cmp::Ordering::Less => "x",
                std::cmp::Ordering::Equal => ">",
                std::cmp::Ordering::Greater => " ",
            };
            println!(" {mark} {:<24}{}", step.title, step.gives.join(", "));
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn print_json(value: &impl serde::Serialize) -> Result<(), String> {
    println!(
        "{}",
        serde_json::to_string_pretty(value).map_err(|e| e.to_string())?
    );
    Ok(())
}

fn written(folder: &Path, id: &str) -> ExitCode {
    let path = Factory::packages_folder(folder).join(format!("{id}.md"));
    println!("wrote {}", path.display());
    ExitCode::SUCCESS
}

fn land(check: Option<&str>) -> Answer {
    let get = |name: &str| {
        std::env::var(name)
            .map_err(|_| "`swarmit land` is a step's command: `swarmit work` runs it")
    };
    let (root, package) = (get("SWARMIT_ROOT")?, get("SWARMIT_PACKAGE")?);
    let (base, title) = (get("SWARMIT_BASE")?, get("SWARMIT_TITLE")?);
    let repository = get("SWARMIT_REPOSITORY").unwrap_or_else(|_| root.clone());
    let landing = swarmit_runner::land(
        Path::new(&root),
        Path::new(&repository),
        Some(&base),
        &package,
        &title,
        check,
    );
    Ok(match landing? {
        Landing::Landed(commit) => {
            println!("On {base}, as {}", commit.get(..10).unwrap_or(&commit));
            ExitCode::SUCCESS
        }
        Landing::Nothing => {
            println!("Nothing to land: no file changed");
            ExitCode::SUCCESS
        }
        Landing::Refused(why) => {
            println!("{why}");
            ExitCode::FAILURE
        }
        Landing::Blocked(why) => {
            println!("{why}");
            u8::try_from(ASK).map_or(ExitCode::FAILURE, ExitCode::from)
        }
    })
}

/// Serves factories, and with `work` does their work too, at once if it says so.
fn serve(folders: Vec<PathBuf>, port: u16, work: Option<bool>) -> Answer {
    if let Some(folder) = folders.iter().find(|f| !f.join("factory.toml").is_file()) {
        return Err(format!(
            "{} has no factory.toml; `swarmit init` writes one",
            folder.display()
        ));
    }
    let runtime = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
    runtime.block_on(async {
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let listener = tokio::net::TcpListener::bind(address)
            .await
            .map_err(|e| format!("can't listen on port {port}: {e}; choose another with --port"))?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        let factories = swarmit_server::name_folders(folders);
        let (changes, _) = broadcast::channel(64);

        let mut runners = BTreeMap::new();
        let mut key = String::new();
        if work.is_some() {
            key = new_key().map_err(|e| format!("can't make a key: {e}"))?;
            for served in &factories {
                let (changes, id) = (changes.clone(), served.id.clone());
                let told = Box::new(move || {
                    // Nobody listening is no failure.
                    let _ = changes.send(id.clone());
                });
                let runner = Runner::open(&served.folder, told)?;
                runner.set_working(work == Some(true));
                runners.insert(served.id.clone(), runner);
            }
            println!("Open http://localhost:{port}/key/{key}");
            println!("The key in this address lets you act. Keep it to yourself.");
        } else {
            println!("The map is at http://localhost:{port}");
        }

        let closing: Vec<_> = runners.values().cloned().collect();
        let served = swarmit_server::serve(listener, factories, Work { runners, key }, changes);
        tokio::select! {
            end = served => end.map_err(|e| e.to_string())?,
            () = asked_to_end() => {}
        }
        if !closing.is_empty() {
            println!("Ending what runs. A step that can't be undone is let finish.");
            let close = move || closing.iter().for_each(|runner| runner.close());
            tokio::task::spawn_blocking(close)
                .await
                .map_err(|e| e.to_string())?;
        }
        Ok::<_, String>(())
    })?;
    Ok(ExitCode::SUCCESS)
}

async fn asked_to_end() {
    use tokio::signal::unix::{SignalKind, signal};
    let terminated = async {
        match signal(SignalKind::terminate()) {
            Ok(mut signal) => signal.recv().await,
            Err(_) => std::future::pending().await,
        }
    };
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        _ = terminated => {}
    }
}

fn new_key() -> io::Result<String> {
    let mut bytes = [0; 16];
    io::Read::read_exact(&mut fs::File::open("/dev/urandom")?, &mut bytes)?;
    Ok(bytes.iter().fold(String::new(), |mut key, byte| {
        let _ = write!(key, "{byte:02x}");
        key
    }))
}
