use anyhow::{Context as _, Result, anyhow, bail};
use clap::Parser;
use clap_verbosity_flag::{InfoLevel, Verbosity};
use futures_util::{SinkExt as _, StreamExt as _};
use jsonpath_rust::query::js_path_vals;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs::read_to_string;
use std::path::{Path, PathBuf};
use std::str::FromStr as _;
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::runtime;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

mod command;
mod condition;

use crate::command::Command;

fn main() -> Result<()> {
    Args::parse().main()
}

#[derive(Parser)]
#[command(version, about)]
struct Args {
    /// Timeout for `await` commands.
    #[arg(long, default_value = "10s", value_parser = parse_duration)]
    timeout: Duration,

    #[command(flatten)]
    verbosity: Verbosity<InfoLevel>,

    /// Test scripts to run.
    #[arg(required = true)]
    specs: Vec<PathBuf>,
}

impl Args {
    fn main(self) -> Result<()> {
        env_logger::Builder::new()
            .default_format()
            .filter_level(log::LevelFilter::Warn)
            .filter(Some("test_ws"), self.verbosity.log_level_filter())
            .init();

        for script in &self.specs {
            let n = self
                .handle(script)
                .context(format!("Failed to run \"{}\".", script.display()))?;
            log::info!("Ran \"{}\", {n} commands successfull.", script.display());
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
        let mut lines = script.lines();
        while let Some(command) = Command::parse(&mut lines, &runner.vars) {
            let command = command?;
            timeout(self.timeout, runner.handle_command(&command))
                .await
                .context(anyhow!("Failed to handle {command:?}."))?
                .context(anyhow!("Failed to handle {command:?}."))?;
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
    vars: BTreeMap<String, String>,
}

impl Runner {
    async fn handle_command(&mut self, command: &Command) -> Result<()> {
        match command {
            Command::Open(url) => {
                log::info!("Open {url}");
                let (socket, resp) = connect_async(url).await?;
                log::debug!("Got reponse: {resp:?}");
                self.ws = Some(socket);
            }
            Command::Send(msg) => {
                self.ws
                    .as_mut()
                    .context("Web socket not open")?
                    .send(msg.as_str().into())
                    .await?;
            }
            Command::Await(cond) => {
                let ws = self.ws.as_mut().context("Web socket not open")?;
                self.received = Some(loop {
                    let msg = ws
                        .next()
                        .await
                        .ok_or(anyhow!("Web socket disconnected"))??;
                    match cond.matches(&msg) {
                        Ok(()) => {
                            log::debug!("Got match: {msg}");
                            break msg;
                        }
                        Err(err) => {
                            log::debug!("Got non-match: {msg}: {err}");
                        }
                    }
                });
            }
            Command::Check(cond) => {
                let msg = self
                    .received
                    .as_ref()
                    .ok_or(anyhow!("No message to check"))?;
                cond.matches(msg)
                    .with_context(|| format!("Condition not met: {cond:?}\nin message: {msg}"))?;
            }
            Command::Capture(name, selector) => {
                let msg = self
                    .received
                    .as_ref()
                    .ok_or(anyhow!("No message to check"))?;
                let json = json_from_msg(msg)?;
                let value = js_path_vals(selector, &json)?;
                let [value] = value.as_slice() else {
                    bail!("Expected single value, got {value:?}");
                };
                let value = value.to_string();
                log::debug!("Captured {name} = {value}");
                self.vars.insert(name.clone(), value);
            }
        }
        Ok(())
    }
}

fn json_from_msg(msg: &Message) -> Result<Value> {
    Ok(Value::from_str(msg.to_text()?)?)
}
