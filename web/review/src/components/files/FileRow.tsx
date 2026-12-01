/** @jsxRuntime automatic */
import type { CSSProperties, MouseEvent, KeyboardEvent } from "react";
import type { Labels } from "../../model/diff";
import type { FileSummary } from "../../model/review";
import { KindBadge } from "./KindBadge";
import { MiddlePath } from "./MiddlePath";
import { ReviewToggle } from "./ReviewToggle";
// Opens a row's context menu on right click, the Menu key, or ⌃Return, as the desktop app does.
export type RowMenu = (
  path: string,
  files: number[],
) => {
  onContextMenu: (event: MouseEvent) => void;
  onKeyDown: (event: KeyboardEvent) => void;
};

export interface FileRowControls {
  selected: number;
  disabled: boolean;
  labels: Labels;
  select: (index: number) => void;
  toggle: (files: number[]) => void;
  mark: (index: number, row: HTMLElement) => void;
  menu: RowMenu;
  marks: boolean;
}

export function FileRow({
  file,
  index,
  name,
  folder,
  depth,
  selected,
  disabled,
  labels,
  select,
  toggle,
  mark,
  menu,
  marks,
}: FileRowControls & {
  file: FileSummary;
  index: number;
  name: string;
  folder: string;
  depth: number;
}) {
  const kind = file.kind ?? "modified";
  const shownPath = file.oldPath ? `${file.oldPath} → ${file.path}` : file.path;
  return (
    <div
      className={`jj-file-row ${marks ? `jj-${file.review}` : ""} ${selected === index ? "jj-selected" : ""}`}
      style={{ "--jj-row-indent": `${8 + depth * 12}px` } as CSSProperties}
      {...menu(file.path, [index])}
    >
      {/* Safari leaves a clicked button unfocused, and Space needs it focused. */}
      <button
        className="jj-file-select"
        data-file={index}
        aria-current={selected === index ? "true" : undefined}
        aria-label={file.path}
        aria-description={labels[`kind.${kind}`]}
        aria-keyshortcuts="Space J K N P"
        title={marks ? `${shownPath} · ${labels[file.review]}` : shownPath}
        onClick={(event) => {
          event.currentTarget.focus();
          select(index);
        }}
        onKeyDown={(event) => {
          if (event.key !== " " || !marks) return;
          event.preventDefault();
          if (!event.repeat && !disabled) mark(index, event.currentTarget);
        }}
      >
        <KindBadge kind={kind} label={labels[`kind.${kind}`]} />
        <span className="jj-file-text">
          <span className="jj-file-name">
            {name}
            {file.noteCount > 0 && (
              <span className="jj-note-count" title={labels.notes}>
                {file.noteCount}
              </span>
            )}
          </span>
          {file.oldPath ? (
            <span className="jj-file-path">
              <MiddlePath path={file.oldPath} className="jj-old-path" />
              <span aria-hidden="true">→</span>
              <MiddlePath path={file.path} />
            </span>
          ) : (
            folder && (
              <span className="jj-file-path">
                <MiddlePath path={folder} />
              </span>
            )
          )}
        </span>
      </button>
      {marks && (
        <ReviewToggle
          review={file.review}
          path={file.path}
          labels={labels}
          disabled={disabled}
          toggle={() => toggle([index])}
        />
      )}
    </div>
  );
}
