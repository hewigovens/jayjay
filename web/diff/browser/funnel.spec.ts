import { expect, test } from "@playwright/test";
import { openPull } from "./pullFixture";

test("landing page teaches the host-swap trick and provides a bookmarklet", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator(".landing-swap")).toContainText("github.com");
  const bookmarklet = page.getByRole("link", { name: "Open in JayJay Diff" });
  await expect(bookmarklet).toHaveAttribute("href", /^javascript:/);
  await bookmarklet.click();
  await expect(page.getByRole("status")).toContainText("bookmarks bar");
});

test("pull request header copies the diff link and opens the JayJay dialog", async ({ page }) => {
  await page.addInitScript(() => {
    Object.defineProperty(navigator, "clipboard", {
      value: {
        async writeText(text: string) {
          sessionStorage.setItem("copied-text", text);
        },
      },
      configurable: true,
    });
  });
  await openPull(page);

  await page.getByRole("button", { name: "Copy diff link" }).click();
  await expect(page.getByRole("status")).toContainText("Diff link copied");
  expect(await page.evaluate(() => sessionStorage.getItem("copied-text"))).toMatch(
    /\/octo\/demo\/pull\/7$/,
  );

  const openTrigger = page.getByRole("button", { name: "Open in JayJay" });
  await openTrigger.click();
  const dialog = page.getByRole("dialog", { name: "Open in JayJay" });
  await expect(dialog).toBeVisible();
  await expect(dialog).toContainText("jayjay import https://github.com/octo/demo/pull/7");

  await dialog.getByRole("radio", { name: "Linux" }).click();
  await expect(dialog).toContainText("https://jayjay.hewig.dev/install.sh");
  await dialog.getByRole("radio", { name: "Windows" }).click();
  await expect(dialog).toContainText("winget install hewig.JayJay");

  await dialog.getByRole("button", { name: "Copy command" }).first().click();
  expect(await page.evaluate(() => sessionStorage.getItem("copied-text"))).toBe(
    "jayjay import https://github.com/octo/demo/pull/7",
  );

  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await expect(openTrigger).toBeFocused();
});
