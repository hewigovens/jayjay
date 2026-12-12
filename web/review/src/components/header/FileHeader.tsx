/** @jsxRuntime automatic */
import type { Labels } from "../../model/diff";
import { isImagePath, type FilePreview, type FileSummary, type FileView } from "../../model/review";
import { MiddlePath } from "../files/MiddlePath";
import { ReviewToggle } from "../files/ReviewToggle";
import { ReviewStateIcon } from "../files/ReviewStateIcon";
import { SetiIcon } from "../files/SetiIcon";
import { ChevronIcon, PreviewIcon, SourceIcon } from "../icons";
import { CopyButton } from "./CopyButton";
import { DiffStats } from "./DiffStats";
import { ImageModeButtons } from "./ImageModeButtons";

export function FileHeader({
  file,
  labels,
  disabled,
  toggleReviewed,
  open = false,
  marks,
  fold,
  preview,
  onView,
  images = false,
}: {
  file: FileSummary;
  labels: Labels;
  disabled: boolean;
  toggleReviewed: () => void;
  /** The open file's heading, whose Reviewed checkbox is labelled. */
  open?: boolean;
  marks: boolean;
  /** A chevron that folds the file's diff in the one-list layout. */
  fold?: { folded: boolean; toggle: () => void };
  preview?: FilePreview;
  onView?: (view: FileView) => void;
  /** The backend serves pictures, so a changed image file offers its comparison modes. */
  images?: boolean;
}) {
  const kind = file.kind ?? "modified";
  const projection = preview?.projection;
  const canToggleProjection =
    projection && !projection.opensAutomatically && projection.diagnostics.length === 0;
  return (
    <div className="jj-pane-heading jj-file-heading">
      <div className="jj-file-title">
        {fold && (
          <button
            className="jj-tool jj-fold-toggle"
            aria-expanded={!fold.folded}
            aria-label={`${fold.folded ? labels.expandFile : labels.collapseFile}: ${file.path}`}
            title={fold.folded ? labels.expandFile : labels.collapseFile}
            onClick={fold.toggle}
          >
            <ChevronIcon open={!fold.folded} />
          </button>
        )}
        <SetiIcon icon={file.icon} />
        {file.oldPath && (
          <>
            <MiddlePath path={file.oldPath} className="jj-old-path" />
            <span aria-hidden="true">→</span>
          </>
        )}
        <h2>
          <MiddlePath path={file.path} />
        </h2>
        <CopyButton value={file.path} label={labels.copyPath} />
        <span className={`jj-kind-pill jj-${kind}`}>{labels[`kind.${kind}`]}</span>
        <DiffStats added={file.added} removed={file.removed} />
      </div>
      <div className="jj-header-actions">
        {images &&
          !fold?.folded &&
          kind !== "added" &&
          kind !== "removed" &&
          isImagePath(file.path) && <ImageModeButtons labels={labels} />}
        {onView && preview?.isMarkdown && (
          <button
            className={`jj-header-action ${preview.view === "rendered" ? "jj-active" : ""}`}
            aria-pressed={preview.view === "rendered"}
            title={
              preview.view === "rendered" ? labels.showSourceDiff : labels.showRenderedMarkdown
            }
            disabled={disabled}
            onClick={() => onView(preview.view === "rendered" ? "source" : "rendered")}
          >
            <PreviewIcon />
            <span className="jj-label">{labels.preview}</span>
          </button>
        )}
        {onView && preview && canToggleProjection && (
          <>
            <button
              className={`jj-header-action ${preview.view === "rendered" ? "jj-active" : ""}`}
              aria-pressed={preview.view === "rendered"}
              title={preview.view === "rendered" ? projection.activeHelp : projection.help}
              disabled={disabled}
              onClick={() =>
                onView(
                  preview.view === "rendered"
                    ? projection.showsSourceToggle
                      ? "diff"
                      : "source"
                    : "rendered",
                )
              }
            >
              <PreviewIcon />
              <span className="jj-label">{labels.preview}</span>
            </button>
            {projection.showsSourceToggle && (
              <button
                className={`jj-header-action ${preview.view === "source" ? "jj-active" : ""}`}
                aria-pressed={preview.view === "source"}
                title={preview.view === "source" ? projection.activeHelp : labels.showSourceDiff}
                disabled={disabled}
                onClick={() => onView(preview.view === "source" ? "diff" : "source")}
              >
                <SourceIcon />
                <span className="jj-label">{labels.source}</span>
              </button>
            )}
          </>
        )}
        {open
          ? marks && (
              <label
                className={`jj-header-action jj-review-action ${file.review === "reviewed" ? "jj-active" : ""}`}
              >
                <input
                  type="checkbox"
                  checked={file.review === "reviewed"}
                  disabled={disabled}
                  aria-label={labels.markReviewed}
                  onChange={toggleReviewed}
                />
                <ReviewStateIcon
                  state={file.review === "reviewed" ? "reviewed" : "unreviewed"}
                  size={14}
                />
                <span className="jj-label">{labels.reviewed}</span>
              </label>
            )
          : marks && (
              <ReviewToggle
                review={file.review}
                path={file.path}
                labels={labels}
                disabled={disabled}
                toggle={toggleReviewed}
              />
            )}
      </div>
    </div>
  );
}
