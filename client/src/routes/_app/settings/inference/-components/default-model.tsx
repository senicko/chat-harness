import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"

import {
  Section,
  SectionContent,
  SectionHeader,
  SectionItem,
  SectionItemDescription,
  SectionItemText,
  SectionItemTitle,
  SectionTitle,
} from "@/components/section"
import { FieldError } from "@/components/ui/field"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import {
  chooseModel,
  inferenceOptions,
  libraryOptions,
  modelLabel,
  newChatModel,
  sourceLabel,
} from "@/features/chats/inference"

export function DefaultModel() {
  const client = useQueryClient()
  const models = useQuery(libraryOptions)
  const defaults = useQuery(inferenceOptions())

  const ready =
    models.data?.filter((item) => item.status.state === "ready") ?? []
  const current = newChatModel(ready, defaults.data)

  const choose = useMutation({
    mutationFn: ({ id, expected }: { id: string; expected: string }) =>
      chooseModel(id, expected),
    onSettled: () => client.invalidateQueries({ queryKey: ["chats"] }),
  })

  return (
    <Section>
      <SectionHeader>
        <SectionTitle>Default model</SectionTitle>
      </SectionHeader>
      <SectionContent>
        <SectionItem>
          <SectionItemText>
            <SectionItemTitle htmlFor="default-model">
              New chats
            </SectionItemTitle>
            <SectionItemDescription>
              {ready.length === 0
                ? "Install a model or add a server first."
                : current && sourceLabel(current)}
            </SectionItemDescription>
          </SectionItemText>
          <Select
            disabled={!defaults.data || choose.isPending || ready.length === 0}
            value={current?.revision ?? null}
            onValueChange={(id) => {
              if (id && defaults.data) {
                choose.mutate({ id, expected: defaults.data.revision })
              }
            }}
          >
            <SelectTrigger id="default-model" className="max-w-[60%] min-w-0">
              <SelectValue className="min-w-0">
                <span className="truncate">
                  {current ? modelLabel(current) : "Choose model"}
                </span>
              </SelectValue>
            </SelectTrigger>
            <SelectContent
              align="end"
              alignItemWithTrigger={false}
              className="w-max max-w-[min(22rem,85vw)] min-w-48"
            >
              {ready.map((item) => (
                <SelectItem
                  key={item.revision}
                  value={item.revision}
                  title={item.endpoint || item.model}
                >
                  <span className="min-w-0 truncate">{modelLabel(item)}</span>
                  <span className="max-w-[50%] shrink-0 truncate text-xs text-muted-foreground">
                    {sourceLabel(item)}
                  </span>
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </SectionItem>
        <FieldError>{(defaults.error ?? choose.error)?.message}</FieldError>
      </SectionContent>
    </Section>
  )
}
