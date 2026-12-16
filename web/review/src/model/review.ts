import type { DiffView } from "./diff";

export interface ReviewFile {
  path: string;
  oldPath?: string;
  reviewIdentity: string;
  /** Omit both sides to load the file later with `LocalReviewClient.load`; give `kind` and the line counts so the file list is right before then. */
  before?: string;
  after?: string;
  kind?: FileKind;
  added?: number;
  removed?: number;
  /** A binary file reviews as empty text with a notice saying so. */
  binary?: boolean;
  /** Git's file modes, such as `100644`. */
  oldMode?: string;
  newMode?: string;
}

export interface ReviewBundle {
  schemaVersion: 1;
  repositoryId: string;
  changeId: string;
  /** Leading characters of `changeId` to highlight as jj does; 0 for an id that is not a jj change id. */
  changeIdPrefix?: number;
  title: string;
  timestampMillis?: number;
  description?: string;
  author?: string;
  authorEmail?: string;
  files: ReviewFile[];
}

export interface AvatarSource {
  kind: "url" | "gitHubBot" | "gitLabUser";
  value: string;
}

export type ReviewState = "reviewed" | "unreviewed" | "partial" | "changed_since_review";
/** A folder's state over the files listed under it: theirs when they agree, otherwise partial. */
export function folderReview(files: ReviewState[]): ReviewState {
  return files.every((state) => state === files[0]) ? files[0] : "partial";
}
export type FileKind = "added" | "modified" | "removed" | "renamed" | "copied";
export type ImageSide = "old" | "new";
export type FileView = "source" | "diff" | "rendered";

export interface FileProjectionInfo {
  pluginId: string;
  pluginLabel: string;
  renderKind: "text" | "markdown" | "table";
  virtualPath: string;
  defaultView: FileView;
  opensAutomatically: boolean;
  showsSourceToggle: boolean;
  diagnostics: string[];
  showBanner: boolean;
  bannerTitle: string;
  help: string;
  activeHelp: string;
}

export interface FilePreview {
  view: FileView;
  html: string | null;
  isMarkdown: boolean;
  hasAfterContent: boolean;
  projection: FileProjectionInfo | null;
}

const BINARY_PROJECTED_EXTENSIONS = new Set([
  "plist",
  "zip",
  "jar",
  "war",
  "ear",
  "aar",
  "apk",
  "ipa",
  "whl",
  "nupkg",
  "vsix",
  "xpi",
  "epub",
]);

/** Whether a binary file at this path may have a Rust format projection (binary plist or zip archive). */
export function isBinaryProjectedPath(path: string): boolean {
  const dot = path.lastIndexOf(".");
  return dot > path.lastIndexOf("/") + 1
    ? BINARY_PROJECTED_EXTENSIONS.has(path.slice(dot + 1).toLowerCase())
    : false;
}

const IMAGE_TYPES = new Map([
  ["png", "image/png"],
  ["jpg", "image/jpeg"],
  ["jpeg", "image/jpeg"],
  ["gif", "image/gif"],
  ["webp", "image/webp"],
  ["bmp", "image/bmp"],
  ["ico", "image/x-icon"],
  ["svg", "image/svg+xml"],
]);

/** The MIME type of an image the browser can show, by an extension after a name (`.png` alone is not one); `undefined` for any other path. */
export function imageType(path: string): string | undefined {
  const dot = path.lastIndexOf(".");
  return dot > path.lastIndexOf("/") + 1
    ? IMAGE_TYPES.get(path.slice(dot + 1).toLowerCase())
    : undefined;
}

/** Whether a path names an image the browser can show; see `imageType`. */
export function isImagePath(path: string): boolean {
  return imageType(path) !== undefined;
}
/** From `jayjay_primitives::seti`; metrics are fractions of the em. */
export interface FileGlyph {
  light?: string;
  dark?: string;
  glyph: string;
  scale: number;
  inkLeft: number;
  inkWidth: number;
  inkCenter: number;
}

export interface FileSummary {
  path: string;
  oldPath: string | null;
  /** Missing from backends that predate it; shown as modified. */
  kind?: FileKind;
  /** Missing from backends that predate it; shown as a plain page icon. */
  icon?: FileGlyph;
  added: number;
  removed: number;
  /** What the text diff leaves out, such as a binary file or a mode change. */
  notice?: string | null;
  /** A rename or copy whose contents match its source; its `notice` says which. */
  sameContent?: boolean;
  review: ReviewState;
  noteCount: number;
}

export interface ReviewNote {
  note: {
    id: string;
    path: string;
    side: "old" | "new";
    line: number;
    body: string;
    resolved: boolean;
    anchor_excerpt: string;
    created_at_ms: number;
    ignore_whitespace: boolean;
  };
  status: "current" | "stale" | "orphaned" | "resolved";
  group_index?: number;
}

export interface Overview {
  repositoryId: string;
  changeId: string;
  title: string;
  description: string;
  /** The description rendered as Markdown by `jayjay_markdown`, raw HTML limited to its safe formatting tags and `https` images; absent from backends that predate it. */
  descriptionHtml?: string;
  author: string;
  /** From `jayjay_primitives::avatar::AvatarSource`; absent or null shows the monogram. */
  authorAvatar?: AvatarSource | null;
  /** How many leading characters of the change id are its shortest unique prefix, as jj highlights it. */
  changeIdPrefix?: number;
  /** Author or pull request creation timestamp in milliseconds since the epoch. */
  timestampMillis?: number | null;
  files: FileSummary[];
  /** Count labels formatted by the catalog; `filtered` is indexed by the number of files shown. */
  counts: { files: string; reviewed: string; filtered: string[] };
  tree: { name: string; path: string; depth: number; file: number | null }[];
  notes: ReviewNote[];
}

export interface DiffOptions {
  split: boolean;
  ignoreWhitespace: boolean;
  showAll: boolean;
  syntaxAware: boolean;
}
export interface ReviewResult {
  overview: Overview;
  file: number;
  session: number;
  diff: DiffView | null;
  preview?: FilePreview;
  groupStates: ReviewState[];
  options: DiffOptions;
  elapsed: number;
  syntaxUnavailable: boolean;
  canUndoImport?: boolean;
}

export type ReviewAction =
  | { kind: "setFiles"; files: number[]; reviewed: boolean }
  | { kind: "setGroup"; file: number; group: number; reviewed: boolean; ignoreWhitespace: boolean }
  | {
      kind: "addNote";
      file: number;
      side: "old" | "new";
      line: number;
      body: string;
      ignoreWhitespace: boolean;
    }
  | { kind: "updateNote"; id: string; body: string }
  | { kind: "resolveNote"; id: string };

export const defaultOptions: DiffOptions = {
  split: false,
  ignoreWhitespace: false,
  showAll: false,
  syntaxAware: false,
};
