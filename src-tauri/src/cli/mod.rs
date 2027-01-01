//! `macheim-cli`: the app's functions for scripts and AI agents. It runs the same services as
//! the app, takes the same lock, and shows every change before making it.
mod catalog;
mod context;
mod logs;
mod mods;
mod output;
mod play;
mod profiles;
mod settings;
pub(crate) mod skill;
mod undo;

use std::future::Future;
use std::pin::Pin;

use clap::{Args, Parser, Subcommand, ValueEnum};

use crate::error::AppResult;
use crate::models::profile::CatalogSource;
use context::Context;
use output::{Failure, Reply};

/// How packages are downloaded. Tests replace it.
pub type Download = fn(String) -> Pin<Box<dyn Future<Output = AppResult<Vec<u8>>> + Send>>;

#[derive(Parser)]
#[command(
    name = "macheim-cli",
    version,
    about = "Find, install and manage Valheim mods on a Mac. Uses the same profiles as the Macheim app.",
    after_help = "Commands that change something only show the change. Add --yes to make it, and `macheim-cli undo` to take it back.\nAI agents: run `macheim-cli skill` first."
)]
struct Cli {
    /// Print one JSON object instead of text
    #[arg(long, global = true)]
    json: bool,
    /// Make the change instead of only showing it
    #[arg(long, short = 'y', global = true)]
    yes: bool,
    /// Work on this profile instead of the active one
    #[arg(long, short = 'p', global = true, value_name = "NAME")]
    profile: Option<String>,
    /// Download the mod lists again (they are kept for 30 minutes)
    #[arg(long, global = true)]
    refresh: bool,
    /// How long to wait while the app or another macheim-cli is changing mods
    #[arg(long, global = true, value_name = "SECONDS", default_value_t = 10)]
    wait: u64,
    /// Print what happens inside to stderr
    #[arg(long, global = true)]
    verbose: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Show the game, the mod loader and the active profile
    Status,
    /// List the mods of a profile
    List,
    /// Search Thunderstore and Hexium
    Search(SearchArgs),
    /// Show one mod: versions, dependencies, readme, changelog
    Info(InfoArgs),
    /// Install mods with everything they need, or change the version of installed ones
    Install(InstallArgs),
    /// Update all mods, or only the named ones
    Update {
        mods: Vec<String>,
        /// Also switch to the other catalog for mods whose authors now publish only there
        #[arg(long)]
        moved: bool,
        /// Go on without needed mods that no catalog offers any more
        #[arg(long)]
        without_missing: bool,
    },
    /// Turn mods on
    Enable { #[arg(required = true)] mods: Vec<String> },
    /// Turn mods off without removing them
    Disable(ForceArgs),
    /// Remove mods
    Remove(ForceArgs),
    /// Keep mods at their version, so updates leave them out
    Keep {
        #[arg(required = true)]
        mods: Vec<String>,
        /// Let updates change them again
        #[arg(long)]
        off: bool,
    },
    /// List, create, switch, delete, export or import profiles
    #[command(subcommand)]
    Profile(ProfileCommand),
    /// Find, read and change the settings of mods
    #[command(subcommand)]
    Config(ConfigCommand),
    /// Show errors from the last time the game ran, and which mod they may come from
    Logs {
        /// Also show warnings
        #[arg(long)]
        warnings: bool,
    },
    /// Take back a change made with this tool (the newest one without an ID)
    Undo {
        id: Option<String>,
        /// Show the changes that can be taken back
        #[arg(long)]
        list: bool,
    },
    /// Start Valheim with the active profile, without Rosetta where that works. It starts at once, without --yes
    Play {
        /// Run the Intel build of the game through Rosetta, for mods that need it
        #[arg(long, conflicts_with = "vanilla")]
        rosetta: bool,
        /// Start the game without mods
        #[arg(long)]
        vanilla: bool,
    },
    /// Install the mod loader (BepInEx) into the game folder
    Setup {
        /// Install the newest BepInEx even if one is installed
        #[arg(long)]
        update: bool,
    },
    /// Print the instructions for AI agents, or install them as a skill
    Skill {
        /// Save them where the agent looks for skills
        #[arg(long, value_name = "AGENT")]
        install: Option<skill::Agent>,
    },
}

#[derive(Args)]
struct SearchArgs {
    #[arg(required = true)]
    words: Vec<String>,
    #[arg(long, value_enum)]
    source: Option<Source>,
    #[arg(long, value_enum, default_value_t = Sort::Relevance)]
    sort: Sort,
    /// Only mods with this category, for example "Modpacks"
    #[arg(long)]
    category: Option<String>,
    #[arg(long, default_value_t = 10)]
    limit: usize,
    /// Include mods their authors marked as deprecated
    #[arg(long)]
    deprecated: bool,
}

#[derive(Args)]
struct InfoArgs {
    /// Author-Name, a unique name, or a Thunderstore address
    r#mod: String,
    #[arg(long, value_enum)]
    source: Option<Source>,
    /// Show the page text the author wrote
    #[arg(long)]
    readme: bool,
    /// Show the author's list of changes
    #[arg(long)]
    changelog: bool,
    /// List every version
    #[arg(long)]
    versions: bool,
    /// Don't shorten the readme and the changelog
    #[arg(long)]
    full: bool,
}

#[derive(Args)]
struct InstallArgs {
    /// Author-Name, a unique name, or a Thunderstore address. Add @1.2.3 for a version.
    #[arg(required = true)]
    mods: Vec<String>,
    /// Which catalog to use when both have a mod (default: Thunderstore)
    #[arg(long, value_enum)]
    source: Option<Source>,
    /// Go on without needed mods that no catalog offers any more
    #[arg(long)]
    without_missing: bool,
}

impl Command {
    fn without_missing(&self) -> bool {
        matches!(self, Self::Install(InstallArgs { without_missing: true, .. }) | Self::Update { without_missing: true, .. })
    }
}

#[derive(Args)]
struct ForceArgs {
    #[arg(required = true)]
    mods: Vec<String>,
    /// Do it even if other mods need them
    #[arg(long)]
    force: bool,
}

#[derive(Subcommand)]
enum ProfileCommand {
    List,
    /// Create an empty profile, or a copy of another one
    Create {
        name: String,
        #[arg(long, value_name = "PROFILE")]
        copy_from: Option<String>,
    },
    /// Put this profile's mods in the game folder
    Switch { name: String },
    /// Move a profile to Macheim's deleted-profiles folder
    Delete { name: String },
    /// Save the mod list, versions and settings as a file for Macheim, r2modman or Gale
    Export {
        #[arg(required_unless_present = "code")]
        file: Option<std::path::PathBuf>,
        /// Upload it to Thunderstore instead and print a code. Anyone with the code can read it.
        #[arg(long, conflicts_with = "file")]
        code: bool,
        /// Settings to include: "safe" leaves out files that may hold a password or personal path
        #[arg(long, value_enum, default_value_t = profiles::SettingsChoice::Safe)]
        settings: profiles::SettingsChoice,
    },
    /// Create a new profile from a file or a profile code
    Import {
        /// A .r2z file or a code like 01234567-89ab-cdef-0123-456789abcdef
        source: String,
        #[arg(long)]
        name: Option<String>,
        /// Only the mods, not the settings in the file
        #[arg(long)]
        no_settings: bool,
    },
}

#[derive(Subcommand)]
enum ConfigCommand {
    /// List the settings files
    List,
    /// Search all settings by name or description
    Find {
        #[arg(required = true)]
        words: Vec<String>,
    },
    /// Show one settings file
    Show {
        file: String,
        #[arg(long)]
        section: Option<String>,
        /// Only settings that differ from the default
        #[arg(long)]
        changed: bool,
        /// Show passwords and keys instead of hiding them
        #[arg(long)]
        show_secrets: bool,
    },
    /// Change one setting in a .cfg file
    Set {
        file: String,
        key: String,
        value: String,
        /// Needed when the key is in more than one section
        #[arg(long)]
        section: Option<String>,
    },
    /// Replace or create a settings file (.json, .yml, .cfg, …) with the text of another file
    Write {
        file: String,
        /// The new text: a path, or - to read it from stdin
        #[arg(long)]
        from: String,
    },
}

#[derive(Clone, Copy, PartialEq, ValueEnum)]
enum Source {
    Thunderstore,
    Hexium,
}

impl From<Source> for CatalogSource {
    fn from(source: Source) -> Self {
        match source {
            Source::Thunderstore => Self::Thunderstore,
            Source::Hexium => Self::Hexium,
        }
    }
}

#[derive(Clone, Copy, PartialEq, ValueEnum)]
enum Sort {
    Relevance,
    Downloads,
    Rating,
    Updated,
}

/// Runs the tool and returns its exit code.
pub fn main() -> i32 {
    let runtime = match tokio::runtime::Runtime::new() {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("macheim-cli could not start: {error}");
            return 1;
        }
    };
    let (code, text) = runtime.block_on(run(std::env::args().collect(), |url| {
        Box::pin(async move {
            crate::services::thunderstore_client::download_mod_with_retry(&url).await
        })
    }));
    output::print(&text, code);
    code
}

