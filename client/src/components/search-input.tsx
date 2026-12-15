import type { ComponentProps } from "react"
import { SearchIcon } from "lucide-react"

import { Input } from "@/components/ui/input"
import { cn } from "@/lib/utils"

interface SearchInputProps extends Omit<ComponentProps<typeof Input>, "type"> {
  /** Classes of the input. The class name applies to the wrapper around the icon and input. */
  inputClassName?: string
}

/** A search field with a magnifying glass icon at its start. */
export function SearchInput({
  className,
  inputClassName,
  ...props
}: SearchInputProps) {
  return (
    <div className={cn("relative", className)}>
      <SearchIcon className="pointer-events-none absolute top-1/2 left-2.5 size-3.5 -translate-y-1/2 text-muted-foreground" />
      <Input type="search" className={cn("pl-7", inputClassName)} {...props} />
    </div>
  )
}
