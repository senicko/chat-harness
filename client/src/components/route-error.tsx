import { useRouter, type ErrorComponentProps } from "@tanstack/react-router"
import { CircleAlertIcon } from "lucide-react"

import { Button } from "@/components/ui/button"

export function RouteError({ error }: ErrorComponentProps) {
  const router = useRouter()

  return (
    <div
      role="alert"
      className="flex flex-1 flex-col items-center justify-center gap-3 p-6 text-center"
    >
      <CircleAlertIcon className="size-6 text-destructive" />
      <p className="font-medium">Something went wrong</p>
      <p className="max-w-md text-sm text-muted-foreground">
        {error instanceof Error ? error.message : String(error)}
      </p>
      <Button variant="outline" onClick={() => router.invalidate()}>
        Try again
      </Button>
    </div>
  )
}
