import { expect, test } from "@playwright/test";
import { bundle, ready } from "./support";

test("reviews a file without syntax when its grammar cannot load", async ({ page }) => {
  await page.route("**/assets/typescript-*.wasm", (route) => route.abort("failed"));
  await page.goto("/");
  await ready(page);
  await page.getByRole("button", { name: "src/web/session.ts", exact: true }).click();
  await ready(page);
  await expect(page.locator(".jj-review-detail .jj-notice")).toContainText(
    "Syntax highlighting is unavailable",
  );
  await page.getByRole("checkbox", { name: "Mark reviewed", exact: true }).click();
  await ready(page);
  await expect(
    page.getByRole("checkbox", { name: "Mark reviewed: src/web/session.ts", exact: true }),
  ).toBeChecked();
});

test("wraps long lines instead of widening the diff", async ({ page }) => {
  await page.goto("/");
  await ready(page);
  await bundle(page, `foo\n${"wrapped ".repeat(80)}\nbar\n`);
  for (const layout of ["unified", "split"]) {
    if (layout === "split") {
      await page.locator(".jj-header-actions > button.jj-header-action").click();
      await ready(page);
    }
    const scroll = page.locator(".jj-diff-scroll");
    expect(
      await scroll.evaluate((element) => element.scrollWidth - element.clientWidth),
      layout,
    ).toBeLessThanOrEqual(1);
    const cell = page.locator(".jj-diff-cell", { hasText: "wrapped wrapped" }).last();
    expect((await cell.boundingBox())!.height, layout).toBeGreaterThan(19 * 2);
  }
});

test("a reviewed file keeps its diff on a wide screen", async ({ page }) => {
  await page.goto("/");
  await ready(page);
  await bundle(page);
  await page.getByRole("checkbox", { name: "Mark reviewed", exact: true }).click();
  await ready(page);
  await expect(page.getByRole("checkbox", { name: "Mark reviewed", exact: true })).toBeChecked();
  await expect(page.locator(".jj-diff-cell").first()).toBeVisible();
});

test("a shown image preview replaces its source", async ({ page }) => {
  await page.goto("/");
  await ready(page);
  const svg = (size: number) =>
    `<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}"></svg>\n`;
  const change = Buffer.from(
    JSON.stringify({
      schemaVersion: 1,
      repositoryId: "test/repository",
      changeId: "stable-change",
      title: "Images",
      files: [
        { path: "fine.svg", reviewIdentity: "1", before: svg(8), after: svg(16) },
        { path: "broken.svg", reviewIdentity: "3", before: svg(8), after: "<svg\n" },
      ],
    }),
  );
  await page
    .getByLabel("Import change", { exact: true })
    .setInputFiles({ name: "change.json", mimeType: "application/json", buffer: change });
  await ready(page);
  await expect(page.locator(".jj-image-side img")).toHaveCount(2);
  await expect(page.locator(".jj-diff-cell")).toHaveCount(0);
  await page.getByRole("button", { name: "Show source", exact: true }).click();
  await page
    .getByRole("button", { name: /^Add note: After/ })
    .first()
    .click();
  await page
    .getByRole("textbox", { name: "Write a review note", exact: true })
    .fill("Check the size");
  await page.getByRole("button", { name: "Save note", exact: true }).click();
  await ready(page);
  await page.getByRole("button", { name: "broken.svg", exact: true }).click();
  await ready(page);
  await expect(page.locator(".jj-diff-cell").first()).toBeVisible();
  await page.getByRole("button", { name: "fine.svg", exact: true }).click();
  await ready(page);
  await expect(page.locator(".jj-review-note.jj-current")).toContainText("Check the size");
  await page.getByRole("button", { name: "Resolve", exact: true }).click();
  await ready(page);
  await expect(page.locator(".jj-diff-cell").first()).toBeVisible();
  await page
    .getByRole("button", { name: /^Add note: After/ })
    .first()
    .click();
  await page
    .getByRole("textbox", { name: "Write a review note", exact: true })
    .fill("Keep this draft");
  await page
    .getByLabel("Import change", { exact: true })
    .setInputFiles({ name: "change.json", mimeType: "application/json", buffer: change });
  await ready(page);
  await expect(page.getByRole("textbox", { name: "Write a review note", exact: true })).toHaveValue(
    "Keep this draft",
  );
  await expect(page.locator(".jj-image-side img")).toHaveCount(2);
});

