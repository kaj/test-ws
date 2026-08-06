use crate::{command::CommandLine, json_from_msg};
use anyhow::{Context as _, Result, anyhow, bail, ensure};
use jsonpath_rust::query::js_path_vals;
use serde_json::{Number, Value};
use std::{fmt, str::FromStr};
use tokio_tungstenite::tungstenite::Message;

#[derive(Debug)]
pub enum Condition {
    Contains(String),
    JsonPath {
        selector: String,
        operator: Operator,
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
                let operator = command.next("operator")?; // _word().context("Expected operator")??.parse()?;
                let expected = command.next_raw().context("Expected value")??;
                let expected =
                    Value::from_str(&expected).map_err(|e| anyhow!("{e} in {expected:?}"))?;
                Self::JsonPath {
                    selector,
                    operator,
                    expected,
                }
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
            Self::JsonPath {
                selector,
                operator,
                expected,
            } => {
                let json = json_from_msg(msg)?;
                let hit = js_path_vals(selector, &json)?;
                check_op(*operator, &hit, expected)
            }
            Self::Conjunction { a, b } => {
                a.matches(msg)?;
                b.matches(msg)
            }
        }
    }
}

fn check_op(operator: Operator, got: &[&Value], expected: &Value) -> Result<()> {
    if let [got] = got {
        ensure!(
            operator.eval(got, expected),
            "Expected {operator} {expected}, got {got}"
        );
        Ok(())
    } else if expected.is_array() {
        let got = got.iter().map(|v| (*v).to_owned()).collect::<Value>();
        ensure!(
            operator.eval(&got, expected),
            "Expected {operator} {expected}, got {got}"
        );
        Ok(())
    } else {
        bail!("Expected single value, got {got:?}");
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Operator {
    Equals,
    NotEquals,
    Greater,
    GreaterEq,
    Less,
    LessEq,
}

impl Operator {
    fn eval(self, a: &Value, b: &Value) -> bool {
        // Get a comparable version of a json number.
        fn num(n: &Number) -> f64 {
            n.as_f64().unwrap_or(f64::NAN) // Comparisions involving NaN fails.
        }
        match self {
            Operator::Equals => a == b,
            Operator::NotEquals => a != b,
            Operator::Greater => match (a, b) {
                (Value::Number(a), Value::Number(b)) => num(a) > num(b),
                (Value::String(a), Value::String(b)) => a > b,
                _ => false,
            },
            Operator::GreaterEq => match (a, b) {
                (Value::Number(a), Value::Number(b)) => num(a) >= num(b),
                (Value::String(a), Value::String(b)) => a >= b,
                _ => false,
            },
            Operator::Less => match (a, b) {
                (Value::Number(a), Value::Number(b)) => num(a) < num(b),
                (Value::String(a), Value::String(b)) => a < b,
                _ => false,
            },
            Operator::LessEq => match (a, b) {
                (Value::Number(a), Value::Number(b)) => num(a) <= num(b),
                (Value::String(a), Value::String(b)) => a <= b,
                _ => false,
            },
        }
    }
}

impl fmt::Display for Operator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Operator::Equals => "==",
            Operator::NotEquals => "!=",
            Operator::Greater => ">",
            Operator::GreaterEq => ">=",
            Operator::Less => "<",
            Operator::LessEq => "<=",
        })
    }
}

impl FromStr for Operator {
    type Err = UnknownOperator;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "==" => Ok(Self::Equals),
            "!=" => Ok(Self::NotEquals),
            ">" => Ok(Self::Greater),
            ">=" => Ok(Self::GreaterEq),
            "<" => Ok(Self::Less),
            "<=" => Ok(Self::LessEq),
            _ => Err(UnknownOperator),
        }
    }
}

#[derive(Clone, Copy, Debug, thiserror::Error)]
#[error("Unknown operator, expected ==, !=, <, <=, >, or >=.")]
pub struct UnknownOperator;
