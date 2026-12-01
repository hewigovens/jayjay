use jayjay_core::DiffThemeColors;
use jayjay_core::diff::syntax::SyntaxToken;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SyntaxColors {
    pub(crate) keyword: u32,
    pub(crate) string: u32,
    pub(crate) comment: u32,
    pub(crate) number: u32,
    pub(crate) ty: u32,
    pub(crate) constant: u32,
    pub(crate) property: u32,
    pub(crate) escape: u32,
    pub(crate) tag: u32,
}

impl SyntaxColors {
    pub(crate) fn of(diff: &DiffThemeColors) -> Self {
        Self {
            keyword: diff.tok_keyword,
            string: diff.tok_string,
            comment: diff.tok_comment,
            number: diff.tok_number,
            ty: diff.tok_type,
            constant: diff.tok_constant,
            property: diff.tok_property,
            escape: diff.tok_escape,
            tag: diff.tok_tag,
        }
    }

    pub(crate) fn color(&self, token: SyntaxToken) -> Option<u32> {
        match token {
            SyntaxToken::Keyword | SyntaxToken::Operator => Some(self.keyword),
            SyntaxToken::StringLit => Some(self.string),
            SyntaxToken::Escape => Some(self.escape),
            SyntaxToken::Comment => Some(self.comment),
            SyntaxToken::Number => Some(self.number),
            SyntaxToken::Constant => Some(self.constant),
            SyntaxToken::Type | SyntaxToken::Function | SyntaxToken::Attribute => Some(self.ty),
            SyntaxToken::Property | SyntaxToken::Section => Some(self.property),
            SyntaxToken::Tag => Some(self.tag),
            SyntaxToken::Plain | SyntaxToken::Variable | SyntaxToken::Punctuation => None,
        }
    }
}