test("gives each file kind its own colour and shows the open file icon", async ({ page }) => {
  await page.goto("/");
  await ready(page);
  await page.getByLabel("Import change", { exact: true }).setInputFiles({
    name: "change.json",
    mimeType: "application/json",
    buffer: Buffer.from(
      JSON.stringify({
        schemaVersion: 1,
        repositoryId: "test/repository",
        changeId: "stable-change",
        title: "Kinds",
        files: [
          { path: "added.rs", reviewIdentity: "1", before: "", after: "a\n" },
          { path: "changed.rs", reviewIdentity: "2", before: "a\n", after: "b\n" },
          { path: "removed.rs", reviewIdentity: "3", before: "a\n", after: "" },
          { path: "moved.rs", oldPath: "old.rs", reviewIdentity: "4", before: "a\n", after: "a\n" },
        ],
      }),
    ),
  });
  await ready(page);
  const colours = await page
    .locator(".jj-file-row .jj-kind-badge")
    .evaluateAll((badges) => badges.map((badge) => getComputedStyle(badge).color));
  expect(new Set(colours).size).toBe(4);
  await expect(page.locator(".jj-file-title .jj-seti")).toHaveCount(1);
  expect(
    await page.evaluate(async () => {
      await document.fonts.ready;
      return document.fonts.check('16px "JayJay Seti"', "\ue001");
    }),
  ).toBe(true);
});

test("ignores a slow syntax result after selecting another file", async ({ page }) => {
  await page.addInitScript(() => {
    const OriginalWorker = window.Worker;
    window.Worker = class extends OriginalWorker {
      constructor(url: string | URL, options?: WorkerOptions) {
        super(url, options);
        this.addEventListener("message", (event) => {
          const result = event.data.result;
          const file = result?.overview?.files[result.file]?.path;
          if (file) document.documentElement.dataset.workerFile = file;
        });
      }
    };
  });
  let release: () => void = () => {};
  const blocked = new Promise<void>((resolve) => {
    release = resolve;
  });
  let requested: () => void = () => {};
  const requestStarted = new Promise<void>((resolve) => {
    requested = resolve;
  });
  await page.route("**/assets/typescript-*.wasm", async (route) => {
    requested();
    await blocked;
    await route.continue();
  });
  await page.goto("/");
  await ready(page);
  await page.getByRole("button", { name: "src/web/session.ts", exact: true }).click();
  await requestStarted;
  await page.getByRole("button", { name: "src/greeting.rs", exact: true }).click();
  await ready(page);
  release();
  await expect(page.locator("html")).toHaveAttribute("data-worker-file", "src/web/session.ts");
  await page.evaluate(
    () =>
      new Promise<void>((resolve) =>
        requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
      ),
  );
  await expect(page.locator(".jj-file-heading h2")).toHaveText("src/greeting.rs");
  await expect(page.getByRole("button", { name: "src/greeting.rs", exact: true })).toHaveAttribute(
    "aria-current",
    "true",
  );
});

test("keeps a host's generic class and token names out of the review", async ({ page }) => {
  await page.goto("/");
  await ready(page);
  const fingerprint = () =>
    page.locator(".jj-review-workspace").evaluate((root) => {
      const nodes = [root, ...root.querySelectorAll("*")];
      return JSON.stringify({
        tokens: ["--jj-accent", "--jj-surface", "--jj-ink"].map((name) =>
          getComputedStyle(root).getPropertyValue(name).trim(),
        ),
        styles: nodes.map((node) => {
          const computed = getComputedStyle(node);
          return [
            computed.color,
            computed.backgroundColor,
            computed.display,
            computed.borderTopWidth,
          ];
        }),
      });
    });
  const before = await fingerprint();
  await page.addStyleTag({
    content: `
    .active, .label, .new, .primary { color: rgb(255, 0, 0); background: rgb(255, 0, 255); display: none; border-width: 9px; }
    * { --page: rgb(1, 2, 3); --surface: rgb(4, 5, 6); --ink: rgb(7, 8, 9); --accent: rgb(10, 11, 12); }
  `,
  });
  expect(await fingerprint()).toBe(before);
});

test("a very long diff renders its first rows until the reader asks for the rest", async ({
  page,
}) => {
  await page.goto("/");
  await ready(page);
  const lines = Array.from({ length: 6000 }, (_, line) => `line ${line}\n`).join("");
  await bundle(page, lines);
  const rows = page.locator(".jj-diff-row");
  await expect(rows).toHaveCount(2000);
  const group = page.getByRole("checkbox", { name: /Change group 1/ });
  await expect(group).toBeDisabled();
  await page.getByRole("button", { name: "Show the rest of this diff" }).click();
  await expect(rows).toHaveCount(6002);
  await expect(group).toBeEnabled();
});

