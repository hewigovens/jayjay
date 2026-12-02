/// A language as the web build links it: the grammar file to load, its finished highlight and injection queries, and the languages those injections need.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebGrammar {
    pub language: &'static str,
    pub grammar: &'static str,
    pub query: String,
    pub injections: String,
    pub requires: Vec<&'static str>,
}

impl WebGrammar {
    pub(super) fn new(
        language: &'static str,
        grammar: &'static str,
        query: &str,
        injections: &str,
    ) -> Self {
        let requires = super::embedded_languages(language)
            .iter()
            .copied()
            .filter(|name| super::grammar(name).is_some())
            .collect();
        Self {
            language,
            grammar,
            query: query.to_owned(),
            injections: injections.to_owned(),
            requires,
        }
    }
}
