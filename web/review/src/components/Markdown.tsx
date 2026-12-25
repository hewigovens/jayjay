/** @jsxRuntime automatic */
import { useRef } from "react";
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
  useDiagrams(element, html, labels);
  return (
    <div
      ref={element}
      className={`jj-markdown ${className}`}
      dangerouslySetInnerHTML={{ __html: html }}
    />
  );
}