test("the row limit stops before a change group rather than inside it", async ({ page }) => {
  await page.goto("/");
  await ready(page);
  const before = Array.from({ length: 3000 }, (_, line) => `line ${line}\n`);
  const after = before.map((text, line) =>
    line < 700 || (line >= 800 && line < 2000) ? `edited ${text}` : text,
  );
  await page.getByLabel("Import change", { exact: true }).setInputFiles({
    name: "change.json",
    mimeType: "application/json",
    buffer: Buffer.from(
      JSON.stringify({
        schemaVersion: 1,
        repositoryId: "test/repository",
        changeId: "stable-change",
        title: "Two groups",
        files: [
          { path: "a.txt", reviewIdentity: "1", before: before.join(""), after: after.join("") },
        ],
      }),
    ),
  });
  await ready(page);
  const groups = page.locator(".jj-group-toggle");
  await expect(groups).toHaveCount(1);
  await expect(groups).toBeEnabled();
  expect(await page.locator(".jj-diff-row").count()).toBeLessThan(2000);
  await page.getByRole("button", { name: "Show the rest of this diff" }).click();
  await expect(groups).toHaveCount(2);
});

test("a file row gives its folder under the name in the tree and the flat list", async ({
  page,
}) => {
  await page.goto("/");
  await ready(page);
  const row = page.locator(".jj-file-row", {
    has: page.getByRole("button", { name: "src/web/session.ts", exact: true }),
  });
  await expect(row.locator(".jj-file-name")).toHaveText("session.ts");
  await expect(row.locator(".jj-file-path")).toHaveText("src/web");
  await page.getByRole("button", { name: "Showing files as a tree", exact: true }).click();
  await expect(row.locator(".jj-file-path")).toHaveText("src/web");
});

test("one list folds files, and a picked file shows alone until Show all returns", async ({
  page,
}) => {
  await page.goto("/");
  await ready(page);
  const sections = page.locator(".jj-file-section");
  const expanded = page.locator('.jj-fold-toggle[aria-expanded="true"]');
  const current = page.locator('.jj-file-select[aria-current="true"]');
  const oneList = page.getByRole("button", { name: "Show all files' diffs in one list" });
  const filesTop = () =>
    page.locator(".jj-file-column").evaluate((column) => column.getBoundingClientRect().top);
  const top = await filesTop();
  await oneList.click();
  expect(await filesTop()).toBe(top);
  await expect(sections).toHaveCount(await page.locator(".jj-file-rows .jj-file-select").count());
  await expect(current).toHaveCount(0);

  const open = await expanded.count();
  await sections.nth(0).locator(".jj-fold-toggle").click();
  await expect(expanded).toHaveCount(open - 1);
  await expect(sections.nth(0).locator(".jj-diff-row")).toHaveCount(0);
  await page.getByRole("button", { name: "Collapse All" }).click();
  await expect(expanded).toHaveCount(0);
  await page.getByRole("button", { name: "Expand All" }).click();
  await expect(expanded).toHaveCount(await sections.count());

  await page.locator('.jj-file-select[data-file="2"]').click();
  await ready(page);
  await expect(sections).toHaveCount(0);
  await expect(current).toHaveAttribute("data-file", "2");
  await expect(oneList).toHaveAttribute("aria-pressed", "false");

  await oneList.click();
  await expect(oneList).toHaveAttribute("aria-pressed", "true");
  await expect
    .poll(() =>
      page.locator(".jj-file-sections").evaluate((list) => {
        const section = list.querySelector('.jj-file-section[data-file="2"]')!;
        return Math.abs(section.getBoundingClientRect().top - list.getBoundingClientRect().top);
      }),
    )
    .toBeLessThanOrEqual(1);

  const rows = page.locator(".jj-file-rows .jj-file-select");
  await rows.nth(0).focus();
  await page.keyboard.press("ArrowDown");
  await expect(rows.nth(1)).toBeFocused();
});

test("one list unfolds a collapsed file to show a located note and keeps a draft when its file is picked", async ({
  page,
}) => {
  await page.goto("/");
  await ready(page);
  await page.getByRole("button", { name: "Add note: After 5", exact: true }).click();
  await page.getByRole("textbox", { name: "Write a review note", exact: true }).fill("Check this");
  await page.getByRole("button", { name: "Save note", exact: true }).click();
  await ready(page);
  await page.getByRole("button", { name: "Show all files' diffs in one list" }).click();
  await page.getByRole("button", { name: "Collapse All" }).click();
  await page.locator(".jj-notes-banner button").first().click();
  await ready(page);
  const greeting = page.locator('.jj-diff-scroll[data-path="src/greeting.rs"]');
  await expect(greeting.getByText("Check this")).toBeVisible();

  await page.getByRole("button", { name: "Expand All" }).click();
  await page
    .locator('.jj-file-section[data-file="1"] button[aria-label^="Add note"]')
    .first()
    .click();
  const draft = page.getByRole("textbox", { name: "Write a review note", exact: true });
  await draft.fill("Keep this draft");
  await page.locator('.jj-file-select[data-file="1"]').click();
  await ready(page);
  await expect(draft).toHaveValue("Keep this draft");
});

