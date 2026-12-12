/** @jsxRuntime automatic */
import type { CSSProperties, ReactNode, RefObject } from "react";
import type { ReviewResult, FileSummary } from "../../model/review";
import type { Labels } from "../../model/diff";
import type { useLoadedSections } from "../../hooks/useLoadedSections";
import type { useFolding } from "../../hooks/useFolding";
import { LazySection } from "../LazySection";
import { FileHeader } from "../header/FileHeader";

interface StackedSectionsProps {
  files: FileSummary[];
  sections: ReturnType<typeof useLoadedSections>;
  folding: ReturnType<typeof useFolding>;
  sectionList: RefObject<HTMLDivElement | null>;
  compact: boolean;
  labels: Labels;
  reviewMode: boolean;
  images: boolean;
  disabled: boolean;
  toggleFiles: (files: number[]) => void;
  diffPane: (index: number, data: ReviewResult, stale?: boolean) => ReactNode;
}
export function StackedSections({
  files,
  sections: { cacheKey, loaded, failed, load, setView },
  folding: { folded, toggleFold },
  sectionList,
  compact,
  labels,
  reviewMode,
  images,
  disabled,
  toggleFiles,
  diffPane,
}: StackedSectionsProps) {
  return (
    <>
      {files.map((entry, index) => {
        const section = loaded.get(entry.path);
        const current = section?.key === cacheKey;
        return (
          <LazySection
            key={entry.path}
            index={index}
            version={cacheKey}
            root={compact ? undefined : sectionList}
            loaded={current || folded(entry)}
            load={load}
          >
            <FileHeader
              file={entry}
              labels={labels}
              marks={reviewMode}
              disabled={disabled}
              toggleReviewed={() => toggleFiles([index])}
              fold={{ folded: folded(entry), toggle: () => toggleFold(entry) }}
              preview={section?.data.preview}
              onView={section ? (view) => setView(index, view) : undefined}
              images={images}
            />
            <div
              className="jj-diff-scroll"
              data-path={entry.path}
              aria-label={`${labels.lines}: ${entry.path}`}
              style={
                section || folded(entry)
                  ? undefined
                  : ({
                      "--jj-pending-lines": entry.added + entry.removed,
                    } as CSSProperties)
              }
            >
              {!folded(entry) && (
                <>
                  {failed.has(index) && !current && (
                    <p className="jj-notice">
                      {labels.renderError}{" "}
                      <button onClick={() => load(index)}>{labels.retry}</button>
                    </p>
                  )}
                  {section
                    ? diffPane(section.file, section.data, !current)
                    : !failed.has(index) && (
                        <p className="jj-notice jj-pending-notice">{labels.loadingFile}</p>
                      )}
                </>
              )}
            </div>
          </LazySection>
        );
      })}
      {!files.length && <p className="jj-empty-diff">{labels.noChangedFiles}</p>}
    </>
  );
}
