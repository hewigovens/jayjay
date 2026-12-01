/** @jsxRuntime automatic */
import type { FileColumnProps } from "./FileColumn";
import {
  CloseIcon,
  HideReviewedIcon,
  KeyboardIcon,
  ListIcon,
  OneListIcon,
  ReviewModeIcon,
  SearchIcon,
  TreeIcon,
} from "../icons";
import { ToolButton } from "../ToolButton";

export function FileTools({
  overview,
  notes,
  marks,
  labels,
  filter,
  setFilter,
  onReviewMode,
  stacked = false,
  onStacked,
  onShowShortcuts,
  tree,
  toggleTree,
  visibleCount,
}: Pick<
  FileColumnProps,
  | "overview"
  | "notes"
  | "marks"
  | "labels"
  | "filter"
  | "setFilter"
  | "onReviewMode"
  | "stacked"
  | "onStacked"
  | "onShowShortcuts"
> & { tree: boolean; toggleTree: () => void; visibleCount: number }) {
  const { searching, text, onlyNotes } = filter;
  const hideReviewed = marks && filter.hideReviewed;
  const activeNotes = overview.notes.filter((note) => !note.note.resolved).length;
  const reviewedCount = overview.files.filter((file) => file.review === "reviewed").length;
  const reviewed = reviewedCount > 0;
  const { counts } = overview;
  const countLabel = text
    ? counts.filtered[visibleCount]
    : marks && reviewed
      ? counts.reviewed
      : counts.files;

  function closeSearch() {
    setFilter({ ...filter, searching: false, text: "" });
  }
  return (
    <>
      <div className="jj-pane-heading jj-file-tools">
        {notes && (activeNotes > 0 || onlyNotes) && (
          <ToolButton
            className="jj-notes-filter"
            aria-pressed={onlyNotes}
            label={labels.onlyNotes}
            onClick={() => setFilter({ ...filter, onlyNotes: !onlyNotes })}
          >
            {activeNotes}
          </ToolButton>
        )}
        {onReviewMode && (
          <ToolButton
            aria-pressed={marks}
            label={marks ? labels.reviewModeOff : labels.reviewModeOn}
            onClick={onReviewMode}
          >
            <ReviewModeIcon />
          </ToolButton>
        )}
        {marks && (reviewed || hideReviewed) && (
          <ToolButton
            aria-pressed={hideReviewed}
            label={labels.hideReviewedFiles}
            title={hideReviewed ? labels.showingUnreviewed : labels.hideReviewedFiles}
            onClick={() => setFilter({ ...filter, hideReviewed: !hideReviewed })}
          >
            <HideReviewedIcon />
          </ToolButton>
        )}
        <ToolButton
          aria-pressed={tree}
          label={tree ? labels.showingTree : labels.showingFlat}
          onClick={toggleTree}
        >
          {tree ? <TreeIcon /> : <ListIcon />}
        </ToolButton>
        {onStacked && (
          <ToolButton aria-pressed={stacked} label={labels.showAllFileDiffs} onClick={onStacked}>
            <OneListIcon />
          </ToolButton>
        )}
        <ToolButton
          aria-pressed={searching}
          label={labels.filterFiles}
          onClick={() => (searching ? closeSearch() : setFilter({ ...filter, searching: true }))}
        >
          <SearchIcon />
        </ToolButton>
        <span className="jj-file-count" title={marks ? counts.reviewed : undefined}>
          {countLabel}
        </span>
        {onShowShortcuts && (
          <ToolButton label={labels.shortcuts} aria-keyshortcuts="?" onClick={onShowShortcuts}>
            <KeyboardIcon />
          </ToolButton>
        )}
      </div>
      {/* Always 2px tall, so the list does not shift when review mode turns the divider into progress. */}
      <div className="jj-file-progress" aria-hidden="true">
        {marks && overview.files.length > 0 && (
          <div style={{ width: `${(reviewedCount / overview.files.length) * 100}%` }} />
        )}
      </div>
      {searching && (
        <div className="jj-file-filter">
          <input
            type="search"
            autoFocus
            aria-label={labels.filterFiles}
            placeholder={labels.filterFiles}
            value={text}
            onChange={(event) => setFilter({ ...filter, text: event.target.value })}
            onKeyDown={(event) => {
              if (event.key !== "Escape") return;
              // A first Escape only clears the text, so it doesn't also close a dialog around the list.
              if (text) {
                event.preventDefault();
                setFilter({ ...filter, text: "" });
              } else closeSearch();
            }}
          />
          <ToolButton label={labels.cancel} onClick={closeSearch}>
            <CloseIcon />
          </ToolButton>
        </div>
      )}
    </>
  );
}
