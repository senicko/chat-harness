import { StrictMode } from "react"
import { createRoot } from "react-dom/client"
import { QueryClientProvider } from "@tanstack/react-query"
import { RouterProvider } from "@tanstack/react-router"

import "@/index.css"
import { applyTheme, storedTheme } from "@/features/appearance/theme"
import { queryClient, router } from "@/router"

applyTheme(storedTheme()).catch((error: unknown) => console.error(error))

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <QueryClientProvider client={queryClient}>
      <RouterProvider router={router} />
    </QueryClientProvider>
  </StrictMode>
)
