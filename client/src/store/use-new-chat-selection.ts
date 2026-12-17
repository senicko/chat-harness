import { create } from "zustand"

interface NewChatSelection {
  /** Revision of the model picked for the next chat, null until one is picked or pinned. */
  revision: string | null
  /** Picks the model, replacing an earlier pick. */
  choose(revision: string): void
  /** Picks the model unless one is already picked. */
  pin(revision: string): void
  /** Forgets the picked model. */
  clear(): void
}

/** The model picked on the new chat page, kept until a chat starts with it. */
export const useNewChatSelection = create<NewChatSelection>()((set) => ({
  revision: null,
  choose: (revision) => set({ revision }),
  pin: (revision) => set((state) => (state.revision ? state : { revision })),
  clear: () => set({ revision: null }),
}))
