mod browse;
mod cli;
mod commands;
mod config;
mod content;
mod daily;
mod daily_state;
mod display;
mod filter;
mod history;
mod id;
mod io;
mod lesson_state;
mod search;
mod storage;
mod vocab;

use anyhow::Result;
use clap::Parser;
use cli::Cli;

fn main() -> Result<()> {
    let cli = Cli::parse();
    let config = config::Config::load()?;
    let color = config.color;
    let source = cli.source.or(config.source);
    let entries = match &source {
        Some(path) => content::load_from(path)?,
        None => content::load()?,
    };
    let mut terminal = io::Terminal::system(color);

    commands::run(cli.command, source.as_deref(), &entries, &mut terminal)
}
