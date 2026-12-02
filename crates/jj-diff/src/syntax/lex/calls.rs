use super::spec::LangSpec;

#[derive(Clone, Copy)]
pub(super) enum CommandArgs {
    None,
    Quoted,
    Ruby,
}

pub(super) struct CallRules {
    pub member: bool,
    pub suffix: bool,
    pub brace: bool,
    pub type_argument: bool,
    pub do_block: bool,
    pub definitions: bool,
    pub commands: CommandArgs,
    pub infix: &'static [&'static str],
}

impl CallRules {
    pub const NONE: Self = Self {
        member: false,
        suffix: false,
        brace: false,
        type_argument: false,
        do_block: false,
        definitions: false,
        commands: CommandArgs::None,
        infix: &[],
    };
}

impl LangSpec {
    pub fn is_call(&self, word: &str, line: &str, previous: &str, tail: &str) -> bool {
        let Some(rules) = &self.calls else {
            return false;
        };
        if !word.starts_with(|c: char| c == '_' || c.is_alphabetic()) {
            return false;
        }
        let before = line.trim_end_matches([' ', '\t']);
        if !before.is_empty()
            && self.contains(self.keywords, previous)
            && matches!(
                previous,
                "def"
                    | "fun"
                    | "class"
                    | "object"
                    | "interface"
                    | "trait"
                    | "val"
                    | "var"
                    | "extends"
                    | "with"
            )
        {
            return rules.definitions && previous == "def";
        }
        let next = tail.trim_start_matches([' ', '\t']);
        let member = rules.member && before.ends_with('.') && !before.ends_with("..");
        let suffix = rules.suffix && word.ends_with(['?', '!']);
        let brace = rules.brace && next.starts_with('{');
        let do_block = rules.do_block
            && self.identifier(next) == "do"
            && !matches!(
                self.identifier(line.trim_start()),
                "while" | "until" | "for"
            );
        let generic = rules.type_argument
            && tail.strip_prefix('<').is_some_and(|args| {
                let arg = self.identifier(args);
                !arg.is_empty()
                    && args[arg.len()..]
                        .strip_prefix('>')
                        .is_some_and(|s| s.trim_start_matches([' ', '\t']).starts_with('{'))
            });
        let command = before.is_empty()
            && tail
                .strip_prefix(' ')
                .is_some_and(|arg| self.command_argument(arg, rules.commands));
        let infix = rules.infix.contains(&word)
            && !before.is_empty()
            && before.len() < line.len()
            && next.len() < tail.len()
            && (before.ends_with([')', ']', '"', '\''])
                || before.ends_with(|c: char| c == '_' || c.is_alphanumeric())
                    && !rules.infix.contains(&previous)
                    && (previous == "this" || !self.contains(self.keywords, previous)))
            && self.infix_operand(next);
        member || suffix || brace || do_block || generic || command || infix
    }

    fn infix_operand(&self, text: &str) -> bool {
        let operand = text.strip_prefix(['-', '+', '!']).unwrap_or(text);
        operand.starts_with('(')
            || self.identifier(operand) == "this"
            || self.value_argument(operand)
    }

    fn value_argument(&self, text: &str) -> bool {
        let word = self.identifier(text);
        text.starts_with(['\'', '"'])
            || text.starts_with(|c: char| c.is_ascii_digit())
            || !word.is_empty() && !self.contains(self.keywords, word)
    }

    fn command_argument(&self, text: &str, style: CommandArgs) -> bool {
        match style {
            CommandArgs::None => false,
            CommandArgs::Quoted => text.starts_with(['\'', '"']),
            CommandArgs::Ruby => {
                self.value_argument(text)
                    || self.identifier(text) == "def"
                    || text.starts_with('`')
                    || text.starts_with("->")
                    || text
                        .strip_prefix([':', '@', '$'])
                        .is_some_and(|s| !self.identifier(s).is_empty())
            }
        }
    }
}
