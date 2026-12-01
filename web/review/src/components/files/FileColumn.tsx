/** @jsxRuntime automatic */
import { useMemo, useState, type ReactNode } from "react";
import type { Labels } from "../../model/diff";
import { folderReview, type Overview } from "../../model/review";
import { ContextMenu, type ContextMenuItem } from "../ContextMenu";
import { toggled } from "../toggled";
import type { RowMenu } from "./FileRow";
import { FileRows } from "./FileRows";
import { FileTools } from "./FileTools";

interface MenuTarget {
  x: number;
  y: number;
  path: string;
  files: number[];
  /** The file's own row, which a mark may unmount. */
  row: HTMLElement | null;
}

interface FileFilter {
  searching: boolean;
  text: string;
  hideReviewed: boolean;
  onlyNotes: boolean;
}

export const noFileFilter: FileFilter = {
  searching: false,
  text: "",
  hideReviewed: false,
  onlyNotes: false,
};

export interface FileColumnProps {
  overview: Overview;
  selected: number;
  disabled: boolean;
  labels: Labels;
  select: (index: number) => void;
  toggle: (files: number[]) => void;
  filter: FileFilter;
  setFilter: (filter: FileFilter) => void;
  onShowShortcuts?: () => void;
  notes?: boolean;
  /** Review mode: off hides the marks and everything that acts on them, and file rows show their kind as a badge. */
  marks?: boolean;
  /** Adds the review mode toggle to the tools. */
  onReviewMode?: () => void;
  stacked?: boolean;
  /** Adds the one-list toggle to the tools. */
  onStacked?: () => void;
  header?: ReactNode;
}

export function FileColumn(props: FileColumnProps) {
  const {
    overview,
    selected,
    disabled,
    labels,
    select,
    toggle,
    filter,
    notes = true,
    marks = true,
    header,
  } = props;
  const [tree, setTree] = useState(() => {
    try {
      return localStorage.getItem("jayjay.review.filesView") !== "list";
    } catch {
      return true;
    }
  });
  function toggleTree() {
    const next = !tree;
    setTree(next);
    try {
      localStorage.setItem("jayjay.review.filesView", next ? "tree" : "list");
    } catch {
      return;
    }
  }
  const { text, onlyNotes } = filter;
  const hideReviewed = marks && filter.hideReviewed;
  const [collapsed, setCollapsed] = useState<Set<string>>(() => new Set());
  const [menu, setMenu] = useState<MenuTarget | null>(null);
  const rowMenu: RowMenu = (path, files) => {
    const open = (row: Element, x: number, y: number) =>
      setMenu({ x, y, path, files, row: row.querySelector<HTMLElement>(".jj-file-select") });
    return {
      onContextMenu: (event) => {
        event.preventDefault();
        // The Menu key reports no pointer position.
        const box = event.currentTarget.getBoundingClientRect();
        if (event.clientX === 0 && event.clientY === 0)
          open(event.currentTarget, box.left + 24, box.bottom);
        else open(event.currentTarget, event.clientX, event.clientY);
      },
      onKeyDown: (event) => {
        if (event.key !== "Enter" || !event.ctrlKey) return;
        event.preventDefault();
        const box = event.currentTarget.getBoundingClientRect();
        open(event.currentTarget, box.left + 24, box.bottom);
      },
    };
  };
  // Built on each render, so the open menu follows a mark made or a load finished meanwhile.
  function menuItems({ path, files, row }: MenuTarget): ContextMenuItem[] {
    const copy = {
      label: labels.copyPath,
      run: () => void navigator.clipboard?.writeText(path).catch(() => undefined),
    };
    if (!marks) return [copy];
    const review = folderReview(files.map((index) => overview.files[index].review));
    return [
      {
        label: labels.markReviewed,
        checked: review === "reviewed" ? true : review === "unreviewed" ? false : "mixed",
        disabled,
        run: () => (row ? mark(files[0], row) : toggle(files)),
      },
      copy,
    ];
  }
  const visible = useMemo(
    () =>
      new Set(
        overview.files.flatMap((file, index) =>
          file.path.toLocaleLowerCase().includes(text.toLocaleLowerCase()) &&
          (!hideReviewed || file.review !== "reviewed") &&
          (!onlyNotes || file.noteCount > 0)
            ? [index]
            : [],
        ),
      ),
    [overview.files, text, hideReviewed, onlyNotes],
  );
  function folder(path: string) {
    setCollapsed((previous) => toggled(previous, path));
  }
  function mark(index: number, row: HTMLElement) {
    // Hiding reviewed files unmounts this row, which would drop focus to the page.
    if (hideReviewed && overview.files[index].review !== "reviewed") {
      const list = row.closest<HTMLElement>(".jj-file-rows");
      const rows = [...(list?.querySelectorAll<HTMLElement>(".jj-file-select") ?? [])];
      const at = rows.indexOf(row);
      (rows[at + 1] ?? rows[at - 1] ?? list)?.focus();
    }
    toggle([index]);
  }

  const controls = { selected, disabled, labels, select, toggle, mark, menu: rowMenu, marks };
  return (
    <aside className="jj-file-column" aria-label={labels.files}>
      {header}
      <FileTools
        {...props}
        notes={notes}
        marks={marks}
        tree={tree}
        toggleTree={toggleTree}
        visibleCount={visible.size}
      />
      <div className="jj-file-rows" tabIndex={-1}>
        {visible.size === 0 && (
          <p className="jj-notice">
            {text
              ? labels.noMatchingFiles
              : overview.files.length
                ? labels.allFilesHidden
                : labels.noChangedFiles}
          </p>
        )}
        <FileRows
          overview={overview}
          visible={visible}
          tree={tree}
          collapsed={collapsed}
          folder={folder}
          controls={controls}
        />
      </div>
      {menu && menu.files.every((index) => index < overview.files.length) && (
        <ContextMenu
          x={menu.x}
          y={menu.y}
          label={menu.path}
          items={menuItems(menu)}
          onClose={() => setMenu(null)}
        />
      )}
    </aside>
  );
}
