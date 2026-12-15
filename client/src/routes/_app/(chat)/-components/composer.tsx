import { PromptInput } from "@/components/prompt-input"
import { cn } from "@/lib/utils"

import { AttachMenu } from "./attach-menu"
import { ComposerError, type ComposerErrorProps } from "./composer-error"
import { InferencePicker, type InferencePickerProps } from "./inference-picker"
import { ThinkingPicker } from "./thinking-picker"

/** What the composer reads and does. A new chat and an existing chat each provide one. */
export interface ComposerController {
  draft: string
  setDraft: (value: string) => void
  submit: () => void
  /** Stops the running reply. Present only while a reply runs. */
  stop?: () => void
  disabled: boolean
  attachPdfs: () => void
  attachBusy: boolean
  picker: InferencePickerProps
  errors: ComposerErrorProps[]
}

interface ComposerProps {
  controller: ComposerController
}

/** The prompt field with its attach menu, model and thinking pickers, and errors. */
export function Composer({ controller }: ComposerProps) {
  return (
    <div className="mx-auto flex w-full max-w-3xl flex-col gap-2 px-4">
      <PromptInput
        value={controller.draft}
        onValueChange={controller.setDraft}
        onSubmit={controller.submit}
        onStop={controller.stop}
        disabled={controller.disabled}
        autoFocus
      />
      <div className="flex items-center gap-2">
        <AttachMenu
          busy={controller.attachBusy}
          onAttachPdf={controller.attachPdfs}
        />
        <div className="min-w-0 flex-1">
          <InferencePicker {...controller.picker} />
        </div>
        {controller.picker.current && controller.picker.models.length > 0 && (
          <ThinkingPicker disabled={controller.picker.disabled} />
        )}
      </div>
      {controller.errors.map((error) => (
        <ComposerError
          key={error.message}
          {...error}
          className={cn("rounded-lg bg-glass py-1.5", error.className)}
        />
      ))}
    </div>
  )
}
