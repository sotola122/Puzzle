//! Command-line arguments.

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};

#[derive(Debug, Parser)]
#[command(
    name = "puzzle",
    version,
    about = "Builds Markdown workspaces into technical documents",
    override_usage = "puzzle [OPTIONS] <COMMAND>\n       puzzle --skill [TOPIC]",
    arg_required_else_help = true
)]
pub struct Cli {
    /// Run as if started in this directory
    #[arg(long, global = true, value_name = "DIR")]
    pub cwd: Option<PathBuf>,

    /// When to colour diagnostics
    #[arg(long, global = true, value_enum, default_value_t = ColorArg::Auto, value_name = "WHEN")]
    pub color: ColorArg,

    /// Print progress for each target (repeat for more)
    #[arg(short, long, global = true, action = clap::ArgAction::Count)]
    pub verbose: u8,

    /// Print errors only
    #[arg(short, long, global = true)]
    pub quiet: bool,

    /// Print the skill for coding agents, or one reference page of it
    #[arg(long, value_name = "TOPIC", value_parser = crate::skill::topic_parser())]
    #[allow(
        clippy::option_option,
        reason = "clap's shape for a flag whose value is optional: absent, bare, or given"
    )]
    pub skill: Option<Option<String>>,

    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Create a workspace, or add a document to one
    Init(InitArgs),
    /// Convert a version 1 workspace to the current layout
    Migrate(MigrateArgs),
    /// Build documents
    Build(BuildArgs),
    /// Convert draw.io and `WaveDrom` sources to SVG, and nothing else
    Assets(TargetsArgs),
    /// Remove generated files
    Clean(TargetsArgs),
    /// Rebuild on change and serve a preview
    Watch(WatchArgs),
    /// Read a document in the browser and comment on it
    Review(ReviewArgs),
    /// Build the PDF and check it
    Verify(TargetsArgs),
    /// Format the Markdown sources
    Format(FormatCmdArgs),
    /// Remove paragraph numbers from the sources
    Unnumber(UnnumberArgs),
    /// Check the prose of the sources
    Lint(LintArgs),
    /// List, show and switch themes
    Theme(ThemeArgs),
    /// Print the JSON Schema of a configuration file
    Schema(SchemaArgs),
    /// Check, export and look up the design model
    Model(ModelArgs),
    /// Replace this puzzle with the latest release
    Update(UpdateArgs),
}

#[derive(Debug, Args)]
pub struct UpdateArgs {
    /// Say whether there is a newer release, with exit code 1 if so, and change nothing
    #[arg(long)]
    pub check: bool,
}

#[derive(Debug, Args)]
pub struct InitArgs {
    /// Overwrite files that already exist
    #[arg(long)]
    pub force: bool,

    /// Add the document NAME (id and root) instead of the default `docs`
    #[arg(long, value_name = "NAME")]
    pub root: Option<String>,
}

#[derive(Debug, Args)]
pub struct MigrateArgs {
    /// Show what would be written and write nothing
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Debug, Args)]
pub struct BuildArgs {
    /// Target to build; repeat for several. Default: every enabled target
    #[arg(long = "target", value_name = "ID")]
    pub targets: Vec<String>,

    /// Output format
    #[arg(long, value_enum, default_value_t = FormatArg::Pdf, value_name = "FORMAT")]
    pub format: FormatArg,
}

#[derive(Debug, Args)]
pub struct WatchArgs {
    /// Target to watch. Optional when the workspace has one enabled target
    #[arg(long = "target", value_name = "ID")]
    pub target: Option<String>,

    /// Port of the preview server (default: `[preview] port`)
    #[arg(long, value_name = "N")]
    pub port: Option<u16>,
}

#[derive(Debug, Args)]
#[command(args_conflicts_with_subcommands = true)]
pub struct ReviewArgs {
    #[command(subcommand)]
    pub command: Option<ReviewCommand>,

    #[command(flatten)]
    pub serve: ReviewServeArgs,
}

#[derive(Debug, Args)]
pub struct ReviewServeArgs {
    /// Target to review. Optional when the workspace has one enabled target
    #[arg(long = "target", value_name = "ID")]
    pub target: Option<String>,

