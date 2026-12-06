import { SidebarTrigger } from "@/components/ui/sidebar"

export function PageHeader({ title }: { title: string }) {
  return (
    <header className="flex h-12 shrink-0 items-center gap-2 px-3">
      <SidebarTrigger />
      <h1 className="truncate text-sm font-medium">{title}</h1>
    </header>
  )
}
