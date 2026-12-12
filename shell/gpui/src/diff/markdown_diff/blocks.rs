use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ObjectFit, ParentElement,
    Pixels, SharedString, StatefulInteractiveElement, Styled, StyledImage, Window, div, px, rgb,
};
use std::sync::Arc;

use jayjay_markdown::{
    MarkdownBlock, MarkdownChangeKind, MarkdownDiffDocument, MarkdownDiffSection,
    MarkdownImageAlign, MarkdownListItem,
};

use crate::app::fonts::CodeText as _;
use crate::app::theme::{Theme, ui_size};
use crate::repo::window::{MarkdownExpandedSections, RepoWindow};
use crate::ui::scoped_image::ScopedImage;

use super::images::{MarkdownImages, ResolvedImage};
use super::table::{table_block, table_diff_block};

const DOCUMENT_PADDING_X: f32 = 18.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MarkdownDocumentStyle {
    Markdown,
    TableProjection,
}

impl MarkdownDocumentStyle {
    pub(super) fn is_table_projection(self) -> bool {
        self == Self::TableProjection
    }
}

pub(super) struct MarkdownRenderContext<'a> {
    pub(super) document: &'a Arc<MarkdownDiffDocument>,
    pub(super) expanded: &'a MarkdownExpandedSections,
    pub(super) style: MarkdownDocumentStyle,
    pub(super) available_width: Option<Pixels>,
    pub(super) images: &'a MarkdownImages<'a>,
    pub(super) theme: &'a Theme,
    pub(super) window: &'a Window,
}

impl MarkdownRenderContext<'_> {
    pub(super) fn is_expanded(&self, key: (usize, Option<usize>)) -> bool {
        self.expanded.is_expanded(self.document, key)
    }
}

pub(super) fn markdown_document(
    document: &Arc<MarkdownDiffDocument>,
    render: &MarkdownRenderContext<'_>,
    cx: &Context<RepoWindow>,
) -> AnyElement {
    let t = render.theme;
    let mut col = div()
        .debug_selector(|| "markdown-document".to_owned())
        .flex()
        .flex_col()
        // flex_none keeps the document at natural height inside the scroll column so long content overflows and scrolls instead of being shrunk to fit.
        .flex_none()
        .w_full()
        .text_color(rgb(t.fg));
    if render.style.is_table_projection() {
        col = col.px(ui_size(22.)).py(ui_size(18.));
    } else {
        col = col
            .gap(ui_size(10.))
            .px(px(t.scaled_font_size(DOCUMENT_PADDING_X)))
            .py(ui_size(16.));
    }

    render.images.sync(document);
    if document.is_empty() {
        col = col.child(
            div()
                .text_size(ui_size(13.))
                .text_color(rgb(t.fg_dim))
                .child(jayjay_i18n::diff::empty_markdown()),
        );
    }

    for (section_idx, section) in document.sections().iter().enumerate() {
        col = col.child(section_element(section_idx, section, render, cx));
    }
    col.into_any_element()
}

fn section_element(
    section_idx: usize,
    section: &MarkdownDiffSection,
    render: &MarkdownRenderContext<'_>,
    cx: &Context<RepoWindow>,
) -> AnyElement {
    match section {
        MarkdownDiffSection::Block { kind, block } => {
            let inner_width = match kind {
                MarkdownChangeKind::Context => render.available_width,
                MarkdownChangeKind::Added | MarkdownChangeKind::Removed => inset_width(
                    render.available_width,
                    px(2.) + ui_size(20.).to_pixels(render.window.rem_size()),
                ),
            };
            let content = block_element(
                block,
                render.style,
                inner_width,
                render.images,
                render.theme,
                render.window,
            );
            wrap_change_kind(*kind, content, render.theme)
        }
        MarkdownDiffSection::Table { rows } => table_diff_block(section_idx, rows, render, cx),
        MarkdownDiffSection::Collapsed { blocks } => {
            collapsed_section_element(section_idx, blocks, render, cx)
        }
    }
}

