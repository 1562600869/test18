use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum OutputFormat {
    Json,
    Csv,
    Table,
}

#[derive(Parser, Debug)]
#[command(name = "jsonl-cli")]
#[command(about = "高性能 JSON Lines 日志处理工具")]
#[command(version)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,

    #[arg(short, long, value_enum, default_value_t = OutputFormat::Table)]
    pub output: OutputFormat,

    #[arg(short = 'f', long)]
    pub file: Option<PathBuf>,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    Filter {
        #[arg(long)]
        r#where: String,
    },
    Stats {
        #[arg(short, long)]
        field: String,

        #[arg(short = 'n', long, default_value_t = 10)]
        top: usize,
    },
}
