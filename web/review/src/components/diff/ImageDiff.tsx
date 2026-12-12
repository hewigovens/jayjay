/** @jsxRuntime automatic */
import { useEffect, useRef, useState, type ReactNode } from "react";
import type { Labels } from "../../model/diff";
import type { FileKind, ImageSide } from "../../model/review";
import { useImageMode } from "../../hooks/useImageMode";
import { ImageOverlay } from "./ImageOverlay";

export type Preview = { image: HTMLImageElement; bytes: number; width: number; height: number };
type Loaded = Preview | "missing" | "failed" | null;

function isPreview(value: Loaded): value is Preview {
  return value !== null && typeof value === "object";
}

type Loader = (side: ImageSide, signal: AbortSignal) => Promise<Blob | null>;

function usePreview(side: ImageSide, version: number, load: Loader, skip: boolean) {
  const [state, setState] = useState<Loaded>(null);
  // The host's loader is a fresh closure each render; the parent's key remounts this for another file.
  const loader = useRef(load);
  loader.current = load;
  useEffect(() => {
    setState(null);
    if (skip) return;
    const controller = new AbortController();
    let url = "";
    loader.current(side, controller.signal).then(
      (blob) => {
        if (controller.signal.aborted) return;
        if (!blob) {
          setState("missing");
          return;
        }
        url = URL.createObjectURL(blob);
        const image = new Image();
        image.onload = () =>
          !controller.signal.aborted &&
          setState({
            image,
            bytes: blob.size,
            width: image.naturalWidth,
            height: image.naturalHeight,
          });
        image.onerror = () => !controller.signal.aborted && setState("failed");
        image.src = url;
      },
      () => !controller.signal.aborted && setState("failed"),
    );
    return () => {
      controller.abort();
      if (url) URL.revokeObjectURL(url);
    };
  }, [side, version, skip]);
  return state;
}

function Side({
  side,
  state,
  labels,
  stacked,
}: {
  side: ImageSide;
  state: Loaded;
  labels: Labels;
  stacked: boolean;
}) {
  const label = side === "old" ? labels.before : labels.after;
  return (
    <figure className={`jj-image-side jj-${side}`}>
      <figcaption>
        <span className="jj-image-label">{label}</span>
        {isPreview(state) && (
          <span className="jj-image-size">
            {state.width} × {state.height} · {size(state.bytes)}
          </span>
        )}
      </figcaption>
      {!stacked && (
        <div className="jj-image-frame">
          {state === null ? (
            <p className="jj-notice">{labels.loadingFile}</p>
          ) : state === "missing" ? (
            <p className="jj-notice">{labels.previewUnavailable}</p>
          ) : state === "failed" ? (
            <p className="jj-notice">{labels.renderError}</p>
          ) : (
            <img src={state.image.src} alt={`${label}: ${state.width} × ${state.height}`} />
          )}
        </div>
      )}
    </figure>
  );
}

function size(bytes: number) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

export function ImageDiff({
  version,
  kind,
  load,
  labels,
  keepSource,
  children,
}: {
  version: number;
  kind: FileKind | undefined;
  load: Loader;
  labels: Labels;
  keepSource: boolean;
  children: ReactNode;
}) {
  const old = usePreview("old", version, load, kind === "added");
  const next = usePreview("new", version, load, kind === "removed");
  const [sourceOpen, setSourceOpen] = useState(false);
  const mode = useImageMode();
  const sides = [old, next].filter((side) => side !== null);
  const shown = sides.some(isPreview);
  const required =
    keepSource ||
    sides.includes("failed") ||
    (sides.length === (kind === "added" || kind === "removed" ? 1 : 2) && !shown);
  const pair =
    isPreview(old) &&
    isPreview(next) &&
    old.width > 0 &&
    old.height > 0 &&
    next.width > 0 &&
    next.height > 0;
  const stacked = !!pair && mode !== "side-by-side";
  return (
    <>
      <div className="jj-image-diff">
        {kind !== "added" && <Side side="old" state={old} labels={labels} stacked={stacked} />}
        {kind !== "removed" && <Side side="new" state={next} labels={labels} stacked={stacked} />}
        {stacked && <ImageOverlay before={old} after={next} mode={mode} labels={labels} />}
      </div>
      {shown && !required && children && (
        <div className="jj-image-source">
          <button
            className={`jj-header-action ${sourceOpen ? "jj-active" : ""}`}
            aria-expanded={sourceOpen}
            onClick={() => setSourceOpen(!sourceOpen)}
          >
            {labels.showSource}
          </button>
        </div>
      )}
      {(required || sourceOpen) && children}
    </>
  );
}
