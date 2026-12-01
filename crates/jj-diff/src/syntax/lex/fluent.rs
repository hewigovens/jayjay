use super::spec::LangSpec;
use crate::syntax::SyntaxToken::{self, *};

#[derive(Default)]
pub(super) struct Fluent {
    pattern: bool,
    reference_position: bool,
    contexts: Vec<bool>,
}

impl Fluent {
    pub fn in_placeable(&self) -> bool {
        !self.contexts.is_empty()
    }

    pub fn token(
        &mut self,
        spec: &LangSpec,
        text: &str,
        line_start: bool,
        unindented: bool,
        previous: Option<u8>,
    ) -> (usize, SyntaxToken) {
        if let Some(len) = self.prose_len(text, line_start, unindented) {
            return (len, Plain);
        }
        let (len, token) = spec.token("fluent", text, line_start);
        let word = &text[..len];
        let tail = &text[len..];
        let token = match token {
            Variable if previous == Some(b'.') => Attribute,
            Variable | Function
                if line_start && tail.trim_start_matches([' ', '\t']).starts_with('=') =>
            {
                Tag
            }
            Variable if previous == Some(b'[') => Property,
            Function if word.starts_with('-') || tail.starts_with('(') => Function,
            Variable if word.starts_with('$') => Variable,
            Variable | Function if self.in_placeable() && self.reference_position => {
                if tail.trim_start_matches([' ', '\t']).starts_with(':') {
                    Variable
                } else {
                    Tag
                }
            }
            Variable | Function => Plain,
            _ => token,
        };
        if !word.starts_with(char::is_whitespace) && token != Comment {
            self.reference_position = matches!(word, "{" | "(" | ",");
        }
        self.advance(word, token);
        (len, token)
    }

    fn prose_len(&mut self, text: &str, line_start: bool, unindented: bool) -> Option<usize> {
        if line_start && !text.starts_with(char::is_whitespace) {
            let header = if self.in_placeable() {
                text.starts_with('[') || text.starts_with("*[")
            } else {
                unindented || text.starts_with('.')
            };
            if header {
                self.pattern = false;
            }
        }
        if !self.pattern || text.starts_with(char::is_whitespace) {
            return None;
        }
        let end = text
            .find(|c| matches!(c, '{' | '\r' | '\n') || c == '}' && self.in_placeable())
            .unwrap_or(text.len());
        (end > 0).then_some(end)
    }

    fn advance(&mut self, word: &str, token: SyntaxToken) {
        match (word, token) {
            ("{", Punctuation) => self.contexts.push(std::mem::take(&mut self.pattern)),
            ("}", Punctuation) => self.pattern = self.contexts.pop().unwrap_or(false),
            ("=", Operator) if !self.in_placeable() => self.pattern = true,
            ("]", Punctuation) if self.in_placeable() => self.pattern = true,
            _ => {}
        }
    }
}