    /// Port of the server (default: `[preview] port`, or a free one when it is in use)
    #[arg(long, value_name = "N")]
    pub port: Option<u16>,

    /// Do not open the browser
    #[arg(long)]
    pub no_open: bool,
}

#[derive(Debug, Subcommand)]
pub enum ReviewCommand {
    /// List the comments that were sent and are not resolved
    List(ReviewListArgs),
    /// Answer a comment
    Reply {
        /// The comment, as `list` shows it: <target>/<number>
        id: String,
        /// The answer; `-` reads it from standard input
        text: String,
    },
    /// Wait until a comment needs an answer
    Wait(ReviewWaitArgs),
}

#[derive(Debug, Args)]
pub struct ReviewListArgs {
    /// Target whose comments to list; repeat for several. Default: every enabled target
    #[arg(long = "target", value_name = "ID")]
    pub targets: Vec<String>,

    /// List the resolved comments too
    #[arg(long)]
    pub all: bool,

    /// Print JSON
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
pub struct ReviewWaitArgs {
    /// Target whose comments to wait for; repeat for several. Default: every enabled target
    #[arg(long = "target", value_name = "ID")]
    pub targets: Vec<String>,

    /// Give up after this many seconds, with an empty list
    #[arg(long, value_name = "SECONDS", default_value_t = 60)]
    pub timeout: u64,

    /// Print JSON
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
pub struct TargetsArgs {
    /// Target to use; repeat for several. Default: every enabled target
    #[arg(long = "target", value_name = "ID")]
    pub targets: Vec<String>,
}

#[derive(Debug, Args)]
pub struct FormatCmdArgs {
    /// Target whose sources to format; repeat for several
    #[arg(long = "target", value_name = "ID")]
    pub targets: Vec<String>,

    /// Write nothing; exit with 1 when a file would change
    #[arg(long, conflicts_with = "dry_run")]
    pub check: bool,

    /// Write nothing; list the files that would change
    #[arg(long)]
    pub dry_run: bool,

    /// What to do with the section numbers of headings
    #[arg(long, value_enum, value_name = "MODE")]
    pub section_numbers: Option<SectionNumbersArg>,
}

#[derive(Debug, Args)]
pub struct UnnumberArgs {
    /// Target whose sources to change; repeat for several
    #[arg(long = "target", value_name = "ID")]
    pub targets: Vec<String>,

    /// Write nothing; exit with 1 when a file would change
    #[arg(long, conflicts_with = "dry_run")]
    pub check: bool,

    /// Write nothing; list the files that would change
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Debug, Args)]
pub struct LintArgs {
    /// Target whose sources to check; repeat for several
    #[arg(long = "target", value_name = "ID")]
    pub targets: Vec<String>,

    /// Repair the problems that can be repaired
    #[arg(long)]
    pub fix: bool,

    /// Print the findings as JSON
    #[arg(long)]
    pub json: bool,

    /// Ask with curl whether the URLs in the sources answer
    #[arg(long)]
    pub external: bool,
}

#[derive(Debug, Args)]
pub struct ThemeArgs {
    #[command(subcommand)]
    pub command: ThemeCommand,
}

#[derive(Debug, Subcommand)]
pub enum ThemeCommand {
    /// List the bundled designs, the colour themes and the component styles
    List,
    /// Show a design (with its default component styles), or the roles of a colour theme
    Show {
        /// A design (`@puzzle/<id>`, or just `<id>`) or a colour theme (`blue`, `mono`, ...)
        id: String,
    },
    /// Switch the design, the colour theme, the cover theme or a component style in
    /// config/build-profile.toml
    Use {
        /// `@puzzle/<id>`, or just `<id>` for a bundled theme
        id: Option<String>,

        /// Cover theme, from the theme in use after the switch
        #[arg(long, value_name = "NAME")]
        cover: Option<String>,

        /// Colour theme (`blue`, `navy`, `teal`, `green`, `orange`, `charcoal`, `burgundy`,
        /// `mono`), independent of the design
        #[arg(long, value_name = "NAME")]
        colors: Option<String>,

        #[command(flatten)]
        styles: Box<StyleArgs>,
    },
}

/// The component style options of `theme use`.
#[derive(Debug, Args)]
pub struct StyleArgs {
    /// Alert style (`bar`, `box`, `strip`, `tint`, `tab`, `card`, `minimal`), independent
    /// of the design and the colour theme
    #[arg(long, value_name = "NAME")]
    pub alert: Option<String>,

