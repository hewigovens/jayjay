#[derive(Clone, Copy)]
enum Frame {
    Text {
        close: u8,
        width: usize,
        interpolate: bool,
    },
    Expression,
}

impl Frame {
    fn literal(bytes: &[u8]) -> Option<(Self, usize)> {
        let (prefix, interpolate) = match bytes {
            [b'~', c, ..] if c.is_ascii_lowercase() => (2, true),
            [b'~', c, ..] if c.is_ascii_uppercase() => (
                1 + bytes[1..]
                    .iter()
                    .take_while(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
                    .count(),
                false,
            ),
            [b'"' | b'\'', ..] => (0, true),
            _ => return None,
        };
        let open = *bytes.get(prefix)?;
        let close = match open {
            b'[' => b']',
            b'{' => b'}',
            b'<' => b'>',
            b'(' => b')',
            b'|' | b'/' | b'"' | b'\'' => open,
            _ => return None,
        };
        let width = if matches!(open, b'"' | b'\'') && bytes[prefix..].starts_with(&[open; 3]) {
            3
        } else {
            1
        };
        Some((
            Self::Text {
                close,
                width,
                interpolate,
            },
            prefix + width,
        ))
    }
}

pub(super) fn literal_end(bytes: &[u8]) -> Option<usize> {
    let (mut frame, mut pos) = Frame::literal(bytes)?;
    let mut parents = Vec::new();
    while let Some(tail) = bytes.get(pos..).filter(|s| !s.is_empty()) {
        match frame {
            Frame::Text {
                close,
                width,
                interpolate,
            } => {
                if tail[0] == b'\\' {
                    pos += 2;
                    continue;
                }
                if interpolate && tail.starts_with(b"#{") {
                    parents.push(frame);
                    frame = Frame::Expression;
                    pos += 2;
                    continue;
                }
                if !tail.starts_with(&[close; 3][..width]) {
                    pos += 1;
                    continue;
                }
                pos += width;
            }
            Frame::Expression => match tail[0] {
                b'}' => pos += 1,
                b'{' => {
                    parents.push(frame);
                    pos += 1;
                    continue;
                }
                b'?' if pos > 0
                    && !bytes[pos - 1].is_ascii_alphanumeric()
                    && matches!(tail.get(1), Some(b'"' | b'\'' | b'{' | b'}' | b'#' | b'\\')) =>
                {
                    pos += if tail[1] == b'\\' { 3 } else { 2 };
                    continue;
                }
                b'#' => {
                    pos += tail
                        .iter()
                        .position(|c| matches!(c, b'\r' | b'\n'))
                        .unwrap_or(tail.len());
                    continue;
                }
                _ => {
                    if let Some((literal, width)) = Frame::literal(tail) {
                        parents.push(frame);
                        frame = literal;
                        pos += width;
                    } else {
                        pos += 1;
                    }
                    continue;
                }
            },
        }
        if let Some(parent) = parents.pop() {
            frame = parent;
        } else {
            if bytes[0] == b'~' {
                pos += bytes[pos..]
                    .iter()
                    .take_while(|c| c.is_ascii_alphabetic())
                    .count();
            }
            return Some(pos);
        }
    }
    Some(bytes.len())
}
