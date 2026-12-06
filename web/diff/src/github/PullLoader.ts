import {
  imageType,
  isBinaryProjectedPath,
  type ImageSide,
  type ReviewBundle,
} from "@jayjay/review-web/types";
import type { PullError, PullFile, PullManifest } from "./PullManifest";
import { reviewPath, type ReviewRef } from "./ReviewRef";

export class PullLoadError extends Error {
  constructor(readonly code: PullError) {
    super(code);
  }
}

export interface FileContent {
  before: string;
  after: string;
  images: Partial<Record<ImageSide, Blob>> | null;
  rawBytes?: { before: Uint8Array | null; after: Uint8Array | null } | null;
}

// raw.githubusercontent.com limits how fast one reader may fetch.
const concurrency = 4;
const ahead = 10;
const behind = 2;
const largeFile = 3000;
// Skip downloading oversized binary archives/plists (such as mobile app packages) just to project them in the browser.
const maxProjectedBinaryBytes = 8 * 1024 * 1024;
const errors = new Set<string>([
  "not-found",
  "rate-limited",
  "unauthorized",
  "too-large",
  "unavailable",
] satisfies PullError[]);

export class PullLoader {
  private contents = new Map<number, Promise<FileContent>>();

  private constructor(
    readonly manifest: PullManifest,
    private fetcher: typeof fetch,
  ) {}

  static async open(
    target: ReviewRef,
    token: string | null,
    signal?: AbortSignal,
    fetcher: typeof fetch = fetch.bind(globalThis),
    fresh = false,
  ) {
    const response = await fetcher(`/api${reviewPath(target)}`, {
      signal,
      cache: fresh ? "no-store" : "default",
      headers: {
        ...(token && { authorization: `Bearer ${token}` }),
        ...(fresh && { "cache-control": "no-cache" }),
      },
    });
    if (!response.ok) {
      const code = await response.json().then(
        (body) => body?.error,
        () => undefined,
      );
      throw new PullLoadError(errors.has(code) ? code : "unavailable");
    }
    return new PullLoader((await response.json()) as PullManifest, fetcher);
  }

  bundle(): string {
    const { manifest } = this;
    const bundle: ReviewBundle = {
      schemaVersion: 1,
      repositoryId: `github.com/${manifest.repository}`,
      changeId:
        manifest.commit?.slice(0, 12) ??
        (manifest.range ? `compare/${manifest.range}` : `pull/${manifest.number}`),
      title:
        manifest.number && !manifest.commit
          ? `${manifest.title} #${manifest.number}`
          : manifest.title,
      timestampMillis: manifest.timestampMillis,
      description: manifest.body,
      author: manifest.author?.login ?? "",
      authorEmail: manifest.author
        ? `${manifest.author.id}+${manifest.author.login}@users.noreply.github.com`
        : "",
      changeIdPrefix: 0,
      files: manifest.files.map((file) => ({
        path: file.path,
        ...(file.oldPath && { oldPath: file.oldPath }),
        // Both blob IDs name the diff before the content loads; without the old one, the base commit stands in for it.
        reviewIdentity: `${file.kind}|${file.oldPath ?? ""}|${file.oldSha ?? manifest.baseSha}|${file.sha ?? ""}`,
        kind: file.kind,
        added: file.added,
        removed: file.removed,
        ...(file.binary && { binary: true }),
        ...(file.oldMode && { oldMode: file.oldMode, newMode: file.newMode }),
      })),
    };
    return JSON.stringify(bundle);
  }

  content(index: number): Promise<FileContent> {
    let pending = this.contents.get(index);
    if (!pending) {
      const file = this.manifest.files[index];
      if (!file) return Promise.reject(new Error("Unknown review file"));
      pending = this.fetchContent(file);
      this.contents.set(index, pending);
      pending.catch(() => this.contents.delete(index));
    }
    return pending;
  }

  async prefetch(
    around: number,
    loaded: (index: number, content: FileContent) => unknown,
    signal: AbortSignal,
  ) {
    if ((navigator as { connection?: { saveData?: boolean } }).connection?.saveData) return;
    const { files } = this.manifest;
    const queue = [
      ...Array.from({ length: ahead }, (_, step) => around + step + 1),
      ...Array.from({ length: behind }, (_, step) => around - step - 1),
    ].filter(
      (index) =>
        files[index] &&
        !files[index].binary &&
        files[index].added + files[index].removed <= largeFile &&
        !this.contents.has(index),
    );
    await Promise.all(
      Array.from({ length: Math.min(concurrency, queue.length) }, async () => {
        for (let index = queue.shift(); index !== undefined; index = queue.shift()) {
          if (signal.aborted) return;
          try {
            await loaded(index, await this.content(index));
          } catch {
            /* Asking for the file again retries it. */
          }
        }
      }),
    );
  }

  private async fetchContent(file: PullFile): Promise<FileContent> {
    const type = imageType(file.path);
    const projectedBinary = file.binary && isBinaryProjectedPath(file.path);
    if (file.binary && !type && !projectedBinary) return { before: "", after: "", images: null };
    const { repository, baseSha, headSha } = this.manifest;
    const cap = projectedBinary ? maxProjectedBinaryBytes : undefined;
    const [before, after] = await Promise.all([
      file.kind === "added" ? null : this.raw(repository, baseSha, file.oldPath ?? file.path, cap),
      file.kind === "removed" ? null : this.raw(repository, headSha, file.path, cap),
    ]);
    if (projectedBinary && (before === "too-large" || after === "too-large"))
      return { before: "", after: "", images: null };
    const oldBytes = before === "too-large" ? null : before;
    const newBytes = after === "too-large" ? null : after;
    const images = type
      ? {
          ...(oldBytes && { old: new Blob([oldBytes], { type }) }),
          ...(newBytes && { new: new Blob([newBytes], { type }) }),
        }
      : null;
    if (projectedBinary)
      return {
        before: "",
        after: "",
        images: null,
        rawBytes: { before: oldBytes, after: newBytes },
      };
    return {
      before: text(oldBytes),
      after: text(newBytes),
      images,
    };
  }

  // Null where GitHub has no blob: a submodule, or a path the API listed but the commit lacks.
  private async raw(repository: string, sha: string, path: string, maxBytes?: number) {
    const url = `https://raw.githubusercontent.com/${repository}/${sha}/${path.split("/").map(encodeURIComponent).join("/")}`;
    const response = await this.fetcher(url).catch(() => {
      throw new PullLoadError("unavailable");
    });
    if (response.status === 404) return null;
    if (!response.ok)
      throw new PullLoadError(response.status === 429 ? "rate-limited" : "unavailable");
    if (maxBytes !== undefined) {
      const length = Number(response.headers.get("content-length"));
      if (Number.isFinite(length) && length > maxBytes) {
        await response.body?.cancel().catch(() => undefined);
        return "too-large" as const;
      }
    }
    const bytes = new Uint8Array(await response.arrayBuffer());
    if (maxBytes !== undefined && bytes.byteLength > maxBytes) return "too-large" as const;
    return bytes;
  }
}

const decoder = new TextDecoder("utf-8", { fatal: true });

// Binary sides review as empty text; images still show through the backend's `image`.
function text(bytes: Uint8Array | null) {
  if (!bytes) return "";
  try {
    const decoded = decoder.decode(bytes);
    return decoded.includes("\0") ? "" : decoded;
  } catch {
    return "";
  }
}
