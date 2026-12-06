/** @jsxRuntime automatic */
import type { Labels } from "../../model/diff";
import type { Overview } from "../../model/review";
import { DocumentIcon, ListIcon } from "../icons";

// Joins terminal-wrapped commit message lines into paragraphs, keeping list items, indented lines and blank lines.
export function reflowDescription(text: string): string {
  return text
    .split(/\n\s*\n/)
    .map((paragraph) =>
      paragraph.split("\n").reduce((out, line) => {
        const keep = /^(\s|[-*+] |\d+[.)] )/.test(line);
        return out === "" ? line : keep ? `${out}\n${line}` : `${out} ${line.trim()}`;
      }, ""),
    )
    .join("\n\n");
}

export function ChangeOverview({
  overview,
  labels,
  onClose,
}: {
  overview: Overview;
  labels: Labels;
  onClose?: () => void;
}) {
  return (
    <>
      <div className="jj-pane-heading jj-file-heading jj-overview-heading">
        <div className="jj-file-title">
          <DocumentIcon />
          <h2>{labels.overview}</h2>
        </div>
        {onClose && (
          <div className="jj-header-actions">
            <button
              className="jj-header-action"
              aria-keyshortcuts="Escape"
              title={labels.files}
              onClick={onClose}
            >
              <ListIcon />
              <span className="jj-label">{labels.files}</span>
            </button>
          </div>
        )}
      </div>
      <div className="jj-diff-scroll jj-rich-scroll" tabIndex={0} aria-label={labels.overview}>
        <article className="jj-rich-document">
          {overview.descriptionHtml ? (
            <div
              className="jj-markdown"
              dangerouslySetInnerHTML={{ __html: overview.descriptionHtml }}
            />
          ) : (
            <p className="jj-overview-plain">{reflowDescription(overview.description)}</p>
          )}
        </article>
      </div>
    </>
  );
}
