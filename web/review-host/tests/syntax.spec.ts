import { expect, test, type Page } from "@playwright/test";
import { ready } from "./support";

// Each file with a token its grammar must produce.
const files = {
  "src/lib.rs": ["pub fn answer() -> u32 {\n    42\n}\n", "Keyword"],
  "web/App.tsx": [
    'export function App() {\n  return <main className="app">{1}</main>;\n}\n',
    "Keyword",
  ],
  "README.md": ["# Title\n\nSome *emphasis* and `code`.\n", "Section"],
  "app/Main.kt": [
    'fun main() {\n    val greeting = "hello"\n    println(greeting)\n}\n',
    "Keyword",
  ],
  "lib/main.dart": ["void main() {\n  final count = 3;\n  print('count $count');\n}\n", "Keyword"],
  "site/index.html": ["<p>hi</p>\n<script>const count = 42;</script>\n", "Keyword"],
};

async function importFiles(page: Page, sources: Record<string, string>) {
  await page.goto("/");
  await ready(page);
  await page.getByLabel("Import change", { exact: true }).setInputFiles({
    name: "change.json",
    mimeType: "application/json",
    buffer: Buffer.from(
      JSON.stringify({
        schemaVersion: 1,
        repositoryId: "test/syntax",
        changeId: "syntax-change",
        title: "Languages",
        files: Object.entries(sources).map(([path, after]) => ({
          path,
          reviewIdentity: path,
          before: "",
          after,
        })),
      }),
    ),
  });
  await ready(page);
}

test("highlights files whose grammars link into the engine at run time", async ({ page }) => {
  await importFiles(
    page,
    Object.fromEntries(Object.entries(files).map(([path, [source]]) => [path, source])),
  );
  for (const [path, [, token]] of Object.entries(files)) {
    await page.getByRole("button", { name: path, exact: true }).click();
    await ready(page);
    await expect(page.locator(".jj-file-heading h2")).toHaveText(path);
    await expect(page.locator(".jj-review-detail .jj-notice")).toHaveCount(0);
    await expect(page.locator(`.jj-diff-cell .jj-token-${token}`).first(), path).toBeVisible();
  }
});

const notice = (page: Page) => page.locator(".jj-review-detail .jj-notice");

async function open(page: Page, path: string) {
  await page.getByRole("button", { name: path, exact: true }).click();
  await ready(page);
  await expect(page.locator(".jj-file-heading h2")).toHaveText(path);
}

test("HTML keeps available grammars and retries a missing embedded grammar", async ({ page }) => {
  const css = "**/assets/css-*.wasm";
  await page.route(css, (route) => route.abort());
  await importFiles(page, {
    "index.html": "<p>Hello</p><style>p { color: red }</style><script>const x = 1;</script>",
    "other.txt": "other",
  });
  const detail = page.locator(".jj-review-detail");
  await expect(detail.locator(".jj-token-Tag").first()).toBeVisible();
  await expect(detail.locator(".jj-token-Keyword")).toHaveText("const");
  await expect(detail.locator(".jj-token-Property")).toHaveCount(0);
  await expect(notice(page)).toHaveCount(0);

  await page.unroute(css);
  await open(page, "other.txt");
  await open(page, "index.html");
  await expect(detail.locator(".jj-token-Property")).toHaveText("color");
});

// A relocatable module whose language function traps, as a scanner calling abort would.
const trappingGrammar = Buffer.from([
  0x00,
  0x61,
  0x73,
  0x6d,
  0x01,
  0x00,
  0x00,
  0x00,
  0x00,
  0x0f,
  0x08,
  ...Buffer.from("dylink.0"),
  0x01,
  0x04,
  0x00,
  0x00,
  0x00,
  0x00,
  0x01,
  0x05,
  0x01,
  0x60,
  0x00,
  0x01,
  0x7f,
  0x03,
  0x02,
  0x01,
  0x00,
  0x07,
  0x1a,
  0x01,
  0x16,
  ...Buffer.from("tree_sitter_typescript"),
  0x00,
  0x00,
  0x0a,
  0x05,
  0x01,
  0x03,
  0x00,
  0x00,
  0x0b,
]);

test("a grammar that cannot link is not loaded again", async ({ page }) => {
  await page.route("**/assets/typescript-*.wasm", (route) =>
    route.fulfill({ contentType: "application/wasm", body: Buffer.from("\0asm\x01\0\0\0") }),
  );
  const worker = page.waitForEvent("worker");
  await page.goto("/");
  await ready(page);
  await (
    await worker
  ).evaluate(() => {
    const compile = WebAssembly.compile;
    Object.assign(self, { compiled: 0 });
    WebAssembly.compile = (bytes) => {
      Object.assign(self, { compiled: Reflect.get(self, "compiled") + 1 });
      return compile(bytes);
    };
  });
  for (const path of ["src/web/session.ts", "src/greeting.rs", "src/web/session.ts"]) {
    await open(page, path);
    await expect(notice(page)).toHaveCount(path.endsWith(".ts") ? 1 : 0);
  }
  expect(await (await worker).evaluate(() => Reflect.get(self, "compiled"))).toBe(1);
});

