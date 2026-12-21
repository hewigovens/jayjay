import { isPullRequest, reviewPath, type ReviewRef } from "./ReviewRef";

export type Platform = "macos" | "linux" | "windows";

export const installCommands: Record<Platform, string> = {
  macos: "brew install --cask jayjay",
  linux: "curl -fsSL https://jayjay.hewig.dev/install.sh | bash",
  windows: "winget install hewig.JayJay",
};

export const platformNames: Record<Platform, string> = {
  macos: "macOS",
  linux: "Linux",
  windows: "Windows",
};

export function detectPlatform(userAgent: string): Platform {
  if (/Windows/i.test(userAgent)) return "windows";
  if (/Mac|iPhone|iPad|iPod/i.test(userAgent)) return "macos";
  if (/Linux|X11/i.test(userAgent) && !/Android|CrOS/i.test(userAgent)) return "linux";
  return "macos";
}

export function cliImportCommand(target: ReviewRef): string {
  if (isPullRequest(target))
    return `jayjay import https://github.com/${target.owner}/${target.repo}/pull/${target.number}`;
  return `jj git clone https://github.com/${target.owner}/${target.repo}.git`;
}

export function shareDiffUrl(origin: string, target: ReviewRef): string {
  return `${origin.replace(/\/$/, "")}${reviewPath(target)}`;
}

export function bookmarkletHref(origin: string): string {
  const clean = origin.replace(/\/$/, "");
  return `javascript:(()=>{if(/^(www\\.)?github\\.com$/i.test(location.hostname))location.href=${JSON.stringify(clean)}+location.pathname+location.search;})()`;
}