fn wrap_change_kind(kind: MarkdownChangeKind, content: AnyElement, t: &Theme) -> AnyElement {
    match kind {
        MarkdownChangeKind::Context => content,
        MarkdownChangeKind::Added => div()
            .debug_selector(|| "markdown-diff-added".to_owned())
            .w_full()
            .border_l_2()
            .border_color(rgb(t.diff_gutter_added_fg))
            .bg(rgb(t.diff_added_bg))
            .rounded_sm()
            .px(ui_size(10.))
            .py(ui_size(6.))
            .child(content)
            .into_any_element(),
        MarkdownChangeKind::Removed => div()
            .debug_selector(|| "markdown-diff-removed".to_owned())
            .w_full()
            .border_l_2()
            .border_color(rgb(t.diff_gutter_removed_fg))
            .bg(rgb(t.diff_removed_bg))
            .rounded_sm()
            .px(ui_size(10.))
            .py(ui_size(6.))
            .child(content)
            .into_any_element(),
    }
}

fn collapsed_section_element(
    section_idx: usize,
    blocks: &[MarkdownBlock],
    render: &MarkdownRenderContext<'_>,
    cx: &Context<RepoWindow>,
) -> AnyElement {
    let t = render.theme;
    let is_expanded = render.is_expanded((section_idx, None));
    let summary = jayjay_i18n::diff::unchanged_sections(blocks.len() as i64);
    let prefix = if is_expanded { "▾ " } else { "▸ " };
    let header = div()
        .id(("markdown-collapsed-section", section_idx))
        .debug_selector(|| "markdown-diff-collapsed".to_owned())
        .flex()
        .items_center()
        .min_h(ui_size(24.))
        .px(ui_size(10.))
        .py(ui_size(4.))
        .cursor_pointer()
        .text_size(ui_size(12.))
        .text_color(rgb(t.fg_dim))
        .hover(|s| s.text_color(rgb(t.fg)))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.toggle_markdown_collapsed((section_idx, None), cx);
        }))
        .child(SharedString::from(format!("{prefix}{summary}")));

    let mut container = div()
        .flex()
        .flex_col()
        .w_full()
        .border_1()
        .border_color(rgb(t.border))
        .rounded_sm()
        .bg(rgb(t.row_alt_bg))
        .child(header);

    if is_expanded {
        let inner_width = inset_width(
            render.available_width,
            px(2.) + ui_size(24.).to_pixels(render.window.rem_size()),
        );
        let mut body = div()
            .flex()
            .flex_col()
            .gap(ui_size(10.))
            .border_t_1()
            .border_color(rgb(t.border))
            .bg(rgb(t.detail_bg))
            .px(ui_size(12.))
            .py(ui_size(10.));
        for block in blocks {
            body = body.child(block_element(
                block,
                render.style,
                inner_width,
                render.images,
                t,
                render.window,
            ));
        }
        container = container.child(body);
    }

    container.into_any_element()
}

fn inset_width(available_width: Option<Pixels>, inset: Pixels) -> Option<Pixels> {
    available_width.map(|width| (width - inset).max(px(1.)))
}

fn block_element(
    block: &MarkdownBlock,
    style: MarkdownDocumentStyle,
    available_width: Option<Pixels>,
    images: &MarkdownImages<'_>,
    t: &Theme,
    window: &Window,
) -> AnyElement {
    match block {
        MarkdownBlock::Heading { level, text } => heading_block(*level, text, t),
        MarkdownBlock::Paragraph(text) => paragraph_block(text, t),
        MarkdownBlock::CodeBlock { language, text } => code_block(language.as_deref(), text, t),
        MarkdownBlock::Mermaid(diagram) => {
            let natural_width = diagram.width as f32 * t.scaled_code_font_size(16.) / 16.;
            let width = available_width
                .map(|width| f32::from(width) - 2. * t.scaled_font_size(DOCUMENT_PADDING_X))
                .unwrap_or(natural_width)
                .max(1.)
                .min(natural_width);
            div()
                .id(("markdown-mermaid", diagram.index))
                .w(px(width))
                .h(px(width * diagram.height as f32 / diagram.width as f32))
                .debug_selector(|| "markdown-mermaid".to_owned())
                .child(crate::diff::svg_preview::mermaid_preview(
                    diagram.clone(),
                    t,
                ))
                .into_any_element()
        }
        MarkdownBlock::Image {
            source, alt, align, ..
        } => image_block(
            source,
            alt,
            *align,
            images.resolve(source),
            available_width,
            t,
        ),
        MarkdownBlock::BlockQuote(text) => quote_block(text, t),
        MarkdownBlock::List { start, items } => list_block(*start, items, t),
        MarkdownBlock::Table { rows } => table_block(rows, style, available_width, t, window),
        MarkdownBlock::Rule => div()
            .h(px(1.))
            .w_full()
            .bg(rgb(t.border))
            .into_any_element(),
    }
}

