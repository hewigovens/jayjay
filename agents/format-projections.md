# Format Projections Guide

Load this file before adding or changing projected file formats.

## Pipeline

The projection pipeline is:

```text
repo blob bytes -> projection -> jj-diff -> renderer
```

Format adapters live in `jayjay-core` beside diff materialization. `jj-diff` stays the plain text diff/highlight engine. Both desktop shells (SwiftUI via UniFFI and GPUI via `shell/gpui/src/diff/projection.rs`) decide whether the user sees raw source text or the processed rich preview.

## Behavior Matrix

| File shape | Projection availability | Default view | Rich preview behavior |
| --- | --- | --- | --- |
| Machine-format text source, projection available | `.ipynb`, `.sarif`, `.sarif.json` | Processed content | SARIF opens rendered and its header icon switches to source. A notebook opens as a text diff of its projected Markdown, because the rendered view hides what changed; Preview and Source header buttons switch to either view. |
| Readable text source, projection available | `.csv`, `.tsv` | Raw source diff | Header icon switches to processed content, then back to source. |
| Binary source, projection available | Binary `.plist`, zip archives | Processed content | Banner explains the binary file is previewed as text; no separate rich toggle is needed. |
| SVG | SVG files | Rendered before and after | No projection button. Header icon switches to source. Stays on source when the file has review notes, or when a side has conflict markers or no `<svg` tag. |
| Text source, no useful projection | Markdown files, HTML files, plain XML `.plist`, normal code/data | Raw source diff | No projection button. Markdown renders in JayJay; HTML can open the working-copy file in the default app so relative CSS and images work, and SwiftUI additionally offers an inline sandboxed preview alongside that external-open action. |
| Projection parse fails | Any projected format | Raw source if possible, otherwise binary placeholder | Surface diagnostics in the projection banner; do not block the source diff. |

## Current Formats

| Format | Raw bytes on disk | Processed content | Render kind | Default |
| --- | --- | --- | --- | --- |
| `.ipynb` | Notebook JSON | Markdown with markdown/code/raw cells | Markdown | Processed text diff |
| `.csv`, `.tsv` | Delimited text | Escaped Markdown table | Table | Raw |
| `.sarif`, `.sarif.json` | SARIF JSON | Markdown report summary | Markdown | Rendered |
| Binary `.plist` | Binary property list | Sorted XML property list | Text | Processed |
| Plain XML `.plist` | XML property list | None | Text | Raw |
| `.zip`, `.jar`, `.war`, `.ear`, `.aar`, `.apk`, `.ipa`, `.whl`, `.nupkg`, `.vsix`, `.xpi`, `.epub` | Zip archive | One `crc32  size  path` line per file, sorted by path | Text | Processed |

## Source And External Previews

Markdown (`.md`, `.markdown`), SVG (`.svg`), and HTML (`.html`, `.htm`) are not projections. Markdown and HTML stay raw by default, and Markdown uses a header preview button to render the post-change content in JayJay. SVG opens rendered, showing both sides. HTML uses a header external-open button for working-copy files that exist on disk, delegating rendering to the user's default app so linked CSS, images, fonts, and browser security policy behave like a normal local file.

SwiftUI also offers an inline HTML preview button (same on-disk-file requirement as external-open) that renders the file through the sandboxed `PreviewWebView`/`RepoPreviewSchemeHandler` used for Markdown, loading the actual file as the main document rather than diff content, with content JavaScript disabled and a help-text hint when the file contains `<script>`. External-open remains available alongside it for HTML that needs real script execution. This inline preview is SwiftUI-only by design; GPUI keeps external-open only (see [Platform Differences and Remaining Gaps](shell-parity.md)).

## Implementation Rules

1. Path matching is only a cheap affordance for the file list. Byte-aware `matches_input` must clear ambiguous projections, such as plain XML plist files or a Git LFS pointer with an archive extension.
2. On desktop shells, if the raw file is readable text, the default view is raw source and processed content is opt-in through the rich preview button; auto-open a preview only when it shows at least as much as the source, or when the source is a machine format nobody reviews line by line. The desktop default views live in `ProjectionView::default_for`, consumed by SwiftUI through UniFFI and by GPUI directly. In the read-only web viewer (`jj-diff-web` / `@jayjay/review-web`), Markdown (`.md`, `.markdown`) and delimited tables (`.csv`, `.tsv`) additionally auto-open in rendered preview when post-change content is non-empty, with a header toggle back to raw source diff.
3. If the raw file is binary and projection produces useful text, the default view can be processed with a banner that explains what is happening.
4. Projection metadata must include plugin id, plugin version, mode, render kind, and virtual path. Cache keys and review identity must distinguish raw and processed modes.
5. Projection failures should degrade to raw content or a binary placeholder with diagnostics. They should not make the whole file diff unusable.
6. Switching raw/processed for the same file should keep the current rendered diff visible until replacement content is ready. Switching to a different file resets rich-preview state so one file's processed view does not become another file's default.
7. Keep v1 static and narrow: no dynamic plugin ABI, no projected diff editing, and no virtual file tree formats such as XLSX/DOCX/ZIP until the product behavior is designed. The archive listing reads only the zip central directory and never decompresses or opens an entry.
8. Per-file diff stats count the effective display mode: processed for formats that open processed by default (binary plists, notebooks, SARIF), raw otherwise.
