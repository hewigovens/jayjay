pub trait Abbreviate {
    /// The first `limit` characters, ending in `…` when the text was longer.
    fn abbreviated(&self, limit: usize) -> String;
}

impl Abbreviate for str {
    fn abbreviated(&self, limit: usize) -> String {
        match self.char_indices().nth(limit) {
            Some((end, _)) => format!("{}…", &self[..end]),
            None => self.to_owned(),
        }
    }
}
