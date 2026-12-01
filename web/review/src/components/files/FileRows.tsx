/** @jsxRuntime automatic */
import { useMemo, type CSSProperties } from "react";
import { folderReview, type Overview } from "../../model/review";
import { ChevronIcon, FolderIcon } from "../icons";
import { ReviewToggle } from "./ReviewToggle";
import { FileRow, type FileRowControls } from "./FileRow";
function folders(path: string): string[] {
  const result: string[] = [];
  for (let slash = path.indexOf("/"); slash !== -1; slash = path.indexOf("/", slash + 1))
    result.push(path.slice(0, slash));
  return result;
}

/** Tree and flat rows share one component so switching views keeps each file's row mounted. */
export function FileRows({
  overview,
  visible,
  tree,
  collapsed,
  folder,
  controls,
}: {
  overview: Overview;
  visible: Set<number>;
  tree: boolean;
  collapsed: Set<string>;
  folder: (path: string) => void;
  controls: FileRowControls;
}) {
  const { menu: rowMenu, marks, labels, disabled, toggle } = controls;
  const shownFolders = useMemo(
    () => new Set([...visible].flatMap((index) => folders(overview.files[index].path))),
    [overview.files, visible],
  );
  if (!tree)
    return overview.files.map((file, index) =>
      visible.has(index) ? (
        <FileRow
          key={file.path}
          file={file}
          index={index}
          name={file.path.slice(file.path.lastIndexOf("/") + 1)}
          folder={file.path.slice(0, Math.max(file.path.lastIndexOf("/"), 0))}
          depth={0}
          {...controls}
        />
      ) : null,
    );
  return overview.tree.map((entry) => {
    if (folders(entry.path).some((path) => collapsed.has(path))) return null;
    if (entry.file === null) {
      if (!shownFolders.has(entry.path)) return null;
      const open = !collapsed.has(entry.path);
      const inside = [...visible].filter((index) =>
        overview.files[index].path.startsWith(`${entry.path}/`),
      );
      return (
        <div
          className="jj-folder-row"
          key={`dir:${entry.path}`}
          style={{ "--jj-row-indent": `${6 + entry.depth * 12}px` } as CSSProperties}
          {...rowMenu(entry.path, inside)}
        >
          <button
            className="jj-folder-name"
            aria-expanded={open}
            onClick={() => folder(entry.path)}
          >
            <ChevronIcon open={open} />
            <FolderIcon />
            <span>{entry.name}</span>
          </button>
          {marks && (
            <ReviewToggle
              review={folderReview(inside.map((index) => overview.files[index].review))}
              path={entry.path}
              labels={labels}
              disabled={disabled}
              toggle={() => toggle(inside)}
            />
          )}
        </div>
      );
    }
    return visible.has(entry.file) ? (
      <FileRow
        key={entry.path}
        file={overview.files[entry.file]}
        index={entry.file}
        name={entry.name}
        folder={entry.path.slice(0, Math.max(entry.path.lastIndexOf("/"), 0))}
        depth={entry.depth}
        {...controls}
      />
    ) : null;
  });
}
