import type { ReactNode } from "react"

interface SettingsPageProps {
  title: string
  children: ReactNode
}

/** A settings category with its title bar and a scrolling body. */
export function SettingsPage({ title, children }: SettingsPageProps) {
  return (
    <>
      <header
        data-tauri-drag-region
        className="flex h-12 shrink-0 items-center border-b px-6"
      >
        <h2 data-tauri-drag-region className="truncate text-sm font-medium">
          {title}
        </h2>
      </header>
      <div className="min-h-0 flex-1 overflow-y-auto">
        <div className="flex flex-col pb-10">{children}</div>
      </div>
    </>
  )
}
