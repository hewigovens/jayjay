import { expect, test } from "@playwright/test";
import { ready } from "./support";

const notebook = JSON.stringify({
  metadata: { language_info: { name: "python" } },
  cells: [
    { cell_type: "markdown", source: ["# Notebook Title"] },
    { cell_type: "code", source: ["print('hello')"] },
  ],
});

const sarif = JSON.stringify({
  version: "2.1.0",
  runs: [
    {
      tool: { driver: { name: "JayJay Scanner" } },
      results: [{ ruleId: "JJ001", message: { text: "Check this call." } }],
    },
  ],
});

test("opens a long change description in the Overview pane without expanding the header", async ({
  page,
}) => {
  await page.goto("/");
  await ready(page);
  const longBody = [
    "## Summary",
    "",
    ...Array.from({ length: 24 }, (_, i) => `- Change item ${i + 1} with **details**`),
  ].join("\n");
  await page.getByLabel("Import change", { exact: true }).setInputFiles({
    name: "overview.json",
    mimeType: "application/json",
    buffer: Buffer.from(
      JSON.stringify({
        schemaVersion: 1,
        repositoryId: "test/repository",
        changeId: "overview-change",
        title: "Long pull request",
        description: longBody,
        files: [{ path: "src/app.ts", reviewIdentity: "v1", before: "a\n", after: "b\n" }],
      }),
    ),
  });
  await ready(page);

  await expect(page.locator(".jj-change-header .jj-change-description")).toHaveCount(0);
  const overviewButton = page.getByRole("button", { name: "Overview", exact: true });
  await expect(overviewButton).toBeVisible();
  await overviewButton.click();
  await expect(page.locator(".jj-rich-document")).toContainText("Change item 24");

  // Esc or the Files button returns directly to the diff.
  await page.getByRole("button", { name: "Files", exact: true }).click();
  await expect(page.locator(".jj-diff-cell").first()).toBeVisible();

  await page.keyboard.press("o");
  await expect(page.locator(".jj-rich-document")).toContainText("Change item 24");
  await page.keyboard.press("Escape");
  await expect(page.locator(".jj-diff-cell").first()).toBeVisible();
});

test("renders Markdown, notebook, CSV, and SARIF rich diff previews", async ({ page }) => {
  await page.goto("/");
  await ready(page);
  await page.getByLabel("Import change", { exact: true }).setInputFiles({
    name: "rich.json",
    mimeType: "application/json",
    buffer: Buffer.from(
      JSON.stringify({
        schemaVersion: 1,
        repositoryId: "test/repository",
        changeId: "rich-change",
        title: "Rich diff formats",
        files: [
          {
            path: "README.md",
            reviewIdentity: "md",
            before: "# Old\n",
            after: "# Guide\n\nRendered **markdown** body.\n",
          },
          { path: "analysis.ipynb", reviewIdentity: "nb", before: "", after: notebook },
          {
            path: "metrics.csv",
            reviewIdentity: "csv",
            before: "metric,value\nlatency,12\n",
            after: "metric,value\nlatency,9\n",
          },
          { path: "report.sarif", reviewIdentity: "sarif", before: "", after: sarif },
        ],
      }),
    ),
  });
  await ready(page);

  // Markdown opens as source diff by default and switches to rendered preview on toggle.
  await expect(page.locator(".jj-diff-cell").first()).toBeVisible();
  await page.getByRole("button", { name: "Preview", exact: true }).click();
  await ready(page);
  await expect(page.locator(".jj-rich-document strong")).toHaveText("markdown");
  await page.getByRole("button", { name: "Preview", exact: true }).click();
  await ready(page);
  await expect(page.locator(".jj-diff-cell").first()).toBeVisible();

  // Notebook opens as projected Markdown diff with Preview and Source toggles.
  await page.getByRole("button", { name: "analysis.ipynb", exact: true }).click();
  await ready(page);
  await expect(page.locator(".jj-projection-banner")).toContainText("Notebook preview");
  await expect(page.locator(".jj-diff-scroll")).toContainText("print('hello')");
  await page.getByRole("button", { name: "Preview", exact: true }).click();
  await ready(page);
  await expect(page.locator(".jj-rich-document h1")).toHaveText("Notebook Title");
  await page.getByRole("button", { name: "Source", exact: true }).click();
  await ready(page);
  await expect(page.locator(".jj-diff-scroll")).toContainText('"cell_type"');

  // CSV opens as raw source by default and toggles to rendered table preview.
  await page.getByRole("button", { name: "metrics.csv", exact: true }).click();
  await ready(page);
  await expect(page.locator(".jj-diff-scroll")).toContainText("latency,9");
  await page.getByRole("button", { name: "Preview", exact: true }).click();
  await ready(page);
  await expect(page.locator(".jj-rich-document table td").first()).toHaveText("latency");

  // SARIF opens rendered by default and toggles to raw source.
  await page.getByRole("button", { name: "report.sarif", exact: true }).click();
  await ready(page);
  await expect(page.locator(".jj-projection-banner")).toContainText("SARIF report preview");
  await expect(page.locator(".jj-rich-document")).toContainText("JayJay Scanner");
  await page.getByRole("button", { name: "Preview", exact: true }).click();
  await ready(page);
  await expect(page.locator(".jj-diff-scroll")).toContainText('"ruleId"');
});

