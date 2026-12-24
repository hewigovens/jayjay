import type { DiffOptions, FileView, ReviewAction } from "../model/review";

export type WorkerRequest =
  | { kind: "init"; databaseName: string }
  | { kind: "open"; bundle?: string; options?: DiffOptions }
  | { kind: "load"; session: number; file: number; before: string; after: string }
  | {
      kind: "loadBytes";
      session: number;
      file: number;
      before: Uint8Array | null;
      after: Uint8Array | null;
    }
  | { kind: "render"; session: number; file: number; options: DiffOptions; view?: FileView }
  | {
      kind: "mutate";
      session: number;
      file: number;
      options: DiffOptions;
      view?: FileView;
      action: ReviewAction;
    }
  | { kind: "restoreState"; session: number; file: number; options: DiffOptions; view?: FileView }
  | { kind: "export"; session: number }
  | {
      kind: "importState";
      session: number;
      file: number;
      options: DiffOptions;
      view?: FileView;
      state: string;
    };

export type WorkerResponse = { id: number; result: unknown } | { id: number; error: string };