fn image_block(
    source: &str,
    alt: &str,
    align: MarkdownImageAlign,
    resolved: Option<ResolvedImage>,
    available_width: Option<Pixels>,
    t: &Theme,
) -> AnyElement {
    let mut wrapper = div().flex().w_full();
    if align == MarkdownImageAlign::Center {
        wrapper = wrapper.justify_center();
    }
    let label = source_label(source);
    let Some(image) = resolved else {
        return wrapper
            .child(
                image_placeholder(label, alt, t)
                    .debug_selector(|| format!("markdown-image-placeholder:{source}")),
            )
            .into_any_element();
    };
    let fallback = {
        let (label, alt, t) = (label.to_owned(), alt.to_owned(), t.clone());
        move || image_placeholder(&label, &alt, &t).into_any_element()
    };
    let max_width = available_width
        .map(|width| width - px(2. * t.scaled_font_size(DOCUMENT_PADDING_X)))
        .filter(|width| *width > px(0.));
    let element = ScopedImage::new(image.source, |element| {
        let element = element
            .debug_selector(|| format!("markdown-image:{source}"))
            .object_fit(ObjectFit::ScaleDown)
            .with_fallback(fallback);
        match (image.size, max_width) {
            (Some(natural), Some(max_width)) if natural.width > max_width => {
                element.w(max_width).h(px(
                    f32::from(natural.height) * f32::from(max_width) / f32::from(natural.width)
                ))
            }
            (Some(natural), _) => element.w(natural.width).h(natural.height),
            (None, Some(max_width)) => element.max_w(max_width),
            (None, None) => element,
        }
    });
    wrapper.child(element).into_any_element()
}

/// A data URI can run to megabytes; the placeholder shows only its media type.
fn source_label(source: &str) -> &str {
    source
        .starts_with("data:")
        .then(|| source.split_once(',').map(|(head, _)| head))
        .flatten()
        .unwrap_or(source)
}

fn image_placeholder(source: &str, alt: &str, t: &Theme) -> gpui::Div {
    let label = if alt.is_empty() {
        jayjay_i18n::diff::image()
    } else {
        alt.to_owned()
    };
    div()
        .flex()
        .flex_col()
        .gap(ui_size(4.))
        .max_w(ui_size(420.))
        .rounded_sm()
        .border_1()
        .border_color(rgb(t.border))
        .bg(rgb(t.header_bg))
        .px(ui_size(10.))
        .py(ui_size(8.))
        .child(
            div()
                .text_size(ui_size(12.))
                .line_height(ui_size(18.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(t.fg))
                .child(SharedString::from(label.to_owned())),
        )
        .child(
            div()
                .code_text(10., t)
                .line_height(px(t.scaled_code_font_size(14.)))
                .text_color(rgb(t.fg_dim))
                .child(SharedString::from(source.to_owned())),
        )
}

fn heading_block(level: u8, text: &str, t: &Theme) -> AnyElement {
    let (size, weight) = match level {
        1 => (22., FontWeight::BOLD),
        2 => (18., FontWeight::SEMIBOLD),
        3 => (15., FontWeight::SEMIBOLD),
        _ => (13., FontWeight::SEMIBOLD),
    };
    let mut el = div()
        .text_size(ui_size(size))
        .line_height(ui_size(size + 5.))
        .font_weight(weight)
        .text_color(rgb(t.fg))
        .child(SharedString::from(text.to_owned()));
    if level <= 2 {
        el = el.pb(ui_size(4.)).border_b_1().border_color(rgb(t.border));
    }
    el.into_any_element()
}

fn paragraph_block(text: &str, t: &Theme) -> AnyElement {
    div()
        .text_size(ui_size(13.))
        .line_height(ui_size(20.))
        .text_color(rgb(t.fg))
        .child(SharedString::from(text.to_owned()))
        .into_any_element()
}

fn quote_block(text: &str, t: &Theme) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .items_start()
        .gap(ui_size(10.))
        .px(ui_size(10.))
        .py(ui_size(8.))
        .rounded_sm()
        .bg(rgb(t.header_bg))
        .child(
            div()
                .w(px(3.))
                .h_full()
                .min_h(ui_size(20.))
                .rounded_sm()
                .bg(rgb(t.border)),
        )
        .child(
            div()
                .flex_1()
                .text_size(ui_size(13.))
                .line_height(ui_size(20.))
                .text_color(rgb(t.fg_dim))
                .child(SharedString::from(text.to_owned())),
        )
        .into_any_element()
}

