import JayJayCore

extension LineSpan {
    var lineNumbers: Range<Int> {
        Int(start) ..< Int(start) + Int(count)
    }
}
