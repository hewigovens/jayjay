import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { defaultOptions } from "../../review/src/model/review";
import type { WorkerRequest, WorkerResponse } from "../../review/src/local/protocol";

const state = vi.hoisted(() => ({
  manifest: new Map<string, { grammar: string; requires: string[] }>(),
  linked: new Set<string>(),
  instance: 0,
  trap: "",
}));

vi.mock("../../review/src/local/assets", () => ({
  grammarManifest: () => ({ imports: [], languages: state.manifest }),
  grammarQuery: () => "",
  grammarUrl: (name: string) => state.manifest.get(name)?.grammar,
  cachedWasm: () => new ArrayBuffer(0),
}));

vi.mock("../../review/src/local/linkGrammar", () => ({
  compileGrammar: () => ({}),
  linkGrammar: () => 1,
}));

vi.mock("../../review/src/local/BrowserReviewStorage", () => ({
  BrowserReviewStorage: class {
    readReview() {
      return "{}";
    }
    readStored() {
      return undefined;
    }
    writeStored() {}
  },
}));

vi.mock("../../review/src/local/engine", () => ({
  engineInstance: () => state.instance,
  resetEngine: () => {
    state.linked.clear();
    state.instance++;
  },
  isTrap: (error: unknown) => error instanceof WebAssembly.RuntimeError,
  loadEngine: () =>
    Promise.resolve({
      language_for: (path: string) =>
        ({ md: "markdown", rs: "rust", py: "python", cpp: "cpp" })[path.split(".").pop()!] ??
        "plaintext",
      supports_lexical_syntax: (name: string) => name === "markdown",
      markdown_fence_languages: (source: string) =>
        Array.from(source.matchAll(/^```(\w+)/gm), (match) => match[1]),
      register_grammar: (name: string) => state.linked.add(name),
      render_diff: (path: string) => {
        if (state.linked.has(state.trap) && (path.endsWith(".md") || path.endsWith(state.trap)))
          throw new WebAssembly.RuntimeError("scanner");
        return JSON.stringify({ linked: [...state.linked] });
      },
      ReviewSession: class {
        private files: { path: string; before?: string; after?: string }[];
        constructor(raw: string) {
          this.files = JSON.parse(raw).files ?? [];
        }
        overview() {
          return "{}";
        }
        file_review() {
          return "{}";
        }
        file_view(index: number) {
          const file = this.files[index];
          return JSON.stringify({
            view: "source",
            path: file?.path ?? "",
            before: file?.before ?? "",
            after: file?.after ?? "",
            html: null,
            isMarkdown: Boolean(file?.path.endsWith(".md")),
            hasAfterContent: Boolean(file?.after),
            projection: null,
          });
        }
        free() {}
      },
    }),
}));

const postMessage = vi.fn<(response: WorkerResponse) => void>();

async function request(data: WorkerRequest) {
  if (!self.onmessage) throw new Error("Worker did not start");
  await self.onmessage(new MessageEvent("message", { data: { ...data, id: 1 } }));
  const response = postMessage.mock.lastCall?.[0];
  if (!response || "error" in response) throw new Error(response?.error);
  return response.result;
}

function open(path: string) {
  const bundle = {
    repositoryId: "test",
    files: [{ path, before: "", after: "```rust\ncode\n```" }],
  };
  return request({ kind: "open", bundle: JSON.stringify(bundle) });
}

beforeEach(async () => {
  vi.resetModules();
  state.manifest.clear();
  state.linked.clear();
  state.instance = 0;
  state.trap = "";
  vi.stubGlobal("self", { postMessage });
  await import("../../review/src/local/review.worker");
  await request({ kind: "init", databaseName: "test" });
});

afterEach(() => vi.unstubAllGlobals());

test("a missing manifest reports unavailable primary grammars and keeps Markdown available", async () => {
  expect(await open("main.rs")).toMatchObject({ syntaxUnavailable: true });
  expect(await open("README.md")).toMatchObject({ syntaxUnavailable: false });
});

test("a failed fence download keeps the Markdown primary syntax available", async () => {
  state.manifest.set("rust", { grammar: "missing", requires: [] });
  expect(await open("README.md")).toMatchObject({ syntaxUnavailable: false });
  expect(await open("main.rs")).toMatchObject({ syntaxUnavailable: true });
});

test("a fence render trap leaves primary grammars available", async () => {
  for (const language of ["python", "cpp"])
    state.manifest.set(language, { grammar: language, requires: [] });
  state.trap = "cpp";
  const bundle = JSON.stringify({
    repositoryId: "test",
    files: [
      { path: "README.md", before: "", after: "```python\nx\n```\n```cpp\ny\n```" },
      { path: "main.py", before: "", after: "print(1)" },
      { path: "main.cpp", before: "", after: "int x;" },
    ],
  });
  const render = (file: number) =>
    request({ kind: "render", session: 1, file, options: defaultOptions });
  const plain = { syntaxUnavailable: false, diff: { linked: [] } };
  expect(await request({ kind: "open", bundle })).toMatchObject(plain);
  expect(await render(0)).toMatchObject(plain);
  expect(state.instance).toBe(1);
  expect(await render(1)).toMatchObject({ syntaxUnavailable: false, diff: { linked: ["python"] } });
  expect(await render(0)).toMatchObject(plain);
  state.trap = "";
  expect(await render(2)).toMatchObject({ syntaxUnavailable: false, diff: { linked: ["cpp"] } });
  state.trap = "cpp";
  expect(await render(2)).toMatchObject({ syntaxUnavailable: true });
  expect(await render(1)).toMatchObject({ syntaxUnavailable: false, diff: { linked: ["python"] } });
});
