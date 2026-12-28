use anyhow::{Result, ensure};
use clap::Parser;
use marp::{Scheduler, Shard, route};
use std::{io::Read, path::PathBuf};
#[path = "../../cli.rs"]
mod cli;
#[derive(Parser)]
#[command(version, about = "Offline domain routing and shard planning")]
struct Args {
    #[arg(long,value_parser=["en","es"],help="Help language")]
    lang: Option<String>,
    question: String,
    #[arg(long)]
    #[arg(help = "Select a domain explicitly")]
    domain: Option<String>,
    #[arg(long, requires = "budget_mib")]
    #[arg(help = "Read shard definitions from JSON")]
    shards: Option<PathBuf>,
    #[arg(long, requires = "shards")]
    #[arg(help = "Maximum declared memory in MiB")]
    budget_mib: Option<u64>,
}
fn main() -> Result<()> {
    let a = cli::parse::<Args>();
    let mut t = route(&a.question, a.domain.as_deref(), &Default::default())?;
    if let (Some(file), Some(budget)) = (a.shards, a.budget_mib) {
        let mut bytes = vec![];
        std::fs::File::open(file)?
            .take(1_048_577)
            .read_to_end(&mut bytes)?;
        ensure!(bytes.len() <= 1_048_576, "file_too_large");
        let mut s = Scheduler::new(budget);
        for part in serde_json::from_slice::<Vec<Shard>>(&bytes)? {
            s.register(part)?;
        }
        s.assign(&mut t, &Default::default(), false)?;
    }
    println!("{}", serde_json::to_string_pretty(&t)?);
    Ok(())
}
