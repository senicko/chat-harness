import { useState, type FormEvent } from "react"
import { Link, useNavigate } from "@tanstack/react-router"
import { CpuIcon, PaletteIcon, SearchIcon } from "lucide-react"

import { Input } from "@/components/ui/input"

import { PageHeader } from "../../-components/page-header"

const categories = [
  {
    to: "/settings/appearance",
    title: "Appearance",
    icon: PaletteIcon,
    keywords: ["theme", "light", "dark", "mode", "system", "color"],
  },
  {
    to: "/settings/inference",
    title: "Inference",
    icon: CpuIcon,
    keywords: [
      "model",
      "default",
      "new chats",
      "local",
      "mac",
      "llama.cpp",
      "install",
      "download",
      "endpoint",
      "server",
      "api key",
      "docker",
      "provider",
    ],
  },
] as const

function matches(category: (typeof categories)[number], query: string) {
  const terms = [category.title, ...category.keywords]

  return terms.some((term) => term.toLowerCase().includes(query))
}

export function SettingsNav() {
  const navigate = useNavigate()
  const [query, setQuery] = useState("")

  const normalized = query.trim().toLowerCase()
  const shown = categories.filter((category) => matches(category, normalized))

  function openFirst(event: FormEvent) {
    event.preventDefault()

    if (shown.length > 0) {
      void navigate({ to: shown[0].to })
    }
  }

  return (
    <nav
      aria-label="Settings"
      className="flex w-52 shrink-0 flex-col border-r lg:w-60"
    >
      <PageHeader title="Settings" className="border-b" />
      <form role="search" onSubmit={openFirst} className="px-3 pt-3">
        <div className="relative">
          <SearchIcon className="pointer-events-none absolute top-1/2 left-2.5 size-3.5 -translate-y-1/2 text-muted-foreground" />
          <Input
            type="search"
            aria-label="Search settings"
            placeholder="Search"
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            className="h-7 pl-7"
          />
        </div>
      </form>
      <ul className="flex flex-col gap-1 px-3 py-3">
        {shown.map(({ to, title, icon: Icon }) => (
          <li key={to}>
            <Link
              to={to}
              className="flex h-8 items-center gap-2 rounded-md px-2 text-sm text-muted-foreground outline-none hover:bg-muted/60 hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring/50 data-[status=active]:bg-muted data-[status=active]:font-medium data-[status=active]:text-foreground [&_svg]:size-4"
            >
              <Icon />
              {title}
            </Link>
          </li>
        ))}
      </ul>
      {shown.length === 0 && (
        <p className="px-5 pt-1 text-sm text-muted-foreground">No results</p>
      )}
    </nav>
  )
}
