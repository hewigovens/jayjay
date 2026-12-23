/** @jsxRuntime automatic */
import { useMemo, useRef } from "react";
import { useDiagrams } from "../hooks/useDiagrams";
import type { Labels } from "../model/diff";

export function Markdown({
  html,
  labels,
  className = "",
}: {
  html: string;
  labels: Labels;
  className?: string;
}) {
  const element = useRef<HTMLDivElement>(null);
  // React resets innerHTML whenever this object changes identity, which would drop the drawn diagrams.
  const content = useMemo(() => ({ __html: html }), [html]);
  useDiagrams(element, html, labels);
  return (
    <div ref={element} className={`jj-markdown ${className}`} dangerouslySetInnerHTML={content} />
  );
}
