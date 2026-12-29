// A saved provider's model beside the CLI's own: how its id reads, and the lists a menu draws.

/** The model's own name. Core puts `provider:<slug>/` before a saved provider's model. */
export function plainModel(id: string): string {
  return /^provider:[^/]+\/(.+)$/.exec(id)?.[1] ?? id
}

export interface ModelGroup<T> {
  /** The provider's name; null for the CLI's own account. */
  readonly provider: string | null
  readonly models: readonly T[]
}

/** The models in the order given, one group per provider, the account's own first. */
export function modelGroups<T extends { provider: string | null }>(models: readonly T[]): ModelGroup<T>[] {
  const groups = new Map<string | null, T[]>()
  for (const model of models) {
    const group = groups.get(model.provider)
    if (group === undefined) groups.set(model.provider, [model])
    else group.push(model)
  }
  return [...groups].map(([provider, list]) => ({ provider, models: list }))
}
