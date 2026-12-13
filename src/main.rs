mod audio;
mod commands;
mod config;
mod cores;
mod emulation;
mod game_session;
mod input;
mod paths;
mod renderer;
mod terminal;

use commands::run::RunConfig;
use renderer::RendererMode;
use std::path::PathBuf;
use usage::Cli;

#[derive(Cli)]
#[usage(
    bin = "asobou",
    about = "Play retro games directly in your terminal",
    version,
    disable_version_flag = true,
    disable_help_subcommand = true,
    unknown_flags = "error",
    args_override_self = false,
    after_help = "Examples:
  asobou 'Super Mario Bros.nes'                       Start a game
  asobou 'Streets of Rage 2.md' --renderer=ascii      Start a game and render as ASCII characters
  asobou 'Super Castlevania IV.zip' --core=snes9x     Run with an explicit core
  asobou 'Super Metroid.sfc' --state=~/backup.state   Load a save state at startup
  asobou 'Super Metroid.sfc' --resume                 Load the latest managed state at startup
  asobou core install genesis_plus_gx                 Install a libretro core
  asobou config set rewind.buffer_size_mb 64          Set a configuration value
  asobou state list 'Pokemon Emerald.gba' --core=mgba List saved states, filtered
  asobou brew flappybird.nes                          Download and play a homebrew game from https://retrobrews.github.io/"
)]
struct Args {
    #[usage(subcommand)]
    command: Option<Command>,

    #[usage(flatten)]
    launch: LaunchArgs,

    #[usage(
        short = 'v',
        long = "version",
        action = usage::ArgAction::Version,
        help = "Print version"
    )]
    version: bool,

    #[usage(help = "Path to a ROM file; the system is detected automatically")]
    rom: Option<PathBuf>,
}

struct Fps(u32);

impl std::str::FromStr for Fps {
    type Err = &'static str;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        value
            .parse::<u32>()
            .ok()
            .filter(|fps| config::FPS_RANGE.contains(fps))
            .map(Self)
            .ok_or("must be between 1 and 240")
    }
}

#[derive(usage::Args)]
struct LaunchArgs {
    #[usage(
        short = 'r',
        long = "renderer",
        value_enum,
        help = "Rendering backend; 'auto' uses kitty graphics when the terminal supports it"
    )]
    renderer: Option<RendererMode>,

    #[usage(
        short = 'c',
        long = "core",
        help = "Core name (auto-downloaded if not installed) or path to a libretro core (.dylib/.so/.dll)"
    )]
    core: Option<String>,

    #[usage(
        short = 'f',
        long = "fps",
        help = "Cap terminal redraws per second; does not change emulation speed"
    )]
    fps: Option<Fps>,

    #[usage(
        short = 'p',
        long = "primary-screen",
        default_missing = "true",
        require_equals = true,
        value_name = "BOOL",
        help = "Render in the main terminal buffer instead of the alternate screen, so the final frame stays visible after exit"
    )]
    primary_screen: Option<bool>,

    #[usage(
        short = 'm',
        long = "muted",
        default_missing = "true",
        require_equals = true,
        value_name = "BOOL",
        help = "Disable game audio"
    )]
    muted: Option<bool>,

    #[usage(
        short = 's',
        long = "state",
        value_name = "PATH",
        help = "Load a save state file when the game starts"
    )]
    state: Option<PathBuf>,

    #[usage(
        short = 'R',
        long,
        default_missing = "true",
        require_equals = true,
        value_name = "BOOL",
        conflicts = "--state",
        help = "Load the latest managed save state when the game starts"
    )]
    resume: Option<bool>,
}

#[derive(usage::Subcommands)]
enum Command {
    #[usage(
        help = "Manage configuration",
        alias = "cfg",
        after_help = "Examples:
  asobou config list                         List supported keys and effective values
  asobou config edit                         Open the config in $VISUAL or $EDITOR
  asobou config get rewind.enabled           Print the effective rewind setting
  asobou config set rewind.buffer_size_mb 64 Override the rewind buffer size
  asobou config set display.fps 30            Set the terminal refresh rate
  asobou config set audio.muted true         Disable game audio by default
  asobou config unset rewind.buffer_size_mb  Restore the default rewind buffer size"
    )]
    Config {
        #[usage(subcommand)]
        action: ConfigAction,
    },
    #[usage(
        help = "Manage libretro cores",
        alias = "c",
        after_help = "Examples:
  asobou core list                List installed cores
  asobou core install mgba        Install the mGBA core
  asobou core update              Update every installed core
  asobou core remove mgba         Remove the mGBA core"
    )]
    Core {
        #[usage(subcommand)]
        action: CoreAction,
    },
    #[usage(
        help = "Manage save states",
        alias = "s",
        after_help = "Examples:
  asobou state list                                      List every managed save state
  asobou state list 'Pokemon Emerald.gba'                Filter by ROM filename
  asobou state list 'Pokemon Emerald.gba' --core=mgba    Filter by ROM and core"
    )]
    State {
        #[usage(subcommand)]
        action: StateAction,
    },
    #[usage(help = "Download and play a Retrobrews homebrew game", alias = "b")]
    Brew(BrewArgs),
}

#[derive(usage::Args)]
#[usage(
    arg_required_else_help,
    after_help = "Downloads a supported Retrobrews homebrew ROM on first use and reuses it from the local cache thereafter.

