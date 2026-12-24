/// <reference lib="webworker" />
import type { ReviewSession } from "../wasm/engine/jj_diff";
import { BrowserReviewStorage } from "./BrowserReviewStorage";
import { engineInstance, isTrap, loadEngine, resetEngine, type Engine } from "./engine";
import { GrammarRegistry } from "./GrammarRegistry";
import type { WorkerRequest, WorkerResponse } from "./protocol";
import {
  defaultOptions,
  type FilePreview,
  type FileView,
  type ReviewBundle,
  type DiffOptions,
  type ReviewResult,
} from "../model/review";

interface ResolvedFileView extends FilePreview {
  path: string;
  before: string | null;
  after: string | null;
}

let active:
  | {
      bundle: ReviewBundle;
      raw: string;
      loaded: Set<number>;
      rawBytes: Map<number, { before: Uint8Array | null; after: Uint8Array | null }>;
      plainFences: Set<number>;
      session: ReviewSession;
      instance: number;
      version: number;
    }
  | undefined;
let version = 0;
let storage: BrowserReviewStorage;
let bindings: Engine | undefined;
let grammars: GrammarRegistry | undefined;

// A trap can leave the engine inconsistent, so the worker replaces the instance and rebuilds the open session, under the same version, from its bundle and the files loaded since.
function restart() {
  if (!bindings) return;
  resetEngine();
  grammars?.reset();
  if (!active) return;
  const { bundle, raw, loaded, rawBytes } = active;
  try {
    const session = new bindings.ReviewSession(raw);
    for (const file of loaded) {
      const bytes = rawBytes.get(file);
      if (bytes) session.load_file_bytes(file, bytes.before ?? undefined, bytes.after ?? undefined);
      else session.load_file(file, bundle.files[file].before ?? "", bundle.files[file].after ?? "");
    }
    Object.assign(active, { session, instance: engineInstance() });
  } catch {
    active = undefined;
  }
}

// Grammar code runs while a grammar links, so a trap there restarts the engine without that language; a restart while this awaits drops linked grammars, so it checks again.
async function syntax(
  registry: GrammarRegistry,
  primary: string,
  languages: Set<string>,
): Promise<boolean> {
  for (;;) {
    const instance = engineInstance();
    let available = true;
    const pending = new Set(languages);
    for (const language of pending) {
      try {
        const loaded = await registry.ensure(language);
        if (language === primary) available = loaded;
        if (loaded)
          for (const embedded of registry.embeddedLanguages(language)) pending.add(embedded);
      } catch (error) {
        if (!isTrap(error)) throw error;
        restart();
        registry.disable(language);
      }
      if (instance !== engineInstance()) break;
    }
    if (instance === engineInstance()) return available;
  }
}

function current(session: number) {
  if (!active || active.version !== session)
    throw new Error("Review changed; reload before applying this action");
  return active;
}

// An open may leave its first file unrendered until the host loads it; every other render needs the file.
async function render(
  session: number,
  file: number,
  options: DiffOptions,
  opening = false,
  requestedView?: FileView,
): Promise<ReviewResult> {
  const selected = current(session);
  const source = selected.bundle.files[file];
  const wasm = bindings;
  if (!wasm) throw new Error("The review engine is not loaded");
  const registry = (grammars ??= new GrammarRegistry(wasm));
  const state = await storage.readReview(selected.bundle.repositoryId);
  current(session);
  const backup = await storage.readStored(`review-backup:${selected.bundle.repositoryId}`);
  current(session);
  const loaded =
    source !== undefined &&
    ((source.before !== undefined && source.after !== undefined) || selected.rawBytes.has(file));
  if (source && !loaded && !opening) throw new Error("Review file is not loaded");
  const resolved: ResolvedFileView | null =
    source && loaded ? JSON.parse(selected.session.file_view(file, requestedView ?? "auto")) : null;
  const effectivePath = resolved?.path ?? source?.path ?? "";
  const effectiveBefore = resolved?.before ?? source?.before ?? "";
  const effectiveAfter = resolved?.after ?? source?.after ?? "";
  const preview: FilePreview | undefined = resolved
    ? {
        view: resolved.view,
        html: resolved.html,
        isMarkdown: resolved.isMarkdown,
        hasAfterContent: resolved.hasAfterContent,
        projection: resolved.projection,
      }
    : undefined;
  const start = performance.now();
  const canUndoImport = Boolean(backup && JSON.parse(backup).imported === state);
  if (resolved?.view === "rendered") {
    const overview = JSON.parse(selected.session.overview(state));
    return {
      overview,
      diff: null,
      preview,
      groupStates: [],
      file,
      options,
      session,
      syntaxUnavailable: false,
      canUndoImport,
      elapsed: performance.now() - start,
    };
  }
  const language = wasm.language_for(effectivePath, effectiveAfter || effectiveBefore || "");
  const languages = new Set([language]);
  if (language === "markdown") {
    for (const text of [effectiveBefore, effectiveAfter]) {
      if (text) for (const embedded of wasm.markdown_fence_languages(text)) languages.add(embedded);
    }
  }
  // Nothing below awaits, so the diff renders in the engine instance its grammar check ran in.
  const plainFences = selected.plainFences.has(file);
  let syntaxUnavailable = !(await syntax(
    registry,
    language,
    plainFences ? new Set([language]) : languages,
  ));
  current(session);
  if (plainFences && [...languages].some((name) => registry.hasLanguage(name))) restart();
  const overview = JSON.parse(selected.session.overview(state));
  const renderDiff = () =>
    source && loaded
      ? JSON.parse(
          wasm.render_diff(
            effectivePath,
            effectiveBefore,
            effectiveAfter,
            options.ignoreWhitespace,
            options.showAll,
            options.split,
            options.syntaxAware,
          ),
        )
      : null;
  let diff;
  try {
    diff = renderDiff();
  } catch (error) {
    if (!isTrap(error)) throw error;
    restart();
    diff = renderDiff();
    if (language === "markdown" && languages.size > 1) selected.plainFences.add(file);
    else syntaxUnavailable ||= registry.disable(language);
  }
  const review =
    source && loaded && resolved?.view === "source"
      ? JSON.parse(selected.session.file_review(file, state, options.ignoreWhitespace))
      : { groupStates: [] };
  return {
    overview,
    diff,
    preview,
    ...review,
    file,
    options,
    session,
    syntaxUnavailable,
    canUndoImport,
    elapsed: performance.now() - start,
  };
}

