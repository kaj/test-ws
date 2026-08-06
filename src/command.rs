use crate::condition::Condition;
use anyhow::{Context as _, Result, anyhow, bail, ensure};
use enquote::unquote;
use std::str::{FromStr, Lines};
use std::{collections::BTreeMap, fmt, ops::ControlFlow};

#[derive(Debug)]
pub enum Command {
    Open(String),
    Send(String),
    Await(Condition),
    Check(Condition),
    Capture(String, String),
}

impl Command {
    pub fn parse(lines: &mut Lines, vars: &BTreeMap<String, String>) -> Option<Result<Self>> {
        CommandLine::read(lines, vars).map(|mut line| {
            Self::parse_line(&mut line).context(anyhow!("Failed to parse {:?}", line.line))
        })
    }

    fn parse_line(line: &mut CommandLine) -> Result<Self> {
        Ok(
            match line.next_word().context("Missing command")??.as_str() {
                "open" => Self::Open(line.rest()?),
                "send" => Self::Send(line.rest()?),
                "await" => Self::Await(Condition::parse(line)?),
                "check" => Self::Check(Condition::parse(line)?),
                "capture" => {
                    let name = line.next_word().context("Expected variable name")??;
                    let operation = line.next_word().context("Expected opration")??;
                    ensure!(operation == "jsonpath", "Only jsonpath capture supported");
                    let selector = line.next_word().context("Expected jsonpath selector")??;
                    Self::Capture(name, selector)
                }
                unknown => {
                    bail!("Unknown command {unknown:?}");
                }
            },
        )
    }
}

#[derive(Debug)]
pub struct CommandLine<'a> {
    line: String,
    pos: usize,
    vars: &'a BTreeMap<String, String>,
}

impl<'a> CommandLine<'a> {
    /// Read a command from `source`.
    ///
    /// A command is basically a line, but whitespace is trimmed, comments
    /// (lines starting with `#`) are ignored, and continuation of lines
    /// ending with `\` are handled.
    pub fn read(source: &mut Lines, vars: &'a BTreeMap<String, String>) -> Option<Self> {
        let mut source = source.filter_map(|l| {
            let l = l.trim();
            (!l.is_empty()).then_some(l)
        });
        let mut line = loop {
            let line = source.next()?;
            if !line.starts_with('#') {
                break line.to_string();
            }
        };
        while line.ends_with('\\')
            && let Some(next) = source.next()
        {
            line.pop();
            line.push_str(next);
        }
        Some(CommandLine { line, pos: 0, vars })
    }
    /// Read the next word (as in shell-like argument) of the command.
    ///
    /// If it is quoted, it is returned unquoted.
    pub fn next_word(&mut self) -> Option<Result<String>> {
        let word = match self.next_inner()? {
            s if s.starts_with('"') => match unquote(s) {
                Ok(word) => word,
                Err(err) => return Some(Err(err.into())),
            },
            s => s.into(),
        };
        Some(self.do_subst(word))
    }

    /// Read the next word (as in shell-like argument) of the command.
    ///
    /// It is returned as-is, if it is quoted, the quotes remain.
    pub fn next_raw(&mut self) -> Option<Result<String>> {
        self.next_inner()
            .map(Into::into)
            .map(|word| self.do_subst(word))
    }

    pub fn next<T>(&mut self, name: &str) -> Result<T>
    where
        T: FromStr + 'static,
        <T as FromStr>::Err: fmt::Display,
    {
        let word = self
            .next_raw()
            .ok_or(anyhow!("Expected {name}."))?
            .map_err(|err| anyhow!("Expected {name}: {err}"))?;
        word.parse()
            .map_err(|e| anyhow!("Expected {name}, got {word:?}: {e}"))
    }

    fn next_inner(&mut self) -> Option<&str> {
        let rest = &self.line[self.pos..];
        if rest.is_empty() {
            return None;
        }
        Some(if rest.starts_with('"') {
            #[inline]
            fn check((l, esc): (usize, bool), c: u8) -> ControlFlow<usize, (usize, bool)> {
                match c {
                    b'"' if !esc => ControlFlow::Break(l + 1),
                    b'\\' => ControlFlow::Continue((l + 1, !esc)),
                    _ => ControlFlow::Continue((l + 1, false)),
                }
            }
            if let Some(end) = rest.bytes().try_fold((0, true), check).break_value() {
                self.pos += end;
                self.pos += self.skip_ws();
                &rest[..end]
            } else {
                self.pos = self.line.len();
                self.pos += self.skip_ws();
                rest
            }
        } else {
            let end = rest.find(' ').unwrap_or(rest.len());
            let word = &rest[..end];
            self.pos += end;
            self.pos += self.skip_ws();
            word
        })
    }

    pub fn rest(&mut self) -> Result<String> {
        let rest = &self.line[self.pos..];
        self.pos = self.line.len();
        self.do_subst(rest.into())
    }

    fn skip_ws(&self) -> usize {
        self.line[self.pos..]
            .bytes()
            .take_while(u8::is_ascii_whitespace)
            .count()
    }

    fn do_subst(&self, mut text: String) -> Result<String> {
        while let Some(pos) = text.find("{{") {
            let end = pos + 2 + text[(pos + 2)..].find("}}").context("No end of varaible")? + 2;
            let name = &text[(pos + 2)..(end - 2)];
            let Some(value) = self.vars.get(name) else {
                bail!("Variable {name:?} is not defined");
            };
            text.replace_range(pos..end, value);
        }
        Ok(text)
    }
}

#[test]
fn commandline() {
    let src = "foo \"one \\\"two\\\"\"     three";
    let vars = BTreeMap::new();
    let mut cmd = CommandLine::read(&mut src.lines(), &vars).unwrap();
    assert_eq!(cmd.next_word().unwrap().unwrap(), "foo");
    assert_eq!(cmd.next_word().unwrap().unwrap(), "one \"two\"");
    assert_eq!(cmd.next_word().unwrap().unwrap(), "three");
    std::assert_matches!(cmd.next_word(), None);
}
