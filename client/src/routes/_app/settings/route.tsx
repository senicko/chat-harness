import { createFileRoute, Outlet } from "@tanstack/react-router"

import { SettingsNav } from "./-components/settings-nav"

export const Route = createFileRoute("/_app/settings")({
  component: SettingsLayout,
})

function SettingsLayout() {
  return (
    <div className="flex min-h-0 flex-1">
      <SettingsNav />
      <div className="flex min-w-0 flex-1 flex-col">
        <Outlet />
      </div>
    </div>
  )
}
