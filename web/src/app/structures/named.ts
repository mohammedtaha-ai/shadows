// One job: what a structure is called and what it is for; the built-in ones in the person's language.
import { shipped } from '@/i18n'

interface Named { readonly name: string; readonly about: string; readonly shipped: boolean }

export const structureName = (item: Named) => item.shipped ? shipped(`structure-${item.name}`, item.name) : item.name
export const structureAbout = (item: Named) => item.shipped ? shipped(`structure-${item.name}-about`, item.about) : item.about
