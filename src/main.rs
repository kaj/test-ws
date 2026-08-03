use anyhow::{Context as _, Result, anyhow, bail};
use clap::Parser;
use futures_util::{SinkExt as _, StreamExt as _};
use std::fs::read_to_string;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::runtime;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

mod condition;
use condition::Condition;

fn main() -> Result<()> {
    Args::parse().main()
}

#[derive(Parser)]
#[command(version, about)]
struct Args {
    /// Timeout for `await` commands.
    #[arg(long, default_value = "10s", value_parser = parse_duration)]
    timeout: Duration,

    /// Test scripts to run.
    #[arg(required = true)]
    specs: Vec<PathBuf>,
}

impl Args {
    fn main(self) -> Result<()> {
        for script in &self.specs {
            let n = self
                .handle(script)
                .context(format!("Failed to run \"{}\".", script.display()))?;
            println!("Ran \"{}\", {n} commands successfull.", script.display());
        }
        Ok(())
    }

    fn handle(&self, script: &Path) -> Result<i32> {
        let script = read_to_string(script)?;
        runtime::Builder::new_current_thread()
            .enable_io()
            .enable_time()
            .build()?
            .block_on(self.run(&script))
    }

    async fn run(&self, script: &str) -> Result<i32> {
        let mut runner = Runner::default();
        let mut n = 0;
        for line in script.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (command, args) = line
                .split_once(' ')
                .ok_or(anyhow!("No command in {line:?}"))?;
            timeout(self.timeout, runner.handle_command(command, args))
                .await
                .context(anyhow!("Failed to handle command {line:?}"))?
                .context(anyhow!("Failed to handle command {line:?}"))?;
            n += 1;
        }
        Ok(n)
    }
}

fn parse_duration(s: &str) -> Result<Duration> {
    if let Some(s) = s.strip_suffix("ms") {
        Ok(Duration::from_millis(s.parse()?))
    } else if let Some(s) = s.strip_suffix("µs") {
        Ok(Duration::from_micros(s.parse()?))
    } else if let Some(s) = s.strip_suffix("s") {
        Ok(Duration::from_secs(s.parse()?))
    } else if let Some(s) = s.strip_suffix("m") {
        Ok(Duration::from_mins(s.parse()?))
    } else {
        Err(anyhow!("No known time unit."))
    }
}

#[derive(Default)]
struct Runner {
    ws: Option<WebSocketStream<MaybeTlsStream<TcpStream>>>,
    received: Option<Message>,
}

impl Runner {
    async fn handle_command(&mut self, command: &str, args: &str) -> Result<()> {
        match (command, args) {
            ("open", url) => {
                println!("Open {url}");
                let (socket, resp) = connect_async(url).await?;
                println!("Got reponse: {resp:?}");
                self.ws = Some(socket);
            }
            ("send", msg) => {
                self.ws
                    .as_mut()
                    .context("Web socket not open")?
                    .send(msg.into())
                    .await?;
            }
            ("await", cond) => {
                let cond: Condition = cond.parse()?;
                let ws = self.ws.as_mut().context("Web socket not open")?;
                self.received = Some(loop {
                    let msg = ws
                        .next()
                        .await
                        .ok_or(anyhow!("Web socket disconnected"))??;
                    match cond.matches(&msg) {
                        Ok(()) => {
                            println!("Got match: {msg}");
                            break msg;
                        }
                        Err(err) => {
                            println!("Got non-match: {msg}: {err}");
                        }
                    }
                });
            }
            ("check", cond) => {
                let cond: Condition = cond.parse()?;
                let msg = self
                    .received
                    .as_ref()
                    .ok_or(anyhow!("No message to check"))?;
                cond.matches(msg)
                    .with_context(|| format!("Condition not met: {cond:?}\nin message: {msg}"))?;
            }
            (unknown, _args) => {
                bail!("Unknown command {unknown:?}");
            }
        }
        Ok(())
    }
}
