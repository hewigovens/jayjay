import { useEffect, useState } from "react";
import { ToolButton } from "@jayjay/review-web/react";
import type { Labels } from "@jayjay/review-web/types";
import { shareDiffUrl } from "../../github/appCommands";
import type { ReviewRef } from "../../github/ReviewRef";
import { ApprovedIcon, LinkIcon } from "../icons";

export function CopyLinkButton({ labels, pull }: { labels: Labels; pull: ReviewRef }) {
  const [state, setState] = useState<"idle" | "copied" | "manual">("idle");
  const url = shareDiffUrl(location.origin, pull);

  useEffect(() => {
    setState("idle");
  }, [url]);

  useEffect(() => {
    if (state !== "copied") return;
    const timeout = setTimeout(() => setState("idle"), 2500);
    return () => clearTimeout(timeout);
  }, [state]);

  async function copy() {
    if (state === "manual") {
      setState("idle");
      return;
    }
    try {
      await navigator.clipboard.writeText(url);
      setState("copied");
    } catch {
      setState("manual");
    }
  }

  return (
    <span className="share-notes">
      {(state === "copied" || state === "manual") && (
        <span role="status" className="share-feedback">
          {state === "copied" ? labels.pullDiffLinkCopied : labels.pullShareCopyFailed}
          {state === "manual" && (
            <input
              className="share-url"
              readOnly
              value={url}
              aria-label={labels.pullShareLink}
              onFocus={(event) => event.currentTarget.select()}
              onKeyDown={(event) => {
                if (event.key === "Escape") setState("idle");
              }}
            />
          )}
        </span>
      )}
      <ToolButton
        className={state === "copied" ? "pull-link-copied" : undefined}
        label={labels.pullCopyDiffLink}
        onClick={() => void copy()}
      >
        {state === "copied" ? <ApprovedIcon /> : <LinkIcon />}
      </ToolButton>
    </span>
  );
}
