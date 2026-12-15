import { QueryClient } from "@tanstack/react-query"
import { createHashHistory, createRouter } from "@tanstack/react-router"

import { RouteError } from "@/components/route-error"
import { RouteNotFound } from "@/components/route-not-found"
import { SidecarError } from "@/integrations/sidecar"
import { routeTree } from "@/routeTree.gen"

const MAX_QUERY_RETRIES = 2
const QUERY_STALE_TIME_MS = 10_000

const PENDING_MS = 400

export const queryClient = new QueryClient({
  defaultOptions: {
    mutations: { networkMode: "always" },
    queries: {
      networkMode: "always",
      staleTime: QUERY_STALE_TIME_MS,
      retry: (failureCount, error) =>
        failureCount < MAX_QUERY_RETRIES &&
        !(error instanceof SidecarError && error.code !== "internal"),
    },
  },
})

export const router = createRouter({
  routeTree,
  history: createHashHistory(),
  context: { queryClient },
  defaultPreload: "intent",
  defaultPreloadStaleTime: 0,
  defaultPendingMs: PENDING_MS,
  defaultErrorComponent: RouteError,
  defaultNotFoundComponent: () => <RouteNotFound />,
})

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router
  }
}
