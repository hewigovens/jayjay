/** @jsxRuntime automatic */

const glyphs = {
  renamed: "M12 3a9 9 0 1 0 0 18a9 9 0 0 0 0-18M8 12h8M13 9l3 3-3 3",
  copied: "M9 9h11v11H9zM5 15V4h11",
};

// The desktop app's placeholder for a rename or copy that left the contents alone.
export function SameContentMessage({
  copied,
  title,
  description,
}: {
  copied: boolean;
  title: string;
  description?: string | null;
}) {
  return (
    <div className="jj-diff-placeholder">
      <svg
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.6"
        strokeLinecap="round"
        strokeLinejoin="round"
        aria-hidden="true"
      >
        <path d={copied ? glyphs.copied : glyphs.renamed} />
      </svg>
      <strong>{title}</strong>
      {description && <p>{description}</p>}
    </div>
  );
}