fn code_block(language: Option<&str>, text: &str, t: &Theme) -> AnyElement {
    let mut frame = div()
        .flex()
        .flex_col()
        .rounded_sm()
        .border_1()
        .border_color(rgb(t.border))
        .bg(rgb(t.header_bg));

    if let Some(language) = language {
        frame = frame.child(
            div()
                .px(ui_size(10.))
                .py(ui_size(5.))
                .border_b_1()
                .border_color(rgb(t.border))
                .code_text(10., t)
                .text_color(rgb(t.fg_dim))
                .child(SharedString::from(language.to_owned())),
        );
    }

    frame
        .child(
            div()
                .px(ui_size(10.))
                .py(ui_size(8.))
                .code_text(12., t)
                .line_height(px(t.scaled_code_font_size(18.)))
                .text_color(rgb(t.fg))
                .child(SharedString::from(text.to_owned())),
        )
        .into_any_element()
}

fn list_block(start: Option<u64>, items: &[MarkdownListItem], t: &Theme) -> AnyElement {
    let mut list = div().flex().flex_col().gap(ui_size(4.));
    for (index, item) in items.iter().enumerate() {
        list = list.child(list_item(start, index, item, t));
    }
    list.into_any_element()
}

fn list_item(start: Option<u64>, index: usize, item: &MarkdownListItem, t: &Theme) -> AnyElement {
    let marker = match item.checked {
        Some(true) => "[x]".to_owned(),
        Some(false) => "[ ]".to_owned(),
        None => start
            .map(|start| format!("{}.", start + index as u64))
            .unwrap_or_else(|| "-".to_owned()),
    };
    div()
        .flex()
        .flex_row()
        .items_start()
        .gap(ui_size(8.))
        .child(
            div()
                .w(ui_size(28.))
                .code_text(12., t)
                .line_height(ui_size(20.))
                .text_color(rgb(t.fg_dim))
                .child(SharedString::from(marker)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(ui_size(13.))
                .line_height(ui_size(20.))
                .text_color(rgb(t.fg))
                .child(SharedString::from(item.text.clone())),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use gpui::{
        Context, InteractiveElement, IntoElement, ParentElement, Render, Styled, VisualTestContext,
        Window, div, px, size,
    };

    use super::code_block;
    use crate::app::config::AppConfig;
    use crate::app::theme::Theme;

    struct CodeBlockHost(Theme);

    impl Render for CodeBlockHost {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().flex().flex_col().items_start().child(
                div()
                    .id("code-block")
                    .debug_selector(|| "code-block".to_owned())
                    .child(code_block(None, "one\ntwo\nthree", &self.0)),
            )
        }
    }

    #[gpui::test]
    fn code_block_lines_fit_the_code_size_when_interface_text_is_smaller(
        cx: &mut gpui::TestAppContext,
    ) {
        let theme = Theme::light().with_typography(&AppConfig {
            interface_font_size: Some(AppConfig::MIN_FONT_SIZE),
            code_font_size: AppConfig::MAX_FONT_SIZE,
            ..Default::default()
        });
        let (_, cx) = cx.add_window_view(|_, _| CodeBlockHost(theme));
        let cx: &mut VisualTestContext = cx;
        cx.simulate_resize(size(px(600.), px(400.)));
        cx.run_until_parked();
        let block = cx.debug_bounds("code-block").expect("code block bounds");
        let min_line_height = AppConfig::MAX_FONT_SIZE * 1.25;
        assert!(
            block.size.height >= px(3. * min_line_height),
            "three {}px lines need more than {:?}",
            AppConfig::MAX_FONT_SIZE,
            block.size.height
        );
    }
}
