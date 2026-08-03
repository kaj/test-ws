use anyhow::{Result, anyhow, bail, ensure};
use jsonpath_rust::query::js_path_vals;
use serde_json::Value;
use std::str::FromStr as _;
use tokio_tungstenite::tungstenite::Message;

#[derive(Debug)]
pub enum Condition {
    Contains(String),
    JsonPath { selector: String, expected: Value },
}

impl Condition {
    pub fn parse(command: &mut crate::CommandLine) -> Result<Self> {
        match command
            .next_word()
            .ok_or(anyhow!("Condition missing!"))?
            .as_str()
        {
            "contains" => Ok(Self::Contains(command.rest().into())),
            "jsonpath" => {
                let selector = command
                    .next_word()
                    .ok_or(anyhow!("Expected selector"))?
                    .clone();
                ensure!(
                    command.next_word().as_deref() == Some("=="),
                    "Expected equality operator"
                );
                let expected = command.rest();
                let expected =
                    Value::from_str(expected).map_err(|e| anyhow!("{e} in {expected:?}"))?;
                Ok(Self::JsonPath { selector, expected })
            }
            other => Err(anyhow!("Unknown condition {other:?}")),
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

fn json_from_msg(msg: &Message) -> Result<Value> {
    Ok(Value::from_str(msg.to_text()?)?)
}
