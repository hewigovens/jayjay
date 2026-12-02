use crate::syntax::SyntaxToken::{self, *};

pub(super) struct Php {
    body: Option<bool>,
    halt_stage: u8,
}

impl Php {
    pub fn new(language: &str, source: &str) -> Self {
        Self {
            body: (language == "php")
                .then(|| !source.contains("<?") && !source.trim_start().starts_with('<')),
            halt_stage: 0,
        }
    }

    pub fn token(&mut self, rest: &str) -> Option<(usize, SyntaxToken)> {
        let body = self.body.as_mut()?;
        if *body {
            if rest.starts_with("?>") {
                *body = false;
                return Some((2, Tag));
            }
            if rest.starts_with("//") || rest.starts_with('#') && !rest.starts_with("#[") {
                let end = rest
                    .char_indices()
                    .find(|&(i, c)| {
                        matches!(c, '\r' | '\n') || c == '?' && rest[i..].starts_with("?>")
                    })
                    .map_or(rest.len(), |(i, _)| i);
                return Some((end, Comment));
            }
            return None;
        }
        if rest.starts_with("<?") {
            *body = true;
            let width = if rest
                .get(..5)
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case("<?php"))
            {
                5
            } else if rest.starts_with("<?=") {
                3
            } else {
                2
            };
            Some((width, Tag))
        } else {
            Some((rest.find("<?").unwrap_or(rest.len()), Plain))
        }
    }

    pub fn halted(&mut self, word: &str, token: SyntaxToken, previous: &str) -> bool {
        if self.body == Some(true) && token != Comment && !word.starts_with(char::is_whitespace) {
            self.halt_stage = match (self.halt_stage, word) {
                (1, "(") => 2,
                (2, ")") => 3,
                (3, ";") => return true,
                _ => u8::from(
                    word.eq_ignore_ascii_case("__halt_compiler") && !matches!(previous, "::" | ">"),
                ),
            };
        }
        false
    }
}
