use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use tree_sitter::Language;
use tree_sitter_highlight::HighlightConfiguration;

use super::HIGHLIGHT_NAMES;

// Tree-sitter's language and query handles are neither Send nor Sync, and a browser engine runs on one thread; a configuration is shared out so no borrow spans grammar code, which can trap.
thread_local! {
    static GRAMMARS: RefCell<HashMap<String, Rc<HighlightConfiguration>>> = RefCell::new(HashMap::new());
}

/// Registers a grammar the host linked into this module with the finished queries `web_grammars` exported for it.
pub fn register_grammar(
    language: &str,
    grammar: Language,
    query: &str,
    injections: &str,
) -> Result<(), String> {
    let mut config = HighlightConfiguration::new(grammar, language, query, injections, "")
        .map_err(|error| format!("{language} highlight query: {error}"))?;
    config.configure(&HIGHLIGHT_NAMES);
    GRAMMARS.with(|grammars| {
        grammars
            .borrow_mut()
            .insert(language.to_owned(), Rc::new(config))
    });
    Ok(())
}

fn config(language: &str) -> Option<Rc<HighlightConfiguration>> {
    GRAMMARS.with(|grammars| grammars.borrow().get(language).cloned())
}

pub(crate) fn grammar(language: &str) -> Option<Language> {
    Some(config(language)?.language.clone())
}

pub(crate) fn with_highlight_context<R>(
    language: &str,
    run: impl for<'a> FnOnce(&'a HighlightConfiguration, super::Injected<'a>) -> R,
) -> Option<R> {
    let grammars = GRAMMARS.with(|grammars| grammars.borrow().clone());
    let config = grammars.get(language)?;
    Some(run(config, &|name| grammars.get(name).map(Rc::as_ref)))
}
