mod archive;
mod bundler;
mod dependencies;
mod executable;
mod http;
#[path = "launcher/launch.rs"]
mod launch;
mod node_downloader;
mod node_version_manager;
mod platform;
mod project;

use anyhow::Context;
use clap::{Args, Parser, Subcommand};
use indicatif::MultiProgress;
use indicatif_log_bridge::LogWrapper;
use launch::StartDirectory;
use std::io::Write;
use std::path::PathBuf;

const INSTRUCTIONS: &str = include_str!("instructions.md");

const HELP_FOOTER: &str = "\
Examples:
  banderole bundle .                              Bundle the project in this directory
  banderole bundle . --output out/my-app          Choose the path of the executable
  banderole bundle . --entry dist/server.js       Choose the file that starts the app
  banderole bundle . --include templates          Pack a directory that is not in dist
  banderole bundle . --keep-cwd                   Bundle a command that reads files of its user

For agents:
  Run `banderole instructions` first. It prints how to bundle a project, what goes into the
  executable, the --json output and how to fix each error. No command asks a question.

https://github.com/zhom/banderole";

#[derive(Parser)]
#[command(name = "banderole")]
#[command(about = "Make one executable from a Node.js project")]
#[command(version)]
#[command(
    long_about = "Make one executable from a Node.js project. It contains the app, its installed \
                  dependencies and Node.js, so the people who run it do not need Node.js."
)]
#[command(after_help = HELP_FOOTER)]
struct Cli {
    /// Print what banderole does
    #[arg(short, long, global = true)]
    verbose: bool,
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Make an executable from a Node.js project
    #[command(after_help = "For agents: run `banderole instructions` first.")]
    Bundle(BundleArgs),
    /// Print the guide for coding agents
    Instructions,
}

#[derive(Args)]
struct BundleArgs {
    /// The directory that contains package.json
    path: PathBuf,
    /// The path of the executable. On Windows, .exe is added if there is no extension
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// The name of the executable, in the current directory [default: the name in package.json,
    /// without its scope]
    #[arg(short, long)]
    name: Option<String>,
    /// The file that starts the app, relative to the project [default: "main" or "bin" in
    /// package.json, then index.js]
    #[arg(short, long, value_name = "FILE")]
    entry: Option<PathBuf>,
    /// Pack this file or directory too, when the start file is in a build directory such as dist.
    /// Relative to the project. Can be used more than once
    #[arg(short, long, value_name = "PATH")]
    include: Vec<PathBuf>,
    /// Start the app in the current directory of its user. Without this, the app starts in the
    /// directory with its own unpacked files
    #[arg(long)]
    keep_cwd: bool,
    /// Print one line of JSON on success, with the path of the executable
    #[arg(long)]
    json: bool,
    /// Do not compress. Faster, for tests
    #[arg(long)]
    no_compression: bool,
    /// Get the list of Node.js versions again
    #[arg(long)]
    ignore_cached_versions: bool,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Logs go through the progress bars, so that the two do not overwrite each other.
    let multi_progress = MultiProgress::new();
    let cli = Cli::parse();

    let default_level = if cli.verbose { "debug" } else { "warn" };
    let logger =
        env_logger::Builder::from_env(env_logger::Env::default().default_filter_or(default_level))
            .build();
    let level = logger.filter();
    LogWrapper::new(multi_progress.clone(), logger).try_init()?;
    log::set_max_level(level);

    match cli.command {
        Commands::Bundle(args) => bundle(args, &multi_progress).await,
        Commands::Instructions => std::io::stdout()
            .write_all(INSTRUCTIONS.as_bytes())
            .context("Failed to print the instructions"),
    }
}

async fn bundle(args: BundleArgs, multi_progress: &MultiProgress) -> anyhow::Result<()> {
    let bundle = bundler::bundle(
        bundler::Options {
            project: args.path,
            output: args.output,
            name: args.name,
            entry: args.entry,
            include: args.include,
            start_directory: if args.keep_cwd {
                StartDirectory::Caller
            } else {
                StartDirectory::App
            },
            compress: !args.no_compression,
            ignore_cached_versions: args.ignore_cached_versions,
            verbose: !args.json,
        },
        multi_progress,
    )
    .await?;

    if args.json {
        let json = serde_json::to_string(&bundle).context("Failed to write the result")?;
        println!("{json}");
    } else {
        for warning in &bundle.warnings {
            eprintln!("Warning: {warning}");
        }
    }
    Ok(())
}