async function handle(request: WorkerRequest): Promise<unknown> {
  if (request.kind === "init") {
    storage = new BrowserReviewStorage(request.databaseName);
    // Started here so the download overlaps whatever the page fetches before its first request.
    void loadEngine().catch(() => {});
    return;
  }
  bindings ??= await loadEngine();
  switch (request.kind) {
    case "open": {
      const raw = request.bundle ?? (await storage.readStored("active-bundle"));
      if (raw === undefined) return null;
      let session = new bindings.ReviewSession(raw);
      const instance = engineInstance();
      const bundle: ReviewBundle = JSON.parse(raw);
      await storage.writeStored("active-bundle", raw);
      if (instance !== engineInstance()) session = new bindings.ReviewSession(raw);
      // wasm-bindgen's free does not check the instance, so a session from a replaced engine is dropped, not freed.
      if (active?.instance === engineInstance()) active.session.free();
      active = {
        bundle,
        raw,
        loaded: new Set(),
        rawBytes: new Map(),
        plainFences: new Set(),
        session,
        instance: engineInstance(),
        version: ++version,
      };
      return render(version, 0, request.options ?? defaultOptions, true);
    }
    case "load": {
      const selected = current(request.session);
      selected.session.load_file(request.file, request.before, request.after);
      selected.loaded.add(request.file);
      selected.rawBytes.delete(request.file);
      Object.assign(selected.bundle.files[request.file], {
        before: request.before,
        after: request.after,
      });
      return;
    }
    case "loadBytes": {
      const selected = current(request.session);
      selected.session.load_file_bytes(
        request.file,
        request.before ?? undefined,
        request.after ?? undefined,
      );
      selected.loaded.add(request.file);
      selected.rawBytes.set(request.file, { before: request.before, after: request.after });
      return;
    }
    case "render":
      return render(request.session, request.file, request.options, false, request.view);
    case "mutate": {
      const selected = current(request.session);
      await storage.updateReview(selected.bundle.repositoryId, (state) => {
        current(request.session);
        return selected.session.apply(JSON.stringify(request.action), state);
      });
      return render(request.session, request.file, request.options, false, request.view);
    }
    case "export": {
      const selected = current(request.session);
      return storage.readReview(selected.bundle.repositoryId);
    }
    case "restoreState": {
      const selected = current(request.session);
      const raw = await storage.readStored(`review-backup:${selected.bundle.repositoryId}`);
      if (!raw) throw new Error("No review import to undo");
      const backup: { previous: string; imported: string } = JSON.parse(raw);
      await storage.updateReview(selected.bundle.repositoryId, (state) => {
        current(request.session);
        if (state !== backup.imported)
          throw new Error(
            "Review state changed after import; preserve those edits before restoring",
          );
        return backup.previous;
      });
      return render(request.session, request.file, request.options, false, request.view);
    }
    case "importState": {
      const selected = current(request.session);
      selected.session.overview(request.state);
      await storage.updateReview(
        selected.bundle.repositoryId,
        () => {
          current(request.session);
          return request.state;
        },
        true,
      );
      return render(request.session, request.file, request.options, false, request.view);
    }
  }
}

const message = (error: unknown) => (error instanceof Error ? error.message : String(error));

self.onmessage = async ({ data }: MessageEvent<WorkerRequest & { id: number }>) => {
  let response: WorkerResponse = { id: data.id, error: "The review worker failed" };
  try {
    response = { id: data.id, result: await handle(data) };
  } catch (error) {
    response = { id: data.id, error: message(error) };
    if (isTrap(error))
      try {
        restart();
      } catch (failure) {
        response = {
          id: data.id,
          error: `${message(error)}; the engine did not restart: ${message(failure)}`,
        };
      }
  } finally {
    self.postMessage(response);
  }
};
