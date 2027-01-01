use jayjay_core::diff::{
    ColumnCount, ColumnPosition, ColumnSpan, LineCount, LinePosition, LineSpan,
};

// Swift counts lines and columns from one, like the numbers it draws.
uniffi::custom_type!(LinePosition, u32, {
    remote,
    lower: |line| line.number(),
    try_lift: |number| LinePosition::from_number(number)
        .ok_or_else(|| uniffi::deps::anyhow::anyhow!("line numbers start at 1")),
});

uniffi::custom_type!(ColumnPosition, u32, {
    remote,
    lower: |column| column.number(),
    try_lift: |number| ColumnPosition::from_number(number)
        .ok_or_else(|| uniffi::deps::anyhow::anyhow!("column numbers start at 1")),
});

uniffi::custom_type!(LineCount, u32, {
    remote,
    lower: |lines| lines.get(),
    try_lift: |count| Ok(LineCount::new(count)),
});

uniffi::custom_type!(ColumnCount, u32, {
    remote,
    lower: |columns| columns.get(),
    try_lift: |count| Ok(ColumnCount::new(count)),
});

/// `LineSpan` as Swift builds and reads it, because UniFFI records need public fields.
#[derive(uniffi::Record)]
pub struct LineSpanFields {
    pub start: LinePosition,
    pub count: LineCount,
}

uniffi::custom_type!(LineSpan, LineSpanFields, {
    remote,
    lower: |span| LineSpanFields { start: span.start(), count: span.count() },
    try_lift: |span| {
        LineSpan::new(span.start, span.count)
            .ok_or_else(|| uniffi::deps::anyhow::anyhow!("the lines run past the last one"))
    },
});

/// `ColumnSpan` for Swift, with public fields like `LineSpanFields`.
#[derive(uniffi::Record)]
pub struct ColumnSpanFields {
    pub start: ColumnPosition,
    pub count: ColumnCount,
}

uniffi::custom_type!(ColumnSpan, ColumnSpanFields, {
    remote,
    lower: |span| ColumnSpanFields { start: span.start(), count: span.count() },
    try_lift: |span| {
        ColumnSpan::new(span.start, span.count)
            .ok_or_else(|| uniffi::deps::anyhow::anyhow!("the columns end past the last one"))
    },
});
