/** @jsxRuntime automatic */
import type { Dispatch, RefObject, SetStateAction } from "react";
import type { ReviewController } from "../../hooks/useReview";
import type { DiffAnchor, Labels } from "../../model/diff";
import {
  isImagePath,
  type ImageSide,
  type ReviewResult,
  type ReviewNote,
} from "../../model/review";
import { DiffPane, lineLabel } from "./DiffPane";
import { ImageDiff } from "./ImageDiff";
import { SameContentMessage } from "./SameContentMessage";
import { anchorKey } from "../notes/notePlacement";
import { NoteComposer, type NoteTarget } from "../notes/NoteComposer";
import { NoteBubble } from "../notes/NoteBubble";
import { NoteIcon } from "../icons";
import { Markdown } from "../Markdown";
import { toggled } from "../toggled";

interface DiffNotes {
  placed: Map<string, ReviewNote[]>;
  rendered: Map<string, string>;
  expanded: Set<string>;
  setExpanded: Dispatch<SetStateAction<Set<string>>>;
  target: NoteTarget | null;
  setTarget: (target: NoteTarget | null) => void;
  draftBody: RefObject<string>;
  saveNote: (body: string) => Promise<boolean>;
  update: (id: string, body: string) => Promise<boolean>;
  resolve: (id: string) => void;
}
interface ReviewFileDiffProps {
  review: ReviewController;
  index: number;
  data: ReviewResult;
  labels: Labels;
  locked: boolean;
  allLines: boolean;
  reviewMode: boolean;
  notes?: DiffNotes;
}
export function ReviewFileDiff({
  review,
  index,
  data,
  labels,
  locked,
  allLines,
  reviewMode,
  notes,
}: ReviewFileDiffProps) {
  const { configure, options, mutate, image, result } = review;
  const summary = data.overview.files[index];
  const filePath = summary.path;
  const preview = data.preview;
  const projection = preview?.projection;
  const isSourceDiff = !preview || preview.view === "source";

  const banner = projection?.showBanner ? (
    <div
      className={`jj-projection-banner ${projection.diagnostics.length ? "jj-projection-error" : ""}`}
    >
      <span className="jj-projection-title">{projection.bannerTitle}</span>
      {projection.diagnostics.map((diagnostic) => (
        <p key={diagnostic} className="jj-projection-diagnostic">
          {diagnostic}
        </p>
      ))}
    </div>
  ) : null;

  if (preview?.view === "rendered") {
    return (
      <>
        {banner}
        {preview.html ? (
          <article className="jj-rich-document">
            <Markdown html={preview.html} labels={labels} />
          </article>
        ) : (
          <p className="jj-notice">
            {summary.kind === "removed" ? labels.noPostChangeMarkdown : labels.emptyMarkdown}
          </p>
        )}
      </>
    );
  }

  const diff = data.diff && (
    <DiffPane
      key={filePath}
      labels={labels}
      empty={
        summary.notice ??
        (summary.kind === "added" || summary.kind === "removed"
          ? labels.emptyFile
          : labels.noTextChanges)
      }
      view={data.diff}
      split={data.options.split}
      showAll={allLines ? () => configure({ ...options, showAll: true }) : undefined}
      review={{
        states: reviewMode && isSourceDiff ? data.groupStates : [],
        disabled: locked || !isSourceDiff,
        toggle:
          !reviewMode || !isSourceDiff
            ? undefined
            : (group) =>
                void mutate(
                  {
                    kind: "setGroup",
                    file: index,
                    group,
                    reviewed: data.groupStates[group] !== "reviewed",
                    ignoreWhitespace: data.options.ignoreWhitespace,
                  },
                  index,
                  data.preview?.view,
                ),
        ...(notes && isSourceDiff && lineNotes(notes, index, filePath, data, labels, locked)),
      }}
    />
  );
  // Notes anchor to source lines, so a file with notes keeps its source under the preview.
  if (image && isImagePath(filePath))
    return (
      <ImageDiff
        key={filePath}
        version={data.session}
        kind={summary.kind}
        labels={labels}
        keepSource={
          notes !== undefined &&
          (notes.target?.path === filePath ||
            Boolean(result?.overview.notes.some((item) => item.note.path === filePath)))
        }
        load={(side: ImageSide, signal: AbortSignal) => image(index, side, signal)}
      >
        {diff}
      </ImageDiff>
    );
  if (!banner && summary.sameContent && data.diff?.rows.length === 0)
    return (
      <SameContentMessage
        copied={summary.kind === "copied"}
        title={labels.noContentChanges}
        description={summary.notice}
      />
    );
  return (
    <>
      {banner}
      {summary.notice && data.diff?.rows.length ? (
        <p className="jj-notice">{summary.notice}</p>
      ) : null}
      {diff ?? <p className="jj-notice jj-pending-notice">{labels.loadingFile}</p>}
    </>
  );
}

function lineNotes(
  {
    target,
    setTarget,
    draftBody,
    saveNote,
    placed,
    rendered,
    expanded,
    setExpanded,
    resolve,
    update,
  }: DiffNotes,
  index: number,
  filePath: string,
  data: ReviewResult,
  labels: Labels,
  locked: boolean,
) {
  const annotation = (anchor: DiffAnchor) => {
    const key = anchorKey(filePath, anchor.side, anchor.line);
    const shown = (placed.get(key) ?? []).filter(
      (item) => item.status === "current" || expanded.has(key),
    );
    const composing =
      target !== null && anchorKey(target.path, target.anchor.side, target.anchor.line) === key;
    if (!shown.length && !composing) return null;
    return (
      <>
        {shown.map((item) => (
          <NoteBubble
            key={item.note.id}
            item={item}
            labels={labels}
            disabled={locked}
            resolve={resolve}
            update={update}
          />
        ))}
        {composing && (
          <NoteComposer
            target={target}
            initialBody={draftBody.current}
            onBody={(body) => {
              draftBody.current = body;
            }}
            labels={labels}
            disabled={locked}
            save={saveNote}
            cancel={() => setTarget(null)}
          />
        )}
      </>
    );
  };
  const marker = (anchor: DiffAnchor) => {
    const key = anchorKey(filePath, anchor.side, anchor.line);
    const resolved = (placed.get(key) ?? []).filter((item) => item.status === "resolved");
    if (!resolved.length) return null;
    const open = expanded.has(key);
    return (
      <button
        className="jj-note-marker jj-resolved"
        aria-expanded={open}
        aria-label={`${labels.resolved}: ${lineLabel(labels, anchor.side, anchor.line)}`}
        title={labels.resolved}
        onClick={() => setExpanded((previous) => toggled(previous, key))}
      >
        <NoteIcon />
        {resolved.length > 1 && resolved.length}
      </button>
    );
  };
  const note = (anchor: DiffAnchor) => {
    draftBody.current = "";
    setTarget({
      file: index,
      path: filePath,
      anchor,
      ignoreWhitespace: data.options.ignoreWhitespace,
      text: rendered.get(anchorKey(filePath, anchor.side, anchor.line)),
    });
  };
  return { note, annotation, marker };
}
