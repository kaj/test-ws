use enquote::unquote;
use std::{ops::ControlFlow, str::Lines};

#[derive(Debug)]
pub struct CommandLine {
    line: String,
    pos: usize,
}

impl CommandLine {
    /// Read a command from `source`.
    ///
    /// A command is basically a line, but whitespace is trimmed, comments
    /// (lines starting with `#`) are ignored, and continuation of lines
    /// ending with `\` are handled.
    pub fn read(source: &mut Lines) -> Option<Self> {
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
        Some(CommandLine { line, pos: 0 })
    }
    /// Read the next word (as in shell-like argument) of the command.
    ///
    /// If it is quoted, it is returned unquoted.
    pub fn next_word(&mut self) -> Option<String> {
        let rest = &self.line[self.pos..];
        if rest.is_empty() {
            return None;
        }
        if rest.starts_with('"') {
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
                unquote(&rest[..end]).ok()
            } else {
                self.pos = self.line.len();
                self.pos += self.skip_ws();
                Some(rest.into())
            }

            // let end = rest.bytes().fold((0, true), |(n, esc), c| {

            // None
        } else {
            let end = rest.find(' ').unwrap_or(rest.len());
            let word = &rest[..end];
            self.pos += end;
            self.pos += self.skip_ws();
            Some(word.into())
        }
    }
    pub fn rest(&mut self) -> &str {
        let rest = &self.line[self.pos..];
        self.pos = self.line.len();
        rest
    }
    fn skip_ws(&self) -> usize {
        self.line[self.pos..]
            .bytes()
            .take_while(u8::is_ascii_whitespace)
            .count()
    }
}

#[test]
fn command() {
    let src = "foo \"one \\\"two\\\"\"     three";
    let mut cmd = CommandLine::read(&mut src.lines()).unwrap();
    assert_eq!(cmd.next_word().unwrap(), "foo");
    assert_eq!(cmd.next_word().unwrap(), "one \"two\"");
    assert_eq!(cmd.next_word().unwrap(), "three");
    assert_eq!(cmd.next_word(), None);
}
