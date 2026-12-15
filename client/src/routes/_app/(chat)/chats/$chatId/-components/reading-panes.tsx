import type { ReactNode } from "react"
import { useDefaultLayout } from "react-resizable-panels"

import {
  ResizableHandle,
  ResizablePanel,
  ResizablePanelGroup,
} from "@/components/ui/resizable"

interface ReadingPanesProps {
  /** The chat column. */
  children: ReactNode
  /** Shown beside the chat when defined. */
  documentPane?: ReactNode
}

/** The chat beside an optional document pane. The split is resizable and saved. */
export function ReadingPanes({ children, documentPane }: ReadingPanesProps) {
  const paneLayout = useDefaultLayout({
    id: "chat-document",
    panelIds: documentPane ? ["chat", "document"] : ["chat"],
    storage: localStorage,
  })

  return (
    <ResizablePanelGroup
      orientation="horizontal"
      className="min-h-0 flex-1"
      {...paneLayout}
    >
      <ResizablePanel
        id="chat"
        minSize={320}
        className="relative flex bg-background"
      >
        {children}
      </ResizablePanel>
      {documentPane && (
        <>
          <ResizableHandle />
          <ResizablePanel id="document" minSize={320} className="flex">
            {documentPane}
          </ResizablePanel>
        </>
      )}
    </ResizablePanelGroup>
  )
}
