use anyhow::{Context as _, Result, anyhow, bail};
use clap::Parser;
use std::fs::read_to_string;
use std::path::{Path, PathBuf};
use tungstenite::connect;

mod condition;
use condition::Condition;

fn main() -> Result<()> {
    Args::parse().main()
}

#[derive(Parser)]
#[command(version, about)]
struct Args {
    /// Test scripts to run.
    #[arg(required = true)]
    specs: Vec<PathBuf>,
}

impl Args {
    fn main(self) -> Result<()> {
        for script in &self.specs {
            self.run(script)
                .context(format!("Failed to run \"{}\".", script.display()))?;
        }
        Ok(())
    }
    fn run(&self, script: &Path) -> Result<()> {
        let _ = self;
        let script = read_to_string(script)?;
        let mut ws = None;
        let mut received = None;
        for line in script.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            match line.split_once(' ') {
                Some(("open", url)) => {
                    println!("Open {url}");
                    let (socket, resp) = connect(url)?;
                    println!("Got reponse: {resp:?}");
                    ws = Some(socket);
                }
                Some(("send", msg)) => {
                    ws.as_mut()
                        .context("Web socket not open")?
                        .send(msg.into())?;
                }
                Some(("await", cond)) => {
                    let cond: Condition = cond.parse()?;
                    let ws = ws.as_mut().context("Web socket not open")?;
                    loop {
                        let msg = ws.read()?;
                        if cond.matches(&msg) {
                            println!("Got match: {msg}");
                            received = Some(msg);
                            break;
                        }
                        println!("Got non-match: {msg}");
                    }
                }
                Some(("check", cond)) => {
                    let cond: Condition = cond.parse()?;
                    let msg = received.as_ref().ok_or(anyhow!("No message to check"))?;
                    if !cond.matches(msg) {
                        bail!("Condition not met: {cond:?}\nin message: {msg}");
                    }
                }
                Some((unknown, _args)) => {
                    bail!("Unknown command {unknown:?}");
                }
                None => bail!("Command missing in {line:?}"),
            }
        }

        Ok(())
    }
}
