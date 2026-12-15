import { BookOpenIcon, PlusIcon } from "lucide-react"

import { Button } from "@/components/ui/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"

interface AttachMenuProps {
  busy: boolean
  onAttachPdf: () => void
}

/** Round add button under the composer with the things a chat can attach. */
export function AttachMenu({ busy, onAttachPdf }: AttachMenuProps) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        render={
          <Button
            variant="outline"
            size="icon-sm"
            aria-label="Add to chat"
            title="Add to chat"
            className="text-muted-foreground hover:text-foreground data-popup-open:text-foreground"
          />
        }
      >
        <PlusIcon />
      </DropdownMenuTrigger>
      <DropdownMenuContent side="top" className="w-auto">
        <DropdownMenuItem disabled={busy} onClick={onAttachPdf}>
          <BookOpenIcon />
          Attach document
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
