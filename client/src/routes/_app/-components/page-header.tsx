import { SidebarTrigger, useSidebar } from "@/components/ui/sidebar"
import { desktop } from "@/integrations/desktop"
import { cn } from "@/lib/utils"

interface PageHeaderProps {
  title: string
  className?: string
}

export function PageHeader({ title, className }: PageHeaderProps) {
  const { isMobile, state } = useSidebar()
  const besideTrafficLights =
    desktop.isNative && (isMobile || state === "collapsed")

  return (
    <header
      data-tauri-drag-region
      className={cn(
        "flex h-12 shrink-0 items-center gap-2 px-3",
        besideTrafficLights && "pl-21",
        className
      )}
    >
      <SidebarTrigger />
      <h1 data-tauri-drag-region className="truncate text-sm font-medium">
        {title}
      </h1>
    </header>
  )
}
