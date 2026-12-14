import {
  EnrichedMarkdownText,
  type MarkdownRenderers,
  type MarkdownStyle,
} from "react-native-enriched-markdown"

import { CodeBlock } from "@/components/code-block"

const TEXT = {
  fontFamily: "inherit",
  fontSize: 15,
  lineHeight: 23,
  color: "var(--foreground)",
  marginBottom: 14,
}

const HEADING = {
  fontFamily: "inherit",
  fontWeight: "600",
  color: "var(--foreground)",
  marginTop: 8,
  marginBottom: 10,
}

const markdownStyle: MarkdownStyle = {
  paragraph: TEXT,
  h1: { ...HEADING, fontSize: 22, lineHeight: 28 },
  h2: { ...HEADING, fontSize: 19, lineHeight: 26 },
  h3: { ...HEADING, fontSize: 17, lineHeight: 24 },
  h4: { ...HEADING, fontSize: 17, lineHeight: 24 },
  h5: { ...HEADING, fontSize: 17, lineHeight: 24 },
  h6: { ...HEADING, fontSize: 17, lineHeight: 24 },
  list: {
    ...TEXT,
    bulletColor: "var(--muted-foreground)",
    markerColor: "var(--muted-foreground)",
    itemSpacing: 4,
  },
  blockquote: {
    ...TEXT,
    color: "var(--muted-foreground)",
    borderColor: "var(--border)",
    backgroundColor: "transparent",
  },
  codeBlock: { marginBottom: 14 },
  code: {
    fontFamily: "var(--font-mono)",
    fontSize: TEXT.fontSize - 2,
    color: "var(--foreground)",
    backgroundColor: "var(--muted)",
    borderColor: "var(--border)",
  },
  link: { color: "var(--primary)", underline: true },
  strikethrough: { color: "var(--muted-foreground)" },
  thematicBreak: { color: "var(--border)" },
  table: {
    ...TEXT,
    fontSize: 13,
    lineHeight: 18,
    borderColor: "var(--border)",
    headerBackgroundColor: "var(--muted)",
    headerTextColor: "var(--foreground)",
    rowEvenBackgroundColor: "transparent",
    rowOddBackgroundColor: "transparent",
  },
  math: {
    color: "var(--foreground)",
    backgroundColor: "transparent",
    marginBottom: 14,
  },
  inlineMath: { color: "var(--foreground)" },
}

const renderers: MarkdownRenderers = {
  code: (block) => <CodeBlock code={block.code} language={block.language} />,
}

/** Renders Markdown, including partial Markdown that is still streaming in. */
export function Markdown({ markdown }: { markdown: string }) {
  return (
    // Restores the list markers that the Tailwind preflight removes.
    <div className="[&_ol]:list-decimal [&_ul]:list-disc [&_ul_ul]:list-[circle]">
      <EnrichedMarkdownText
        markdown={markdown}
        markdownStyle={markdownStyle}
        renderers={renderers}
        // Without a color the selection highlight is transparent.
        selectionColor="Highlight"
      />
    </div>
  )
}
