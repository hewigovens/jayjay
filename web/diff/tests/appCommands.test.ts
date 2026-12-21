import { describe, expect, test } from "vitest";
import {
  bookmarkletHref,
  cliImportCommand,
  detectPlatform,
  shareDiffUrl,
} from "../src/github/appCommands";

describe("detectPlatform", () => {
  test("maps common browser user agents", () => {
    expect(detectPlatform("Mozilla/5.0 (Macintosh; Intel Mac OS X 15_0)")).toBe("macos");
    expect(detectPlatform("Mozilla/5.0 (X11; Linux x86_64)")).toBe("linux");
    expect(detectPlatform("Mozilla/5.0 (Linux; Android 14; Pixel 7)")).toBe("macos");
    expect(detectPlatform("Mozilla/5.0 (Windows NT 10.0; Win64; x64)")).toBe("windows");
    expect(detectPlatform("Unknown")).toBe("macos");
  });
});

describe("cliImportCommand", () => {
  test("imports pull requests even when viewing a single commit in the pull request", () => {
    expect(cliImportCommand({ owner: "jj-vcs", repo: "jj", number: 6142 })).toBe(
      "jayjay import https://github.com/jj-vcs/jj/pull/6142",
    );
    expect(
      cliImportCommand({
        owner: "jj-vcs",
        repo: "jj",
        number: 6142,
        commit: "a".repeat(40),
      }),
    ).toBe("jayjay import https://github.com/jj-vcs/jj/pull/6142");
  });

  test("clones repositories for commits and comparisons", () => {
    expect(cliImportCommand({ owner: "octo", repo: "demo", sha: "abc1234" })).toBe(
      "jj git clone https://github.com/octo/demo.git",
    );
    expect(cliImportCommand({ owner: "octo", repo: "demo", base: "main", head: "feat" })).toBe(
      "jj git clone https://github.com/octo/demo.git",
    );
  });
});

describe("shareDiffUrl", () => {
  test("builds the canonical shareable URL for any review ref", () => {
    expect(
      shareDiffUrl("https://diff.hewig.dev/", { owner: "jj-vcs", repo: "jj", number: 42 }),
    ).toBe("https://diff.hewig.dev/jj-vcs/jj/pull/42");
    expect(
      shareDiffUrl("https://diff.hewig.dev", {
        owner: "octo",
        repo: "demo",
        base: "main",
        head: "feat",
      }),
    ).toBe("https://diff.hewig.dev/octo/demo/compare/main...feat");
  });
});

describe("bookmarkletHref", () => {
  test("targets github.com and strips trailing slashes from origin", () => {
    const href = bookmarkletHref("https://diff.hewig.dev/");
    expect(href.startsWith("javascript:")).toBe(true);
    expect(href).toContain('"https://diff.hewig.dev"');
    expect(href).toContain("github\\.com");
  });
});