Supported extensions: .gbc, .rom, .nes, .sms, .gba, .sfc, .d64, .tap. ROMs will be downloaded from corresponding Retrobrews repositories (https://github.com/retrobrews/nes-games for .nes, for example).

Examples:
  asobou brew flappybird.nes
  asobou brew pacrun.gba --renderer=ascii
  asobou brew blt.sfc --core=snes9x"
)]
struct BrewArgs {
    #[usage(help = "Homebrew ROM filename, including its extension")]
    game: String,
    #[usage(flatten)]
    launch: LaunchArgs,
}

#[derive(usage::Subcommands)]
enum ConfigAction {
    #[usage(
        help = "List supported configuration keys and effective values",
        alias = "l"
    )]
    List,
    #[usage(help = "Open the configuration file in an editor", alias = "e")]
    Edit,
    #[usage(help = "Print the effective value of a configuration key", alias = "g")]
    Get { key: String },
    #[usage(help = "Set a configuration override", alias = "s")]
    Set(ConfigSetArgs),
    #[usage(help = "Remove a configuration override", alias = "u")]
    Unset { key: String },
}

#[derive(usage::Args)]
#[usage(unknown_flags = "value")]
struct ConfigSetArgs {
    key: String,
    value: String,
}

#[derive(usage::Subcommands)]
enum CoreAction {
    #[usage(help = "List installed cores", alias = "l")]
    List,
    #[usage(help = "Install a core from buildbot.libretro.com", alias = "i")]
    Install { name: String },
    #[usage(
        help = "Update one core or all installed cores from buildbot.libretro.com",
        alias = "u"
    )]
    Update { name: Option<String> },
    #[usage(help = "Remove an installed core", alias = "rm")]
    Remove { name: String },
}

#[derive(usage::Subcommands)]
enum StateAction {
    #[usage(
        help = "List managed save states (filter by ROM and core)",
        alias = "l"
    )]
    List {
        #[usage(help = "Filter by the complete ROM filename")]
        rom: Option<String>,
        #[usage(short = 'c', long = "core", help = "Filter by core name")]
        core: Option<String>,
    },
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();

    match args.command {
        Some(Command::Config { action }) => {
            let result = match action {
                ConfigAction::List => commands::config::list(),
                ConfigAction::Edit => commands::config::edit(),
                ConfigAction::Get { key } => commands::config::get(&key),
                ConfigAction::Set(ConfigSetArgs { key, value }) => {
                    commands::config::set(&key, &value)
                }
                ConfigAction::Unset { key } => commands::config::unset(&key),
            };
            if let Err(error) = result {
                eprintln!("Error: {error}");
                std::process::exit(1);
            }
            return Ok(());
        }
        Some(Command::Core { action }) => {
            let settings = load_settings();
            let cores_dir = paths::cores_dir(settings.paths.data_dir.as_deref());
            match action {
                CoreAction::List => {
                    commands::core::list(&cores_dir);
                    return Ok(());
                }
                CoreAction::Install { name } => return commands::core::install(&name, &cores_dir),
                CoreAction::Update { name } => {
                    return commands::core::update(name.as_deref(), &cores_dir);
                }
                CoreAction::Remove { name } => return commands::core::remove(&name, &cores_dir),
            }
        }
        Some(Command::State { action }) => match action {
            StateAction::List { rom, core } => {
                let settings = load_settings();
                let states_dir = paths::states_dir(settings.paths.data_dir.as_deref());
                return commands::state::list(rom.as_deref(), core.as_deref(), &states_dir);
            }
        },
        Some(Command::Brew(BrewArgs { game, launch })) => {
            let settings = load_settings();
            let cache_dir = paths::brew_cache_dir(settings.paths.cache_dir.as_deref());
            let rom = commands::brew::download(&game, &cache_dir).map_err(std::io::Error::other)?;
            return commands::run::run(run_config(launch, rom, settings));
        }
        None => {}
    }

    let Some(rom) = args.rom else {
        if let Some(help) = Args::render_help(Args::command(), false) {
            print!("{help}");
        }
        return Ok(());
    };

    commands::run::run(run_config(args.launch, rom, load_settings()))
}

fn load_settings() -> config::Settings {
    match config::load_settings() {
        Ok(settings) => settings,
        Err(error) => {
            eprintln!("Error: {error}");
            std::process::exit(1);
        }
    }
}

fn run_config(launch: LaunchArgs, rom: PathBuf, settings: config::Settings) -> RunConfig {
    RunConfig {
        renderer: launch.renderer.unwrap_or(settings.display.renderer),
        core: launch.core,
        render_fps: launch.fps.map_or(settings.display.fps, |fps| fps.0),
        primary_screen: launch
            .primary_screen
            .unwrap_or(settings.display.primary_screen),
        muted: launch.muted.unwrap_or(settings.audio.muted),
        rom,
        cores_dir: paths::cores_dir(settings.paths.data_dir.as_deref()),
        states_dir: paths::states_dir(settings.paths.data_dir.as_deref()),
        input_bindings: settings.input_bindings,
        rewind: settings.rewind,
        status: settings.status,
        startup_state: launch.state,
        resume: launch.resume.unwrap_or(settings.state.resume),
        save_on_exit: settings.state.save_on_exit,
    }
}
