import { Link } from "@tanstack/react-router"

import { Button } from "@/components/ui/button"

export function RouteNotFound({
  message = "This page does not exist.",
}: {
  message?: string
}) {
  return (
    <div className="flex flex-1 flex-col items-center justify-center gap-3 p-6 text-center">
      <p className="font-medium">Not found</p>
      <p className="text-sm text-muted-foreground">{message}</p>
      <Button variant="outline" nativeButton={false} render={<Link to="/" />}>
        Start a new chat
      </Button>
    </div>
  )
}
