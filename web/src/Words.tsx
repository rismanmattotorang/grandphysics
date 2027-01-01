import katex from "katex";
import { Fragment } from "react";

/** Comments of Lean files: paragraphs with `code`, **bold** and $math$. Everything else stays plain text. */
export default function Words({ text, className }: { text: string; className?: string }) {
  return text
    .split(/\n\s*\n/)
    .filter((p) => p.trim())
    .map((p, i) => (
      <p key={i} className={className}>
        {p.split(/(`[^`]+`|\*\*[^*]+\*\*|\$[^$\n]+\$)/).map((s, k) => {
          const inner = s.slice(1, -1);
          if (s.length > 2 && s.startsWith("`")) return <code key={k}>{inner}</code>;
          if (s.length > 4 && s.startsWith("**")) return <strong key={k}>{s.slice(2, -2)}</strong>;
          // KaTeX escapes its input, and leaves what it cannot read as it is.
          if (s.length > 2 && s.startsWith("$")) return <span key={k} dangerouslySetInnerHTML={{ __html: katex.renderToString(inner, { throwOnError: false }) }} />;
          // Lines are broken by hand in the source. Only lists keep their breaks.
          return <Fragment key={k}>{s.replace(/\n(?!\s*([-*]|\d+\.)\s)/g, " ")}</Fragment>;
        })}
      </p>
    ));
}
