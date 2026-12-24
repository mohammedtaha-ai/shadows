import type { PersonaId } from "./types.ts";

// The settings page writes this key (web/src/app/desktop/companion-controls.tsx).
// Both windows are served from the app's own origin, so they share its storage.
export const PERSONA_KEY = "shadows.companion.persona";
/** What the person picked: one character, or the face that follows the work (automatic.ts). */
export type PersonaChoice = PersonaId | "automatic";
export const PERSONAS: readonly PersonaChoice[] = [
  "aylul",
  "laughing",
  "fuming",
  "automatic",
];

/** Anything missing or unknown is AYLUL. */
export function personaOf(value: unknown): PersonaChoice {
  return PERSONAS.find((id) => id === value) ?? "aylul";
}

export function readPersona(): PersonaChoice {
  try {
    return personaOf(window.localStorage.getItem(PERSONA_KEY));
  } catch {
    // Storage can be refused; the companion still has to appear.
    return "aylul";
  }
}

/** Calls back when another window may have changed the choice. */
export function watchPersona(changed: () => void): () => void {
  const stored = (event: StorageEvent) => {
    // A null key means the whole storage was cleared.
    if (event.key === null || event.key === PERSONA_KEY) changed();
  };
  window.addEventListener("storage", stored);
  // A hidden window can miss the event, so the choice is read again on return.
  document.addEventListener("visibilitychange", changed);
  return () => {
    window.removeEventListener("storage", stored);
    document.removeEventListener("visibilitychange", changed);
  };
}
