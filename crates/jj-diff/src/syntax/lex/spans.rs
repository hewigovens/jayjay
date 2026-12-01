use crate::syntax::{HighlightSpan, SyntaxToken};

#[derive(Default)]
pub(super) struct Spans(Vec<HighlightSpan>);

impl Spans {
    pub fn push_distinct(&mut self, start: usize, end: usize, token: SyntaxToken) {
        self.0.push(HighlightSpan { start, end, token });
    }

    pub fn push(&mut self, start: usize, end: usize, token: SyntaxToken) {
        let cursor = self.0.last().map_or(0, |span| span.end);
        if cursor < start {
            self.push(cursor, start, SyntaxToken::Plain);
        }
        if start == end {
            return;
        }
        if let Some(last) = self.0.last_mut()
            && last.token == token
        {
            last.end = end;
        } else {
            self.push_distinct(start, end, token);
        }
    }

    pub fn docker_option(&mut self, start: usize, text: &str) {
        let (name, value) = text[2..].split_once('=').unwrap();
        let mut pos = start + 2;
        self.push(start, pos, SyntaxToken::Operator);
        self.push(pos, pos + name.len(), SyntaxToken::Property);
        pos += name.len();
        self.push(pos, pos + 1, SyntaxToken::Operator);
        pos += 1;
        if name == "mount" {
            for part in value.split(',') {
                let key = part.split('=').next().unwrap();
                self.push(pos, pos + key.len(), SyntaxToken::Property);
                pos += part.len() + 1;
            }
        }
        self.push(start + text.len(), start + text.len(), SyntaxToken::Plain);
    }

    pub fn finish(mut self, end: usize) -> Vec<HighlightSpan> {
        self.push(end, end, SyntaxToken::Plain);
        self.0
    }
}
