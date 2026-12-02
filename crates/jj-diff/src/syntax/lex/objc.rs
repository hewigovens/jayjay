use crate::syntax::SyntaxToken::{self, *};

#[derive(Default)]
pub(super) struct Selectors {
    groups: Vec<Group>,
    method: bool,
    method_arguments: bool,
}

#[derive(Default)]
struct Group {
    message: bool,
    conditionals: usize,
    has_arguments: bool,
}

impl Selectors {
    pub fn observe(
        &mut self,
        word: &str,
        token: SyntaxToken,
        tail: &str,
        previous: &str,
        line_start: bool,
    ) -> bool {
        match word {
            "-" | "+" if self.groups.is_empty() && (line_start || previous == ";") => {
                self.method = tail.trim_start().starts_with('(');
                self.method_arguments = false;
            }
            "(" | "{" | "[" => {
                if word == "{" {
                    self.method = false;
                }
                self.groups.push(Group {
                    message: word == "[" && previous != "@",
                    ..Group::default()
                });
            }
            "]" | ")" | "}" => {
                self.groups.pop();
            }
            ";" => self.method = false,
            "?" => {
                if let Some(group) = self.groups.last_mut() {
                    group.conditionals += 1;
                }
            }
            ":" => {
                if let Some(group) = self.groups.last_mut() {
                    if group.conditionals > 0 {
                        group.conditionals -= 1;
                    } else {
                        group.has_arguments = true;
                    }
                } else {
                    self.method_arguments = true;
                }
            }
            _ if matches!(token, Variable | Type) => {
                let tail = tail.trim_start();
                if tail.starts_with("::") {
                    return false;
                }
                if let Some(group) = self.groups.last() {
                    return group.message
                        && group.conditionals == 0
                        && previous.ends_with(|c: char| {
                            c.is_alphanumeric() || matches!(c, '_' | ')' | ']' | '"' | '\'')
                        })
                        && (tail.starts_with(':')
                            || !group.has_arguments && tail.starts_with(']'));
                }
                return self.method
                    && (tail.starts_with(':')
                        || !self.method_arguments
                            && previous == ")"
                            && tail.starts_with([';', '{']));
            }
            _ => {}
        }
        false
    }
}