    /// Code block style (`box`, `bar`, `soft`, `plain`, `header`, `dark`)
    #[arg(long, value_name = "NAME")]
    pub code: Option<String>,

    /// Table style (`rule`, `grid`, `zebra`, `band`)
    #[arg(long, value_name = "NAME")]
    pub table: Option<String>,

    /// Heading style (`rule`, `underline`, `panel`, `number`, `chapter`, `block`, `side`,
    /// `plain`)
    #[arg(long, value_name = "NAME")]
    pub heading: Option<String>,

    /// Figure caption style (`label`, `plain`, `left`, `strip`)
    #[arg(long, value_name = "NAME")]
    pub caption: Option<String>,

    /// Block quote style (`native`, `bar`, `indent`, `mark`, `box`)
    #[arg(long, value_name = "NAME")]
    pub quote: Option<String>,

    /// List style (`native`, `dot`, `dash`, `square`, `plain`)
    #[arg(long, value_name = "NAME")]
    pub list: Option<String>,
}

#[derive(Debug, Args)]
pub struct SchemaArgs {
    /// Which file to describe (default: profile)
    #[arg(value_enum, default_value_t = SchemaArg::Profile)]
    pub kind: SchemaArg,
}

#[derive(Debug, Args)]
pub struct ModelArgs {
    #[command(subcommand)]
    pub command: ModelCommand,
}

#[derive(Debug, Subcommand)]
pub enum ModelCommand {
    /// Read the design model and check it
    Check,
    /// Print the design model as JSON for tools and agents
    Export {
        /// Write the JSON to this file instead of standard output
        #[arg(long, value_name = "PATH")]
        out: Option<PathBuf>,
    },
    /// Show one element of the model and the elements it links to
    Show {
        /// The element's ID, for example `REQ-PWR-001`
        id: String,

        /// How many links to follow from the element
        #[arg(long, value_name = "N", default_value_t = 1)]
        depth: u32,

        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Give the test items that have no ID one, and write the files
    Ids {
        /// Only this test suite
        #[arg(long, value_name = "ID")]
        suite: Option<String>,
    },
    /// Print the JSON Schema of a design data file
    Schema {
        /// Which schema to print
        #[arg(value_enum)]
        kind: ModelSchemaArg,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ModelSchemaArg {
    Model,
    Requirements,
    Test,
    Hardware,
    Software,
    Memory,
    Parameters,
    Events,
    Glossary,
    Hazards,
    Records,
    Frame,
    View,
    Export,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ColorArg {
    Auto,
    Always,
    Never,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum FormatArg {
    Pdf,
    Html,
    All,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SectionNumbersArg {
    Add,
    Update,
    Remove,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SchemaArg {
    Profile,
    Targets,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Cli, clap::Error> {
        Cli::try_parse_from(std::iter::once("puzzle").chain(args.iter().copied()))
    }

    #[test]
    fn build_defaults() {
        let cli = parse(&["build"]).unwrap();
        let Some(Command::Build(build)) = cli.command else {
            panic!("not build");
        };
        assert_eq!(build.targets, [] as [std::string::String; 0]);
        assert_eq!(build.format, FormatArg::Pdf);
        assert_eq!(cli.color, ColorArg::Auto);
        assert_eq!(cli.verbose, 0);
        assert!(!cli.quiet);
        assert!(cli.cwd.is_none());
    }

    #[test]
    fn targets_repeat_and_globals_work_after_the_subcommand() {
        let cli = parse(&[
            "build", "--target", "a", "--target", "b", "--format", "pdf", "--cwd", "ws", "--color",
            "never", "-vv", "-q",
        ])
        .unwrap();
        let Some(Command::Build(build)) = cli.command else {
            panic!("not build");
        };
        assert_eq!(build.targets, ["a", "b"]);
        assert_eq!(cli.cwd.as_deref(), Some(std::path::Path::new("ws")));
        assert_eq!(cli.color, ColorArg::Never);
        assert_eq!(cli.verbose, 2);
        assert!(cli.quiet);
    }

    #[test]
    fn formats_are_pdf_html_and_all() {
        for (text, format) in [
            ("pdf", FormatArg::Pdf),
            ("html", FormatArg::Html),
            ("all", FormatArg::All),
        ] {
            let cli = parse(&["build", "--format", text]).unwrap();
            let Some(Command::Build(build)) = cli.command else {
                panic!("not build");
            };
            assert_eq!(build.format, format);
        }
        let err = parse(&["build", "--format", "docx"]).unwrap_err();
        assert_eq!(err.kind(), clap::error::ErrorKind::InvalidValue);
    }

    #[test]
    fn assets_and_clean_take_targets() {
        for command in ["assets", "clean"] {
            assert!(parse(&[command, "--target", "a", "--target", "b"]).is_ok());
            assert!(parse(&[command]).is_ok());
        }
    }

    #[test]
    fn bad_arguments_are_errors() {
        assert!(parse(&["build", "--nope"]).is_err());
        assert!(parse(&["unknown"]).is_err());
        assert!(parse(&["build", "--color", "rainbow"]).is_err());
    }

    #[test]
    fn check_and_dry_run_exclude_each_other() {
        for command in ["format", "unnumber"] {
            let err = parse(&[command, "--check", "--dry-run"]).unwrap_err();
            assert_eq!(err.kind(), clap::error::ErrorKind::ArgumentConflict);
        }
        assert!(parse(&["format", "--check"]).is_ok());
    }

    #[test]
    fn watch_takes_one_target() {
        assert!(parse(&["watch", "--target", "a", "--target", "b"]).is_err());
        let cli = parse(&["watch", "--target", "a", "--port", "9000"]).unwrap();
        let Some(Command::Watch(watch)) = cli.command else {
            panic!("not watch");
        };
        assert_eq!(watch.target.as_deref(), Some("a"));
        assert_eq!(watch.port, Some(9000));
    }

    #[test]
    fn theme_and_schema_arguments() {
        let cli = parse(&[
            "theme",
            "use",
            "blueprint",
            "--cover",
            "mosaic",
            "--colors",
            "mono",
        ])
        .unwrap();
        let Some(Command::Theme(ThemeArgs {
            command: ThemeCommand::Use {
                id, cover, colors, ..
            },
        })) = cli.command
        else {
            panic!("not theme use");
        };
        assert_eq!(id.as_deref(), Some("blueprint"));
        assert_eq!(cover.as_deref(), Some("mosaic"));
        assert_eq!(colors.as_deref(), Some("mono"));

        let cli = parse(&["schema"]).unwrap();
        let Some(Command::Schema(schema)) = cli.command else {
            panic!("not schema");
        };
        assert_eq!(schema.kind, SchemaArg::Profile);
        assert!(parse(&["schema", "targets"]).is_ok());
        assert!(parse(&["schema", "other"]).is_err());
        assert!(parse(&["format", "--section-numbers", "sideways"]).is_err());
    }

    #[test]
    fn model_subcommands() {
        let cli = parse(&["model", "show", "REQ-A-001"]).unwrap();
        let Some(Command::Model(ModelArgs {
            command: ModelCommand::Show { id, depth, json },
        })) = cli.command
        else {
            panic!("not model show");
        };
        assert_eq!((id.as_str(), depth, json), ("REQ-A-001", 1, false));
        assert!(parse(&["model", "show"]).is_err());
        assert!(parse(&["model", "show", "a", "--depth", "2", "--json"]).is_ok());
        assert!(parse(&["model", "check"]).is_ok());
        assert!(parse(&["model", "export", "--out", "x.json"]).is_ok());
        assert!(parse(&["model", "ids", "--suite", "sys"]).is_ok());
        assert!(parse(&["model", "schema", "frame"]).is_ok());
        assert!(parse(&["model", "schema"]).is_err());
        assert!(parse(&["model", "schema", "other"]).is_err());
        assert!(parse(&["model"]).is_err());
    }
}
