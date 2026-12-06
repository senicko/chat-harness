import {
  EnrichedMarkdownText,
  type MarkdownStyle,
} from "react-native-enriched-markdown"

const TEXT = {
  fontFamily: "inherit",
  fontSize: 16,
  lineHeight: 28,
  color: "var(--foreground)",
  marginBottom: 16,
}

const HEADING = {
  fontFamily: "inherit",
  fontWeight: "600",
  color: "var(--foreground)",
  marginTop: 8,
  marginBottom: 12,
}

const markdownStyle: MarkdownStyle = {
  paragraph: TEXT,
  h1: { ...HEADING, fontSize: 24, lineHeight: 32 },
  h2: { ...HEADING, fontSize: 20, lineHeight: 28 },
  h3: { ...HEADING, fontSize: 18, lineHeight: 26 },
  h4: { ...HEADING, fontSize: 16, lineHeight: 24 },
  h5: { ...HEADING, fontSize: 16, lineHeight: 24 },
  h6: { ...HEADING, fontSize: 16, lineHeight: 24 },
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
  codeBlock: {
    fontSize: 14,
    lineHeight: 22,
    color: "var(--foreground)",
    backgroundColor: "var(--muted)",
    borderColor: "var(--border)",
    borderRadius: 12,
    marginBottom: 16,
  },
  code: {
    color: "var(--foreground)",
    backgroundColor: "var(--muted)",
    borderColor: "var(--border)",
  },
  link: { color: "var(--primary)", underline: true },
  strikethrough: { color: "var(--muted-foreground)" },
  thematicBreak: { color: "var(--border)" },
  table: {
    ...TEXT,
    borderColor: "var(--border)",
    headerBackgroundColor: "var(--muted)",
    headerTextColor: "var(--foreground)",
    rowEvenBackgroundColor: "transparent",
    rowOddBackgroundColor: "transparent",
  },
  math: {
    color: "var(--foreground)",
    backgroundColor: "transparent",
    marginBottom: 16,
  },
  inlineMath: { color: "var(--foreground)" },
}

/** Renders Markdown, including partial Markdown that is still streaming in. */
export function Markdown({ markdown }: { markdown: string }) {
  return (
    // Restores the list markers that the Tailwind preflight removes.
    <div className="[&_ol]:list-decimal [&_ul]:list-disc [&_ul_ul]:list-[circle]">
      <EnrichedMarkdownText
        markdown={markdown}
        markdownStyle={markdownStyle}
        // Without a color the selection highlight is transparent.
        selectionColor="Highlight"
      />
    </div>
  )
}