test("a moved block's badge jumps to where its lines went", async ({ page }) => {
  const block = "fn helper(x: i32) -> i32 {\n    let doubled = x * 2;\n    doubled + 1\n}\n";
  const filler = Array.from({ length: 6 }, (_, i) => `fn keep_${i}() -> i32 { ${i} }\n`).join("");
  await page.goto("/");
  await ready(page);
  await page.getByLabel("Import change", { exact: true }).setInputFiles({
    name: "change.json",
    mimeType: "application/json",
    buffer: Buffer.from(
      JSON.stringify({
        schemaVersion: 1,
        repositoryId: "test/repository",
        changeId: "stable-change",
        title: "Moved",
        files: [
          {
            path: "moved.rs",
            reviewIdentity: "1",
            before: `${block}\n${filler}`,
            after: `${filler}\n${block}`,
          },
        ],
      }),
    ),
  });
  await ready(page);
  await page.locator(".jj-moved-badge", { hasText: "→ L8" }).click();
  await expect(page.locator('.jj-diff-cell[data-side="new"][data-line="8"]')).toBeFocused();
});

test("image overlays share pixel coordinates through swipe, zoom and pan", async ({ page }) => {
  await page.goto("/");
  await ready(page);
  const svg = (width: number, color: string) =>
    `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="100"><rect width="160" height="100" fill="${color}"/><rect x="80" width="1" height="100" fill="black"/></svg>\n`;
  const importImages = () =>
    page.getByLabel("Import change", { exact: true }).setInputFiles({
      name: "images.json",
      mimeType: "application/json",
      buffer: Buffer.from(
        JSON.stringify({
          schemaVersion: 1,
          repositoryId: "test/repository",
          changeId: "overlay",
          title: "Image comparison",
          files: [
            {
              path: "colors.svg",
              reviewIdentity: "1",
              before: svg(140, "red"),
              after: svg(160, "blue"),
            },
          ],
        }),
      ),
    });
  await importImages();
  await ready(page);
  const modes = page.locator(".jj-file-heading").getByRole("group", { name: "Image comparison" });
  const mode = (name: string) => modes.getByRole("button", { name });
  await expect(mode("Side-by-side")).toHaveAttribute("aria-pressed", "true");
  await mode("Swipe").click();
  const canvas = page.locator(".jj-image-stack canvas");
  const pixel = (x: number) =>
    canvas.evaluate(
      (el: HTMLCanvasElement, x) => Array.from(el.getContext("2d")!.getImageData(x, 40, 1, 1).data),
      x,
    );
  await expect(canvas).toBeVisible();
  expect(await pixel(60)).toEqual([255, 0, 0, 255]);
  expect(await pixel(100)).toEqual([0, 0, 255, 255]);
  const divider = page.getByRole("slider", { name: "Image comparison divider" });
  const box = (await canvas.boundingBox())!;
  const move = (x: number) => page.mouse.move(box.x + box.width * x, box.y + box.height / 2);
  await move(0.5);
  await page.mouse.down();
  await move(0.75);
  await page.mouse.up();
  expect(await pixel(100)).toEqual([255, 0, 0, 255]);
  await divider.press("ArrowLeft");
  await expect(divider).toHaveAttribute("aria-valuenow", "70");
  await canvas.dblclick();
  expect(await pixel(80)).toEqual([0, 0, 0, 255]);
  await move(0.5);
  await page.mouse.down();
  await move(0.75);
  await page.mouse.up();
  expect(await pixel(80)).toEqual([255, 0, 0, 255]);
  await canvas.dblclick();
  await move(0.5);
  await page.keyboard.down("Control");
  await page.mouse.wheel(0, -200);
  await page.keyboard.up("Control");
  expect(await pixel(84)).toEqual([0, 0, 0, 255]);
  await canvas.dblclick();
  await move(0.7);
  await page.mouse.down();
  await move(1.03);
  await expect(divider).toHaveAttribute("aria-valuenow", "100");
  expect(await pixel(159)).toEqual([0, 0, 0, 0]);
  await move(-0.03);
  await page.mouse.up();
  await expect(divider).toHaveAttribute("aria-valuenow", "0");
  expect(await pixel(0)).toEqual([0, 0, 255, 255]);
  await mode("Onion skin").click();
  await page.getByRole("slider", { name: /After opacity/ }).press("Home");
  expect(await pixel(100)).toEqual([255, 0, 0, 255]);
  await page.reload();
  await ready(page);
  await importImages();
  await ready(page);
  await expect(mode("Onion skin")).toHaveAttribute("aria-pressed", "true");
});
