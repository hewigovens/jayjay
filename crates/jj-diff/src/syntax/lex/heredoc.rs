use std::collections::VecDeque;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum HeredocStyle {
    Ruby,
    Php,
    Hcl,
    Docker,
}

struct Delimiter<'a> {
    label: &'a str,
    indented: bool,
    style: HeredocStyle,
}

impl<'a> HeredocStyle {
    fn opener(self, text: &'a str, previous: Option<u8>) -> Option<(usize, Delimiter<'a>)> {
        let prefix = if self == Self::Php { "<<<" } else { "<<" };
        let mut rest = text.strip_prefix(prefix)?;
        let modifier = match self {
            Self::Ruby => rest.starts_with(['-', '~']),
            Self::Docker | Self::Hcl => rest.starts_with('-'),
            Self::Php => false,
        };
        if modifier {
            rest = &rest[1..];
        } else if self == Self::Ruby
            && previous.is_some_and(|b| !b.is_ascii_whitespace() && !b"=([{,:".contains(&b))
        {
            return None;
        }
        let quote = rest.chars().next().filter(|c| match self {
            Self::Ruby => matches!(c, '\'' | '"' | '`'),
            Self::Php | Self::Docker => matches!(c, '\'' | '"'),
            Self::Hcl => false,
        });
        if quote.is_some() {
            rest = &rest[1..];
        }
        if !rest.starts_with(|c: char| c == '_' || c.is_alphabetic()) {
            return None;
        }
        let len = rest
            .find(|c: char| !(c == '_' || c.is_alphanumeric() || self == Self::Hcl && c == '-'))
            .unwrap_or(rest.len());
        let (label, mut tail) = rest.split_at(len);
        if let Some(q) = quote {
            tail = tail.strip_prefix(q)?;
        }
        Some((
            text.len() - tail.len(),
            Delimiter {
                label,
                indented: modifier || self == Self::Php,
                style: self,
            },
        ))
    }
}

impl Delimiter<'_> {
    fn body_len(&self, text: &str) -> usize {
        let mut offset = 0;
        while offset < text.len() {
            offset += if text[offset..].starts_with("\r\n") {
                2
            } else {
                1
            };
            let rest = &text[offset..];
            let end = rest.find(['\r', '\n']).unwrap_or(rest.len());
            let line = &rest[..end];
            let candidate = if self.indented {
                if self.style == HeredocStyle::Docker {
                    line.trim_start_matches('\t')
                } else {
                    line.trim_start_matches([' ', '\t'])
                }
            } else {
                line
            };
            if let Some(tail) = candidate.strip_prefix(self.label)
                && (tail.is_empty()
                    || self.style == HeredocStyle::Php
                        && !tail.starts_with(|c: char| c == '_' || c.is_alphanumeric()))
            {
                return offset + line.len() - tail.len();
            }
            offset += end;
        }
        offset
    }
}

#[derive(Default)]
pub(super) struct Heredocs<'a> {
    pending: VecDeque<Delimiter<'a>>,
    line_end: Option<usize>,
}

impl<'a> Heredocs<'a> {
    pub fn segment(&mut self, source: &'a str, start: usize) -> (&'a str, bool) {
        if self.line_end == Some(start)
            && let Some(delimiter) = self.pending.pop_front()
        {
            let end = start + delimiter.body_len(&source[start..]);
            self.line_end = (!self.pending.is_empty()).then_some(end);
            return (&source[start..end], true);
        }
        (&source[start..self.line_end.unwrap_or(source.len())], false)
    }

    pub fn open(
        &mut self,
        style: HeredocStyle,
        text: &'a str,
        start: usize,
        previous: Option<u8>,
    ) -> Option<usize> {
        if !matches!(style, HeredocStyle::Ruby | HeredocStyle::Docker) && self.line_end.is_some() {
            return None;
        }
        let (len, delimiter) = style.opener(text, previous)?;
        self.pending.push_back(delimiter);
        self.line_end
            .get_or_insert_with(|| start + text.find(['\r', '\n']).unwrap_or(text.len()));
        Some(len)
    }
}
