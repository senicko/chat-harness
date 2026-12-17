import { createContext, use, type ReactNode } from "react"

import type { TabId } from "@/store/use-reading-store"

interface ReadingLinks {
  /** Opens the document and page a citation link points at. Other links are ignored. */
  openCitation: (url: string) => void
  /** Opens the graph of an entity lookup in a document pane tab. */
  openGraph: (id: TabId) => void
}

const ReadingLinksContext = createContext<ReadingLinks | null>(null)

/** Gives the messages and documents below it the links that open in the document pane. */
export function ReadingLinksProvider({
  openCitation,
  openGraph,
  children,
}: ReadingLinks & { children: ReactNode }) {
  return (
    <ReadingLinksContext value={{ openCitation, openGraph }}>
      {children}
    </ReadingLinksContext>
  )
}

/** The links that open in the document pane. Throws outside a ReadingLinksProvider. */
export function useReadingLinks() {
  const links = use(ReadingLinksContext)

  if (!links) {
    throw new Error(
      "useReadingLinks must be used within a ReadingLinksProvider."
    )
  }

  return links
}
