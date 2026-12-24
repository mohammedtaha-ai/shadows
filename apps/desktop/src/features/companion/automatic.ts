import React from "react";
import type { Expression, PersonaId } from "./types.ts";

// `blocked` also covers connecting, reconnecting, a question waiting for the person and a
// missing key. Only native's own status text tells a failure apart from those, so the
// failures are listed and any other text stays AYLUL.
const FAILURES = [
  "Turn failed. Open the conversation.",
  "Turn interrupted. Open the conversation.",
  "Unavailable. Retry local Core in Settings.",
  "Core changed. Retry local Core in Settings.",
  "Agent unavailable. Choose an agent.",
  "Provider unavailable. Check Settings.",
  "Conversation unavailable. Choose another conversation.",
];
// Native says this while Core is still starting as well as when the start has failed.
const NO_CORE = "Core unavailable. Retry local Core in Settings.";
// A start is given 30 seconds (src-tauri/src/core_connection/mod.rs). Text that outlives it is a failure.
const CORE_START_MS = 35_000;

export const FAILURE_STATUSES: readonly string[] = [...FAILURES, NO_CORE];

/** The face the bound agent's native state calls for. */
export function useAutomaticFace(
  expression: Expression,
  status: string,
): PersonaId {
  const [startOver, setStartOver] = React.useState(false);
  React.useEffect(() => {
    if (status !== NO_CORE) return;
    const timer = setTimeout(() => setStartOver(true), CORE_START_MS);
    return () => {
      clearTimeout(timer);
      setStartOver(false);
    };
  }, [status]);
  if (expression === "success") return "laughing";
  if (expression !== "blocked") return "aylul";
  const failed = FAILURES.includes(status) || (status === NO_CORE && startOver);
  return failed ? "fuming" : "aylul";
}