for (const [served, response] of [
  ["a page", { contentType: "text/html", body: "<!doctype html><title>JayJay</title>" }],
  ["a cut-off module", { contentType: "application/wasm", body: trappingGrammar.subarray(0, 24) }],
] as const)
  test(`${served} served for a grammar is not cached, so the grammar loads later`, async ({
    page,
  }) => {
    await page.route("**/assets/typescript-*.wasm", (route) => route.fulfill(response));
    await page.goto("/");
    await ready(page);
    await open(page, "src/web/session.ts");
    await expect(notice(page)).toHaveCount(1);
    const cached = await page.evaluate(async () =>
      (await (await caches.open("jayjay-syntax-v1")).keys()).map((request) => request.url),
    );
    expect(cached.some((url) => url.includes("/typescript-"))).toBe(false);
    expect(cached.some((url) => url.includes("/rust-"))).toBe(true);
    await page.unroute("**/assets/typescript-*.wasm");
    await open(page, "src/greeting.rs");
    await open(page, "src/web/session.ts");
    await expect(notice(page)).toHaveCount(0);
    await expect(page.locator(".jj-diff-cell .jj-token-Keyword").first()).toBeVisible();
  });

test("a grammar download cut off while its body arrives is tried again", async ({ page }) => {
  const worker = page.waitForEvent("worker");
  await page.goto("/");
  await ready(page);
  await (
    await worker
  ).evaluate(() => {
    const download = self.fetch;
    self.fetch = (input, init) => {
      const url = input instanceof Request ? input.url : String(input);
      if (!/\/typescript-[^/]*\.wasm$/.test(url)) return download(input, init);
      self.fetch = download;
      const body = new ReadableStream({
        start: (stream) => stream.error(new TypeError("network error")),
      });
      return Promise.resolve(new Response(body));
    };
  });
  await open(page, "src/web/session.ts");
  await expect(notice(page)).toHaveCount(1);
  await open(page, "src/greeting.rs");
  await open(page, "src/web/session.ts");
  await expect(notice(page)).toHaveCount(0);
  await expect(page.locator(".jj-diff-cell .jj-token-Keyword").first()).toBeVisible();
});

test("a trap in grammar code restarts the engine and keeps the review working", async ({
  page,
}) => {
  await page.route("**/assets/typescript-*.wasm", (route) =>
    route.fulfill({ contentType: "application/wasm", body: trappingGrammar }),
  );
  await page.goto("/");
  await ready(page);
  await open(page, "src/web/session.ts");
  await expect(notice(page)).toContainText("Syntax highlighting is unavailable");
  await page.getByRole("checkbox", { name: "Mark reviewed", exact: true }).click();
  await ready(page);
  await expect(
    page.getByRole("checkbox", { name: "Mark reviewed: src/web/session.ts", exact: true }),
  ).toBeChecked();
  await open(page, "src/greeting.rs");
  await expect(notice(page)).toHaveCount(0);
  await expect(page.locator(".jj-diff-cell .jj-token-Keyword").first()).toBeVisible();
});

test("syntax-aware diffs show reflowed code as context", async ({ page }) => {
  await page.goto("/");
  await ready(page);
  await page.getByLabel("Import change", { exact: true }).setInputFiles({
    name: "change.json",
    mimeType: "application/json",
    buffer: Buffer.from(
      JSON.stringify({
        schemaVersion: 1,
        repositoryId: "test/syntax",
        changeId: "syntax-change",
        title: "Unwrapped",
        files: [
          {
            path: "src/a.rs",
            reviewIdentity: "1",
            before:
              "fn f() {\n    if ready {\n        launch(state, window);\n        refresh(state);\n    }\n}\n",
            after: "fn f() {\n    launch(state, window);\n    refresh(state);\n}\n",
          },
        ],
      }),
    ),
  });
  await ready(page);
  const reflowed = page.locator(".jj-diff-cell.jj-reflowed");
  const option = page.getByRole("checkbox", { name: "Syntax-aware diff", exact: true });
  await expect(option).not.toBeChecked();
  await expect(reflowed).toHaveCount(0);
  await option.click();
  await ready(page);
  await expect(reflowed).toHaveText([/launch/, /refresh/, /launch/, /refresh/]);
  await expect(page.locator(".jj-diff-cell.jj-removed:not(.jj-reflowed)")).toHaveText([
    /if ready/,
    /}/,
  ]);
  await option.click();
  await ready(page);
  await expect(reflowed).toHaveCount(0);
});
