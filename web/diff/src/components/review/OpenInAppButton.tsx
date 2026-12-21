import { useEffect, useId, useRef, useState } from "react";
import { Dialog, ToolButton } from "@jayjay/review-web/react";
import type { Labels } from "@jayjay/review-web/types";
import {
  cliImportCommand,
  detectPlatform,
  installCommands,
  platformNames,
  type Platform,
} from "../../github/appCommands";
import type { ReviewRef } from "../../github/ReviewRef";
import { ApprovedIcon, CopyIcon } from "../icons";

const appInstallUrl = "https://jayjay.hewig.dev/#install";
const platforms: readonly Platform[] = ["macos", "linux", "windows"];

function CommandRow({
  command,
  copyLabel,
  copiedLabel,
}: {
  command: string;
  copyLabel: string;
  copiedLabel: string;
}) {
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    setCopied(false);
  }, [command]);

  useEffect(() => {
    if (!copied) return;
    const timeout = setTimeout(() => setCopied(false), 2000);
    return () => clearTimeout(timeout);
  }, [copied]);

  async function copy() {
    try {
      await navigator.clipboard.writeText(command);
      setCopied(true);
    } catch {
      setCopied(false);
    }
  }

  return (
    <div className="open-app-cmd">
      <code tabIndex={0}>{command}</code>
      <button
        type="button"
        className={copied ? "open-app-copy open-app-copied" : "open-app-copy"}
        aria-label={copied ? copiedLabel : copyLabel}
        title={copied ? copiedLabel : copyLabel}
        onClick={() => void copy()}
      >
        {copied ? <ApprovedIcon /> : <CopyIcon />}
      </button>
    </div>
  );
}

export function OpenInAppButton({ labels, pull }: { labels: Labels; pull: ReviewRef }) {
  const group = useId();
  const [open, setOpen] = useState(false);
  const [platform, setPlatform] = useState<Platform>(() => detectPlatform(navigator.userAgent));
  const button = useRef<HTMLButtonElement>(null);
  const close = () => {
    setOpen(false);
    button.current?.focus();
  };

  return (
    <>
      <ToolButton
        ref={button}
        className="open-app-trigger"
        label={labels.pullOpenInApp}
        onClick={() => setOpen(true)}
      >
        <img src="/favicon.svg" alt="" width="16" height="16" />
        <span className="open-app-label">{labels.pullOpenInApp}</span>
      </ToolButton>
      {open && (
        <Dialog className="open-app-dialog" label={labels.pullOpenInApp} onClose={close}>
          <h2 className="open-app-heading">
            <img src="/favicon.svg" alt="" width="20" height="20" />
            {labels.pullOpenInApp}
          </h2>
          <p className="open-app-detail">{labels.pullOpenInAppDetail}</p>
          <section className="open-app-section" aria-labelledby={`${group}-checkout`}>
            <h3 id={`${group}-checkout`}>{labels.pullOpenInAppCheckout}</h3>
            <CommandRow
              command={cliImportCommand(pull)}
              copyLabel={labels.pullCopyCommand}
              copiedLabel={labels.pullCopied}
            />
          </section>
          <section className="open-app-section" aria-labelledby={`${group}-install`}>
            <h3 id={`${group}-install`}>{labels.pullOpenInAppInstall}</h3>
            <fieldset className="appearance-options" aria-label={labels.pullPlatform}>
              {platforms.map((item) => (
                <label key={item}>
                  <input
                    type="radio"
                    name={group}
                    value={item}
                    checked={platform === item}
                    onChange={() => setPlatform(item)}
                  />
                  <span>{platformNames[item]}</span>
                </label>
              ))}
            </fieldset>
            <CommandRow
              command={installCommands[platform]}
              copyLabel={labels.pullCopyCommand}
              copiedLabel={labels.pullCopied}
            />
          </section>
          <div className="open-app-footer">
            <a className="open-app-more" href={appInstallUrl} target="_blank" rel="noreferrer">
              {labels.pullOpenInAppMore}
            </a>
            <form method="dialog">
              <button>{labels.close}</button>
            </form>
          </div>
        </Dialog>
      )}
    </>
  );
}
