import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { Labels } from "../../model/diff";
import type { Preview } from "./ImageDiff";

const clamp = (value: number, min: number, max: number) => Math.max(min, Math.min(max, value));
const percent = (value: number) => clamp(Math.round(value), 0, 100);

/** Magnification and the image origin, as fractions of the canvas. */
interface View {
  zoom: number;
  x: number;
  y: number;
}
interface Anchor {
  x: number;
  y: number;
}
function pointIn(element: Element, event: { clientX: number; clientY: number }): Anchor {
  const rect = element.getBoundingClientRect();
  return {
    x: (event.clientX - rect.left) / rect.width,
    y: (event.clientY - rect.top) / rect.height,
  };
}
function magnified(view: View, zoom: number, anchor: Anchor): View {
  const keep = (at: number, position: number) =>
    clamp(at + ((position - at) * zoom) / view.zoom, 1 - zoom, 0);
  return { zoom, x: keep(anchor.x, view.x), y: keep(anchor.y, view.y) };
}

export function ImageOverlay({
  before,
  after,
  mode,
  labels,
}: {
  before: Preview;
  after: Preview;
  mode: string;
  labels: Labels;
}) {
  const width = Math.max(before.width, after.width);
  const height = Math.max(before.height, after.height);
  // Bound the backing store even for a wide image compared with a tall one.
  const scale = Math.min(
    1,
    16384 / width,
    16384 / height,
    Math.sqrt(16_777_216 / (width * height)),
  );
  const backingWidth = Math.max(1, Math.floor(width * scale));
  const canvas = useRef<HTMLCanvasElement>(null);
  const [cutPercent, setCutPercent] = useState(50);
  const [opacity, setOpacity] = useState(50);
  const [view, setView] = useState<View>({ zoom: 1, x: 0, y: 0 });
  const drag = useRef<{ x: number; y: number } | null>(null);
  const swipe = mode === "swipe";
  const [amount, setAmount] = swipe ? [cutPercent, setCutPercent] : [opacity, setOpacity];
  useLayoutEffect(() => {
    const surface = canvas.current;
    if (!surface) return;
    const ctx = surface.getContext("2d");
    if (!ctx) return;
    ctx.clearRect(0, 0, width, height);
    ctx.save();
    ctx.scale(surface.width / width, surface.height / height);
    ctx.imageSmoothingEnabled = scale < 1;
    const draw = (side: Preview) =>
      ctx.drawImage(
        side.image,
        view.x * width,
        view.y * height,
        side.width * view.zoom,
        side.height * view.zoom,
      );
    if (swipe) {
      const cut = (width * amount) / 100;
      ctx.save();
      ctx.beginPath();
      ctx.rect(0, 0, cut, height);
      ctx.clip();
      draw(before);
      ctx.restore();
      ctx.beginPath();
      ctx.rect(cut, 0, width - cut, height);
      ctx.clip();
      draw(after);
    } else {
      ctx.globalAlpha = 1 - amount / 100;
      draw(before);
      ctx.globalCompositeOperation = "lighter";
      ctx.globalAlpha = amount / 100;
      draw(after);
    }
    ctx.restore();
  }, [before, after, mode, amount, view, width, height, swipe, scale]);
  useEffect(() => {
    const surface = canvas.current;
    if (!surface) return;
    // A trackpad pinch arrives as a Control wheel event, which would otherwise zoom the page.
    const wheel = (event: WheelEvent) => {
      if (!event.ctrlKey && !event.metaKey) return;
      event.preventDefault();
      const anchor = pointIn(surface, event);
      setView((view) =>
        magnified(view, clamp(view.zoom * Math.exp(-event.deltaY * 0.01), 1, 16), anchor),
      );
    };
    surface.addEventListener("wheel", wheel, { passive: false });
    return () => surface.removeEventListener("wheel", wheel);
  }, []);
  return (
    <div className="jj-image-overlay">
      {!swipe && (
        <label className="jj-image-opacity">
          {labels.imageOpacity}
          <input
            type="range"
            value={amount}
            aria-valuetext={`${amount}%`}
            onChange={(e) => setAmount(e.target.valueAsNumber)}
          />
        </label>
      )}
      <div className="jj-image-frame">
        <div
          className="jj-image-stack"
          style={{ width: `min(100%, ${width}px, ${(60 * width) / height}vh)` }}
        >
          <canvas
            ref={canvas}
            width={backingWidth}
            height={Math.max(1, Math.floor(height * scale))}
            aria-label={labels[mode]}
            style={{
              cursor: view.zoom > 1 ? "grab" : "zoom-in",
              // Sharp pixels only once each one covers a device pixel; a shrunk screenshot stays smooth.
              imageRendering:
                view.zoom * (canvas.current?.clientWidth ?? 0) >= backingWidth
                  ? "pixelated"
                  : undefined,
            }}
            onDoubleClick={(event) =>
              setView(magnified(view, view.zoom === 1 ? 2 : 1, pointIn(event.currentTarget, event)))
            }
            onPointerDown={(event) => {
              const el = event.currentTarget;
              el.setPointerCapture(event.pointerId);
              drag.current = {
                x: event.clientX / el.clientWidth - view.x,
                y: event.clientY / el.clientHeight - view.y,
              };
            }}
            onPointerMove={(event) => {
              if (!drag.current) return;
              const el = event.currentTarget;
              const pan = (position: number) => clamp(position, 1 - view.zoom, 0);
              setView({
                zoom: view.zoom,
                x: pan(event.clientX / el.clientWidth - drag.current.x),
                y: pan(event.clientY / el.clientHeight - drag.current.y),
              });
            }}
            onLostPointerCapture={() => {
              drag.current = null;
            }}
          />
          {swipe && (
            <div
              className="jj-image-cut"
              role="slider"
              tabIndex={0}
              aria-label={labels.imageDivider}
              aria-valuenow={amount}
              aria-valuetext={`${labels.before} ${amount}%`}
              style={{ left: `${amount}%` }}
              onPointerDown={(e) => e.currentTarget.setPointerCapture(e.pointerId)}
              onPointerMove={(e) => {
                if (!e.currentTarget.hasPointerCapture(e.pointerId)) return;
                const rect = e.currentTarget.parentElement!.getBoundingClientRect();
                setAmount(percent((100 * (e.clientX - rect.left)) / rect.width));
              }}
              onDoubleClick={() => setAmount(50)}
              onKeyDown={(e) => {
                if (e.key === "ArrowLeft") setAmount(percent(amount - 5));
                else if (e.key === "ArrowRight") setAmount(percent(amount + 5));
                else return;
                e.preventDefault();
                e.stopPropagation();
              }}
            />
          )}
        </div>
      </div>
    </div>
  );
}
