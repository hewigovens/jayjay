export type Labels = Record<string, string>;

export interface DiffSpan {
  text: string;
  style: string;
  token: string;
  tooltip: string | null;
}

export interface MovedRow {
  counterpartLine: number;
  startsBlock: boolean;
}

export interface DiffCell {
  oldLine: number | string | null;
  newLine: number | null;
  style: string;
  spans: DiffSpan[];
  noEofNewline: boolean;
  moved?: MovedRow | null;
  /** Unchanged code that only moved to another line; its code is shown as context. */
  reflowed?: boolean;
  anchor: { side: "old" | "new"; line: number; group: number } | null;
}

export type DiffAnchor = NonNullable<DiffCell["anchor"]>;

export interface DiffView {
  language: string;
  added: number;
  removed: number;
  whitespaceOnlyHidden: boolean;
  rows: { cells: DiffCell[]; fullWidth: boolean }[];
}
