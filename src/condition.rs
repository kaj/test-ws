use anyhow::{Result, anyhow, bail, ensure};
use jsonpath_rust::query::js_path_vals;
use serde_json::Value;
use splitty::split_unquoted_whitespace;
use std::str::FromStr;
use tokio_tungstenite::tungstenite::Message;

#[derive(Debug)]
pub enum Condition {
    Contains(String),
    JsonPath(String),
}

impl Condition {
    pub(crate) fn matches(&self, msg: &Message) -> Result<()> {
        match self {
            Self::Contains(needle) => msg
                .to_text()?
                .contains(needle)
                .then_some(())
                .ok_or_else(|| anyhow!("{needle:?} not found")),
            Self::JsonPath(cmd) => {
                let json = json_from_msg(msg)?;
                let mut cmd = split_unquoted_whitespace(cmd);
                let query = opt_unquote(cmd.next().ok_or(anyhow!("expected query"))?)?;
                let hit = js_path_vals(&query, &json)?;
                ensure!(cmd.next() == Some("=="));
                let expected = cmd.next().ok_or(anyhow!("expected value"))?;
                let expected =
                    Value::from_str(expected).map_err(|e| anyhow!("{e} in {expected:?}"))?;
                check_eq(&hit, &expected)?;
                // ensure!(&hit == &[&expected][..]);
                Ok(())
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

impl FromStr for Condition {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.split_once(' ') {
            Some(("contains", needle)) => Ok(Self::Contains(needle.into())),
            Some(("jsonpath", rest)) => Ok(Self::JsonPath(rest.into())),
            Some((other, _)) => Err(anyhow!("Unknown condition {other:?}")),
            None => bail!("Condition missing!"),
        }
    }
}

fn opt_unquote(s: &str) -> Result<String> {
    if s.starts_with(['"', '\'']) {
        Ok(enquote::unquote(s)?)
    } else {
        Ok(s.to_string())
    }
}

#[test]
fn check_splitty() {
    assert_eq!(
        splitty::split_unquoted_whitespace("$.id == \"msg01\"").collect::<Vec<_>>(),
        vec!["$.id", "==", "\"msg01\""]
    );
    assert_eq!(
        splitty::split_unquoted_whitespace("\"$.data[?(@.id == \\\"msg01\\\")].ok\" == true")
            .next()
            .map(|s| opt_unquote(s))
            .unwrap()
            .unwrap(),
        "$.data[?(@.id == \"msg01\")].ok",
    );
}