test("keeps notes reachable on projected notebooks when switching between source and diff", async ({
  page,
}) => {
  await page.goto("/");
  await ready(page);
  await page.getByLabel("Import change", { exact: true }).setInputFiles({
    name: "nb-note.json",
    mimeType: "application/json",
    buffer: Buffer.from(
      JSON.stringify({
        schemaVersion: 1,
        repositoryId: "test/repository",
        changeId: "nb-note-change",
        title: "Notebook notes",
        files: [{ path: "analysis.ipynb", reviewIdentity: "nb-1", before: "", after: notebook }],
      }),
    ),
  });
  await ready(page);

  await page.getByRole("button", { name: "Source", exact: true }).click();
  await ready(page);
  await page.getByRole("button", { name: "Add note: After 1", exact: true }).click();
  await page
    .getByRole("textbox", { name: "Write a review note", exact: true })
    .fill("Check notebook metadata");
  await page.getByRole("button", { name: "Save note", exact: true }).click();
  await ready(page);
  await expect(page.locator(".jj-diff-scroll")).toContainText("Check notebook metadata");

  // Switching back to the projected diff keeps the note visible in the banner instead of hiding it.
  await page.getByRole("button", { name: "Source", exact: true }).click();
  await ready(page);
  await expect(page.locator(".jj-projection-banner")).toContainText("Notebook preview");
  await expect(page.locator(".jj-notes-banner")).toContainText("Check notebook metadata");
});

test("draws Mermaid blocks in rendered Markdown and keeps a broken one as source", async ({
  page,
}) => {
  await page.goto("/");
  await ready(page);
  await page.getByLabel("Import change", { exact: true }).setInputFiles({
    name: "mermaid.json",
    mimeType: "application/json",
    buffer: Buffer.from(
      JSON.stringify({
        schemaVersion: 1,
        repositoryId: "test/repository",
        changeId: "mermaid-change",
        title: "Diagrams",
        files: [
          {
            path: "README.md",
            reviewIdentity: "mermaid",
            before: "# Guide\n",
            after:
              "# Guide\n\n```mermaid\nflowchart LR\n  A[Worker]:::jj-file-select -->|loads| B[Review]\n```\n\n```mermaid\nnot a diagram\n```\n",
          },
        ],
      }),
    ),
  });
  await ready(page);
  await page.getByRole("button", { name: "Preview", exact: true }).click();
  await ready(page);

  const diagram = page.locator(".jj-rich-document .jj-diagram svg");
  await expect(diagram).toHaveCount(1);
  await expect(diagram).toContainText("Worker");
  await expect(page.locator(".jj-rich-document pre")).toHaveText("not a diagram\n");
  // The review UI finds its own controls by class, so a diagram's author must not be able to name one.
  await expect(diagram.locator("[class*='jj-']")).toHaveCount(0);

  // Review state changes re-render the pane without dropping the drawn diagram.
  const reviewed = page.getByRole("checkbox", { name: "Mark reviewed", exact: true });
  await reviewed.click();
  await ready(page);
  await expect(reviewed).toBeChecked();
  await expect(diagram).toHaveCount(1);
});
