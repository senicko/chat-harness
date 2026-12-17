import type { ComponentProps, HTMLAttributes, ReactNode } from "react"

import { InfoTip } from "@/components/info-tip"
import { cn } from "@/lib/utils"

/** A full width block separated from the previous one by a line, with its children in a centered column. */
function Section({ className, children, ...props }: ComponentProps<"section">) {
  return (
    <section
      data-slot="section"
      className="border-t first:border-t-0"
      {...props}
    >
      <div
        className={cn(
          "mx-auto flex max-w-2xl flex-col gap-6 px-6 py-6",
          className
        )}
      >
        {children}
      </div>
    </section>
  )
}

function SectionHeader({ className, ...props }: ComponentProps<"div">) {
  return (
    <div
      data-slot="section-header"
      className={cn("flex flex-col gap-0.5", className)}
      {...props}
    />
  )
}

function SectionTitle({ className, ...props }: ComponentProps<"h3">) {
  return (
    <h3
      data-slot="section-title"
      className={cn("text-[13px] font-medium text-muted-foreground", className)}
      {...props}
    />
  )
}

function SectionDescription({ className, ...props }: ComponentProps<"p">) {
  return (
    <p
      data-slot="section-description"
      className={cn("text-xs text-muted-foreground", className)}
      {...props}
    />
  )
}

/** Stacks the rows of a section. */
function SectionContent({ className, ...props }: ComponentProps<"div">) {
  return (
    <div
      data-slot="section-content"
      className={cn("flex flex-col gap-4", className)}
      {...props}
    />
  )
}

/** A row with text on the left and controls on the right. */
function SectionItem({ className, ...props }: ComponentProps<"div">) {
  return (
    <div
      data-slot="section-item"
      className={cn("flex min-h-8 items-center gap-3", className)}
      {...props}
    />
  )
}

function SectionItemText({ className, ...props }: ComponentProps<"div">) {
  return (
    <div
      data-slot="section-item-text"
      className={cn("flex min-w-0 flex-1 flex-col", className)}
      {...props}
    />
  )
}

/** The item name. Renders a label for the control named by htmlFor. */
function SectionItemTitle({
  className,
  htmlFor,
  ...props
}: HTMLAttributes<HTMLElement> & { htmlFor?: string }) {
  const classes = cn("truncate text-sm", className)

  if (htmlFor) {
    return (
      <label
        data-slot="section-item-title"
        htmlFor={htmlFor}
        className={classes}
        {...props}
      />
    )
  }

  return <div data-slot="section-item-title" className={classes} {...props} />
}

function SectionItemDescription({
  className,
  ...props
}: ComponentProps<"div">) {
  return (
    <div
      data-slot="section-item-description"
      className={cn("truncate text-xs text-muted-foreground", className)}
      {...props}
    />
  )
}

/** The item name followed by an info icon that explains the setting on hover or focus. */
function SectionItemHeading({
  info,
  children,
}: {
  info: ReactNode
  children: ReactNode
}) {
  return (
    <div className="flex min-w-0 items-center gap-1.5">
      {children}
      <InfoTip label="About this setting">{info}</InfoTip>
    </div>
  )
}

export {
  Section,
  SectionContent,
  SectionDescription,
  SectionHeader,
  SectionItem,
  SectionItemDescription,
  SectionItemHeading,
  SectionItemText,
  SectionItemTitle,
  SectionTitle,
}
