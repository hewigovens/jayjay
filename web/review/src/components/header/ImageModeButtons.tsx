/** @jsxRuntime automatic */
import type { ReactNode } from "react";
import { setImageMode, useImageMode } from "../../hooks/useImageMode";
import type { Labels } from "../../model/diff";
import imageModes from "../../wasm/imageModes.json";
import { OnionSkinIcon, SplitIcon, SwipeIcon } from "../icons";

const icons: Record<string, ReactNode> = {
  "side-by-side": <SplitIcon />,
  swipe: <SwipeIcon />,
  "onion-skin": <OnionSkinIcon />,
};

export function ImageModeButtons({ labels }: { labels: Labels }) {
  const mode = useImageMode();
  return (
    <div className="jj-image-modes" role="group" aria-label={labels.imageComparison}>
      {imageModes.map((id) => (
        <button
          key={id}
          className={`jj-header-action ${id === mode ? "jj-active" : ""}`}
          aria-pressed={id === mode}
          aria-label={labels[id]}
          title={labels[id]}
          onClick={() => setImageMode(id)}
        >
          {icons[id] ?? labels[id]}
        </button>
      ))}
    </div>
  );
}
