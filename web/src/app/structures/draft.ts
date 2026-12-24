// One job: a structure while it is edited. Parts and layers keep an id of their own, so renaming one
// keeps every arrow and rule that points at it.
import type { PartKind, StructureContent } from '@/api/structures'

export interface DraftLayer { uid: string; id: string; role: string; required: boolean; uses: string[] }
export interface DraftPart { uid: string; name: string; owns: string; presence: PartKind['presence']; holds: PartKind['holds']; layerless: boolean; layers: DraftLayer[] }
export interface DraftRule { id: string; text: string; parts: string[] }
export interface Draft { parts: DraftPart[]; rules: DraftRule[] }

let count = 0
export const newUid = () => `u${++count}`

export function draftOf(content: StructureContent): Draft {
  const parts: DraftPart[] = content.parts.map(part => ({ uid: newUid(), name: part.name, owns: part.owns, presence: part.presence,
    holds: part.holds, layerless: part.layerless,
    layers: part.layers.map(layer => ({ uid: newUid(), id: layer.id, role: layer.role, required: layer.required, uses: [] })) }))
  content.parts.forEach((part, p) => part.layers.forEach((layer, l) => {
    parts[p]!.layers[l]!.uses = layer.may_use.flatMap(ref => {
      const target = parts.find(item => item.name === (ref.part_kind ?? part.name))?.layers.find(item => item.id === ref.layer)
      return target ? [target.uid] : []
    })
  }))
  return { parts, rules: content.rules.map(rule => ({ id: rule.id, text: rule.text,
    parts: rule.parts.flatMap(name => parts.find(part => part.name === name)?.uid ?? []) })) }
}

export function contentOf(draft: Draft): StructureContent {
  const where = new Map(draft.parts.flatMap(part => part.layers.map(layer => [layer.uid, { part, layer }] as const)))
  return {
    parts: draft.parts.map(part => ({ name: part.name.trim(), owns: part.owns, presence: part.presence, holds: part.holds, layerless: part.layerless,
      layers: part.layers.map(layer => ({ id: layer.id.trim(), role: layer.role, required: layer.required,
        may_use: layer.uses.flatMap(uid => {
          const target = where.get(uid)
          if (!target) return []
          return [target.part.uid === part.uid ? { part_kind: null, layer: target.layer.id.trim() } : { part_kind: target.part.name.trim(), layer: target.layer.id.trim() }]
        }) })) })),
    rules: draft.rules.map(rule => ({ id: rule.id, text: rule.text,
      parts: rule.parts.flatMap(uid => draft.parts.find(part => part.uid === uid)?.name.trim() ?? []) })),
  }
}
