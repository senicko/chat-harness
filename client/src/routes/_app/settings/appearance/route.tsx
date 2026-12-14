import { createFileRoute } from "@tanstack/react-router"

import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import {
  Section,
  SectionContent,
  SectionItem,
  SectionItemText,
  SectionItemTitle,
} from "@/components/section"
import { themes, type Theme } from "@/features/appearance/theme"

import { SettingsPage } from "../-components/settings-page"
import { useTheme } from "./-hooks/use-theme"

export const Route = createFileRoute("/_app/settings/appearance")({
  component: AppearanceSettings,
})

function AppearanceSettings() {
  const [theme, setTheme] = useTheme()

  return (
    <SettingsPage title="Appearance">
      <Section>
        <SectionContent>
          <SectionItem>
            <SectionItemText>
              <SectionItemTitle htmlFor="theme">Theme</SectionItemTitle>
            </SectionItemText>
            <Select
              value={theme}
              onValueChange={(value: Theme | null) => {
                if (value) {
                  setTheme(value)
                }
              }}
            >
              <SelectTrigger id="theme" className="w-32">
                <SelectValue>
                  {themes.find((item) => item.value === theme)?.label}
                </SelectValue>
              </SelectTrigger>
              <SelectContent align="end" alignItemWithTrigger={false}>
                {themes.map((item) => (
                  <SelectItem key={item.value} value={item.value}>
                    {item.label}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </SectionItem>
        </SectionContent>
      </Section>
    </SettingsPage>
  )
}
