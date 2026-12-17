import type { EngineToolActivity, ToolActivity } from "./api"

/** The engine tool whose results carry entity facts. */
export const ENTITY_LOOKUP_TOOL = "lookUpEntity"

/** An entity whose name matched the lookup. */
export interface MatchedEntity {
  name: string
  kind: string
  /** How many passages mention the entity. */
  mentions: number
}

/** A statement read from a document, with the pages it came from. */
export interface EntityFact {
  subject: string
  predicate: string
  object: string
  confidence: number
  /** The document and pages, for example Book.pdf, p. 12. */
  source: string
  /** A citation link that opens the document at the first page. */
  href: string
}

/** Entities that matched a lookup and the facts about them, closest match first. */
export interface EntityFacts {
  entities: MatchedEntity[]
  facts: EntityFact[]
}

const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === "object" && value !== null && !Array.isArray(value)

const hasStrings = (value: Record<string, unknown>, keys: readonly string[]) =>
  keys.every((key) => typeof value[key] === "string")

const isEntity = (value: unknown): value is MatchedEntity =>
  isRecord(value) &&
  hasStrings(value, ["name", "kind"]) &&
  typeof value.mentions === "number"

const isFact = (value: unknown): value is EntityFact =>
  isRecord(value) &&
  hasStrings(value, ["subject", "predicate", "object", "source", "href"]) &&
  typeof value.confidence === "number"

function parseEntityFacts(details: unknown): EntityFacts | undefined {
  if (
    !isRecord(details) ||
    !Array.isArray(details.entities) ||
    !Array.isArray(details.facts) ||
    !details.entities.every(isEntity) ||
    !details.facts.every(isFact)
  ) {
    return undefined
  }

  return { entities: details.entities, facts: details.facts }
}

/**
 * Reads the structured result of a tool activity. A completed entity lookup whose details have the
 * expected shape carries its entity facts. Other details are dropped.
 */
export function readToolActivity({
  details,
  ...activity
}: EngineToolActivity): ToolActivity {
  const entityFacts =
    activity.name === ENTITY_LOOKUP_TOOL && activity.status === "completed"
      ? parseEntityFacts(details)
      : undefined

  return entityFacts ? { ...activity, entityFacts } : activity
}
