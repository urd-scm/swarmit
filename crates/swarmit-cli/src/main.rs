//! The `swarmit` command.

use clap::{Parser, Subcommand};
use std::fmt::Write as _;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{fs, io};
use swarmit_core::templates::TEMPLATES;
use swarmit_core::{Factory, Severity};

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
    /// Show factories in the browser, live.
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
        Command::Map { folders, port } => map(folders, port),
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
    println!("\nNext: put your own commands in factory.toml, then run `swarmit map`.");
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

fn map(folders: Vec<PathBuf>, port: u16) -> Answer {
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
        let address = listener.local_addr().map_err(|e| e.to_string())?;
        println!("The map is at http://localhost:{}", address.port());
        swarmit_server::serve(listener, swarmit_server::name_folders(folders))
            .await
            .map_err(|e| e.to_string())
    })?;
    Ok(ExitCode::SUCCESS)
}
