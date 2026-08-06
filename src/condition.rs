use crate::{command::CommandLine, json_from_msg};
use anyhow::{Context as _, Result, anyhow, bail, ensure};
use jsonpath_rust::query::js_path_vals;
use serde_json::Value;
use std::str::FromStr as _;
use tokio_tungstenite::tungstenite::Message;

#[derive(Debug)]
pub enum Condition {
    Contains(String),
    JsonPath {
        selector: String,
        expected: Value,
    },
    Conjunction {
        a: Box<Condition>,
        b: Box<Condition>,
    },
}

impl Condition {
    pub fn parse(command: &mut CommandLine) -> Result<Self> {
        let cond = match command.next_word().context("Condition missing!")??.as_str() {
            "contains" => Self::Contains(command.next_word().context("Operator missing")??),
            "jsonpath" => {
                let selector = command
                    .next_word()
                    .ok_or(anyhow!("Expected selector"))??
                    .clone();
                ensure!(
                    command.next_word().context("Expected operator")?? == "==",
                    "Expected equality operator"
                );
                let expected = command.next_raw().context("Expected value")??;
                let expected =
                    Value::from_str(&expected).map_err(|e| anyhow!("{e} in {expected:?}"))?;
                Self::JsonPath { selector, expected }
            }
            other => bail!("Unknown condition {other:?}"),
        };

        match command.next_word().transpose()?.as_deref() {
            None => Ok(cond),
            Some("&&") => {
                let other = Self::parse(command)?;
                Ok(Self::Conjunction {
                    a: Box::new(cond),
                    b: Box::new(other),
                })
            }
            Some(other) => bail!("Expected `&&` or eol, got {other:?}."),
        }
    }

    pub(crate) fn matches(&self, msg: &Message) -> Result<()> {
        match self {
            Self::Contains(needle) => msg
                .to_text()?
                .contains(needle)
                .then_some(())
                .ok_or_else(|| anyhow!("{needle:?} not found")),
            Self::JsonPath { selector, expected } => {
                let json = json_from_msg(msg)?;
                let hit = js_path_vals(selector, &json)?;
                check_eq(&hit, expected)
            }
            Self::Conjunction { a, b } => {
                a.matches(msg)?;
                b.matches(msg)
            }
        }
    }
}

fn check_eq(got: &[&Value], expected: &Value) -> Result<()> {
    if let [got] = got {
        ensure!(*got == expected, "Expected {expected}, got {got}");
        Ok(())
    } else if expected.is_array() {
        let got = got.iter().map(|v| (*v).to_owned()).collect::<Value>();
        ensure!(&got == expected, "Expected {expected}, got {got}");
        Ok(())
    } else {
        bail!("Expected single value, got {got:?}");
    }
}
