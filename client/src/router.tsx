import { QueryClient } from "@tanstack/react-query"
import { createRouter } from "@tanstack/react-router"

import { RouteError } from "@/components/route-error"
import { RouteNotFound } from "@/components/route-not-found"
import { HttpError } from "@/lib/http"
import { routeTree } from "@/routeTree.gen"

const MAX_QUERY_RETRIES = 2

export const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      retry: (failureCount, error) =>
        failureCount < MAX_QUERY_RETRIES &&
        !(error instanceof HttpError && error.status < 500),
    },
  },
})

export const router = createRouter({
  routeTree,
  context: { queryClient },
  defaultPreload: "intent",
  defaultPreloadStaleTime: 0,
  defaultErrorComponent: RouteError,
  defaultNotFoundComponent: () => <RouteNotFound />,
})

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router
  }
}