/// Exit code and output: 0 done, 1 failed, 2 wrong arguments.
pub async fn run(args: Vec<String>, download: Download) -> (i32, String) {
    let json = args.iter().any(|arg| arg == "--json");
    let cli = match Cli::try_parse_from(&args) {
        Ok(cli) => cli,
        Err(error) if !error.use_stderr() => return (0, error.to_string()),
        Err(error) => {
            let failure = Failure::new("usage", error.to_string().trim().to_owned())
                .next("macheim-cli --help");
            return (2, failure.render(json));
        }
    };
    if cli.verbose {
        let _ = tracing_subscriber::fmt().with_writer(std::io::stderr).try_init();
    }
    let json = cli.json;
    let context = Context::new(&cli, args, download);
    match dispatch(cli.command, &context).await {
        Ok(reply) => (0, reply.map_next(|step| context.runnable(step)).render(json)),
        Err(mut failure) => {
            failure.next = failure.next.into_iter().map(|step| context.runnable(step)).collect();
            (1, failure.render(json))
        }
    }
}

async fn dispatch(command: Command, context: &Context) -> Result<Reply, Failure> {
    match command {
        Command::Status => play::status(context),
        Command::List => mods::list(context),
        Command::Search(args) => catalog::search(context, args).await,
        Command::Info(args) => catalog::info(context, args).await,
        Command::Install(args) => mods::install(context, &args.mods, args.source.map(Into::into)).await,
        Command::Update { mods, moved, .. } => mods::update(context, &mods, moved).await,
        Command::Enable { mods } => mods::toggle(context, &mods, true, false),
        Command::Disable(args) => mods::toggle(context, &args.mods, false, args.force),
        Command::Remove(args) => mods::remove(context, &args.mods, args.force),
        Command::Keep { mods, off } => mods::keep(context, &mods, !off),
        Command::Profile(command) => match command {
            ProfileCommand::List => profiles::list(context),
            ProfileCommand::Create { name, copy_from } => profiles::create(context, &name, copy_from.as_deref()),
            ProfileCommand::Switch { name } => profiles::switch(context, &name),
            ProfileCommand::Delete { name } => profiles::delete(context, &name),
            ProfileCommand::Export { file, settings, .. } => profiles::export(context, file.as_deref(), settings).await,
            ProfileCommand::Import { source, name, no_settings } => {
                profiles::import(context, &source, name.as_deref(), !no_settings).await
            }
        },
        Command::Config(command) => match command {
            ConfigCommand::List => settings::list(context),
            ConfigCommand::Find { words } => settings::find(context, &words.join(" ")),
            ConfigCommand::Show { file, section, changed, show_secrets } => {
                settings::show(context, &file, section.as_deref(), changed, show_secrets)
            }
            ConfigCommand::Set { file, key, value, section } => {
                settings::set(context, &file, section.as_deref(), &key, &value)
            }
            ConfigCommand::Write { file, from } => settings::write(context, &file, &from),
        },
        Command::Logs { warnings } => logs::show(context, warnings),
        Command::Undo { id, list } => {
            if list { undo::list() } else { undo::undo(context, id.as_deref()) }
        }
        Command::Play { rosetta, vanilla } => play::play(context, rosetta, vanilla),
        Command::Setup { update } => play::setup(context, update).await,
        Command::Skill { install } => skill::skill(context, install),
    }
}
