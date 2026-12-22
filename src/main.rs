use chatgpt_conversation_to_typst::{
    DesignOptions, Options, convert_with_design, convert_with_diagnostics,
};
use clap::{ArgAction, Parser};
use std::{path::PathBuf, process::ExitCode};

#[derive(Parser)]
#[command(
    name = "chatgpt2typst",
    version,
    about = "Convert an OpenAI JSON export or SingleFile HTML capture into a Typst archive.",
    disable_help_flag = true,
    disable_version_flag = true,
    help_template = "{about}\n\nUsage: {usage}\n\n{all-args}"
)]
struct Cli {
    #[arg(
        value_name = "INPUT",
        help_heading = "Input",
        help = "Input .json or .html file"
    )]
    input: PathBuf,
    #[arg(
        short,
        long,
        value_name = "PATH",
        help_heading = "Options",
        help = "Output .typ file or destination directory"
    )]
    output: PathBuf,
    #[arg(
        long,
        help_heading = "Options",
        help = "Select a conversation by ID from a multi-conversation export"
    )]
    conversation_id: Option<String>,
    #[arg(long, help_heading = "Options", help = "Document title")]
    title: Option<String>,
    #[arg(long, help_heading = "Options", help = "Document subtitle")]
    subtitle: Option<String>,
    #[arg(long, help_heading = "Options", help = "Original share URL")]
    source_url: Option<String>,
    #[arg(
        long,
        value_name = "YYYY-MM-DD",
        help_heading = "Options",
        help = "ISO capture date"
    )]
    captured_at: Option<String>,
    #[arg(
        long,
        help_heading = "Options",
        help = "Document language (default: fr)"
    )]
    lang: Option<String>,
    #[arg(
        long,
        help_heading = "Options",
        help = "Keep utm_* query parameters in URLs"
    )]
    keep_utm: bool,
    #[arg(
        short,
        long,
        help_heading = "Options",
        help = "Show additional context for conversion errors"
    )]
    verbose: bool,
    #[arg(
        long,
        value_name = "PAPER",
        help_heading = "Presentation",
        help = "Paper preset: a4, a5, a6, us-letter, us-statement, or quarter-letter"
    )]
    paper: Option<String>,
    #[arg(
        long,
        value_name = "STYLE",
        help_heading = "Presentation",
        help = "Presentation style: archive, lecture, or monochrome"
    )]
    style: Option<String>,
    #[arg(
        long,
        value_name = "FILE.json",
        help_heading = "Presentation",
        help = "Reusable JSON design preferences"
    )]
    design: Option<PathBuf>,
    #[arg(
        long,
        value_name = "FILE.pdf",
        help_heading = "Options",
        help = "Compile a PDF (requires the pdf Cargo feature)"
    )]
    compile_pdf: Option<PathBuf>,
    #[arg(short='h',long,action=ArgAction::Help,help_heading="Options", help = "Print help")]
    help: Option<bool>,
    #[arg(short='V',long,action=ArgAction::Version,help_heading="Options", help = "Print version")]
    version: Option<bool>,
}
fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(e) if e.use_stderr() => {
            eprintln!("Invalid arguments. See chatgpt2typst --help.");
            return ExitCode::from(2);
        }
        Err(e) => {
            let _ = e.print();
            return ExitCode::SUCCESS;
        }
    };
    if !cli.input.is_file() {
        eprintln!("Erreur : fichier introuvable : {}", cli.input.display());
        return ExitCode::FAILURE;
    }
    let options = Options {
        conversation_id: cli.conversation_id,
        title: cli.title,
        subtitle: cli.subtitle,
        source_url: cli.source_url,
        captured_at: cli.captured_at,
        lang: cli.lang.unwrap_or_else(|| "fr".into()),
        keep_utm: cli.keep_utm,
        compile_pdf: cli.compile_pdf,
    };
    let design = DesignOptions {
        paper: cli.paper,
        style: cli.style,
        design_file: cli.design,
    };
    let convert = if cli.verbose {
        convert_with_diagnostics
    } else {
        convert_with_design
    };
    match convert(&cli.input, &cli.output, &options, &design) {
        Ok(summary) => {
            println!("{summary}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("Erreur d’archivage : {e:#}");
            ExitCode::FAILURE
        }
    }
}
