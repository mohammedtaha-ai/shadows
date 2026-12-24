import type { PersonaId } from "./types.ts";

// The settings page writes both keys (web/src/app/desktop/companion-controls.tsx).
// Both windows are served from the app's own origin, so they share its storage.
export const PERSONA_KEY = "shadows.companion.persona";
export const SUCCESS_KEY = "shadows.companion.success";
/** What the person picked: one character, or the face that follows the work (automatic.ts). */
export type PersonaChoice = PersonaId | "automatic";
export const PERSONAS: readonly PersonaChoice[] = [
  "aylul",
  "laughing",
  "fuming",
  "automatic",
  "sticker",
];
/** How the automatic face celebrates a finished reply. */
export const SUCCESS_FACES = ["laughing", "sticker"] as const;
export type SuccessFace = (typeof SUCCESS_FACES)[number];

function stored(key: string): string | null {
  try {
    return window.localStorage.getItem(key);
  } catch {
    // Storage can be refused; the companion still has to appear.
    return null;
  }
}

/** Anything missing or unknown is AYLUL. */
export function readPersona(): PersonaChoice {
  const saved = stored(PERSONA_KEY);
  return PERSONAS.find((id) => id === saved) ?? "aylul";
}

/** Anything missing or unknown is Laughing. */
export function readSuccessFace(): SuccessFace {
  const saved = stored(SUCCESS_KEY);
  return SUCCESS_FACES.find((id) => id === saved) ?? "laughing";
}

/** Calls back when another window may have changed either choice. */
export function watchPersona(changed: () => void): () => void {
  const heard = (event: StorageEvent) => {
    // A null key means the whole storage was cleared.
    if ([null, PERSONA_KEY, SUCCESS_KEY].includes(event.key)) changed();
  };
  window.addEventListener("storage", heard);
  // A hidden window can miss the event, so the choice is read again on return.
  document.addEventListener("visibilitychange", changed);
  return () => {
    window.removeEventListener("storage", heard);
    document.removeEventListener("visibilitychange", changed);
  };
}
