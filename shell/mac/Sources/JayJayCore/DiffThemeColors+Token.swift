public extension DiffThemeColors {
    /// Nil for a token drawn as the text around it.
    func color(of token: SyntaxToken) -> UInt32? {
        switch token {
            case .keyword, .operator: tokKeyword
            case .stringLit: tokString
            case .escape: tokEscape
            case .comment: tokComment
            case .number: tokNumber
            case .constant: tokConstant
            case .type, .function, .attribute: tokType
            case .property, .section: tokProperty
            case .tag: tokTag
            case .plain, .variable, .punctuation: nil
        }
    }
}
