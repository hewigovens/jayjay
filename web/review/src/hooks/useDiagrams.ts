import { useLayoutEffect, type RefObject } from "react";
import type { Labels } from "../model/diff";

const options = {
  links: false,
  images: false,
  limit: 10_000,
  maxEdges: 500,
  outputLimit: 1_000_000,
  // The preview column is narrower than Pele's default, which would turn a changed flowchart vertical while its old version stays horizontal.
  directionBreakpoint: 480,
  sanitize,
};

// Pull request authors write these diagrams, and Mermaid lets them name any class, including the ones the review UI looks up.
function sanitize(svg: string): Node {
  const template = document.createElement("template");
  template.innerHTML = svg;
  for (const element of template.content.querySelectorAll("*")) {
    if (/^(script|style|foreignobject|image|use|iframe)$/i.test(element.localName)) {
      element.remove();
      continue;
    }
    for (const name of element.getAttributeNames())
      if (/^on|href$/i.test(name)) element.removeAttribute(name);
    for (const name of [...element.classList])
      if (!/^pele(-|$)/.test(name)) element.classList.remove(name);
  }
  return template.content;
}

/** Draws the Mermaid blocks in rendered Markdown; one that fails to draw stays as source. */
export function useDiagrams(
  container: RefObject<HTMLElement | null>,
  html: string,
  labels: Labels,
) {
  useLayoutEffect(() => {
    const blocks = [
      ...(container.current?.querySelectorAll<HTMLElement>("pre > code.language-mermaid") ?? []),
    ];
    if (!blocks.length) return;
    let cancelled = false;
    const restore: (() => void)[] = [];
    const draw = async (code: HTMLElement) => {
      const { detectType, load, mount } = await import("pele/lazy");
      const source = code.textContent;
      await load(detectType(source));
      const pre = code.parentElement;
      if (cancelled || !pre) return;
      const diagram = document.createElement("div");
      diagram.className = "jj-diagram";
      pre.replaceWith(diagram);
      const mounted = mount(diagram, source, {
        ...options,
        zoom: {
          labels: { zoomIn: labels.zoomIn, zoomOut: labels.zoomOut, reset: labels.resetZoom },
        },
      });
      const undo = () => {
        mounted.destroy();
        diagram.replaceWith(pre);
      };
      if (mounted.error) undo();
      else restore.push(undo);
    };
    for (const code of blocks)
      draw(code).catch((error: unknown) => console.warn("Mermaid diagram not drawn", error));
    return () => {
      cancelled = true;
      for (const undo of restore) undo();
    };
  }, [container, html, labels]);
}
