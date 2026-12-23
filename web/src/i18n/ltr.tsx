import type { ReactNode } from 'react'

/** Isolates code, paths and other left-to-right runs inside Arabic text. */
export function Ltr({ children }: { children: ReactNode }) {
  return <bdi dir="ltr">{children}</bdi>
}
