use anyhow::{Result, anyhow, bail};
use std::str::FromStr;
use tokio_tungstenite::tungstenite::Message;

#[derive(Debug)]
pub enum Condition {
    Contains(String),
}

impl Condition {
    pub(crate) fn matches(&self, msg: &Message) -> bool {
        match (self, msg) {
            (Self::Contains(needle), Message::Text(text)) => text.contains(needle),
            _ => false,
        }
    }
}

impl FromStr for Condition {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.split_once(' ') {
            Some(("contains", needle)) => Ok(Self::Contains(needle.into())),
            Some((other, _)) => Err(anyhow!("Unknown condition {other:?}")),
            None => bail!("Condition missing!"),
        }
    }
}
