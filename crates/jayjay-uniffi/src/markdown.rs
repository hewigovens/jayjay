#[uniffi::export]
fn render_markdown_html(markdown: String) -> String {
    jayjay_markdown::render_markdown_html(&markdown)
}

#[uniffi::export]
fn render_markdown_diff_html(old_markdown: String, new_markdown: String) -> String {
    jayjay_markdown::render_markdown_diff_html(&old_markdown, &new_markdown)
}
