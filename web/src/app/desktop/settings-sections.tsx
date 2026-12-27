/* eslint-disable react/only-export-components -- Section metadata stays beside its content so settings consumes one desktop-owned definition. */
import { tr } from '@/i18n'
import type { ComponentType } from 'react'
import { capabilities } from '@/desktop'
import { CompanionControls } from './companion-controls'
import { CompanionSettings } from './companion-settings'
import { ConnectionSettings } from './connection-settings'

export type DesktopSectionId = 'character' | 'core'

export function CharacterSection() {
  return <section className="space-y-5"><CompanionControls /><CompanionSettings /></section>
}

export function CoreSection() {
  return <ConnectionSettings />
}

export const desktopSettingsSections: {
  id: DesktopSectionId
  label: string
  group: 'Desktop'
  capability: 'companion' | 'localCore'
  content: ComponentType
}[] = [
  { id: 'character', label: tr('desktop.aylulCharacter'), group: 'Desktop', capability: 'companion', content: CharacterSection },
  { id: 'core', label: tr('desktop.localCore'), group: 'Desktop', capability: 'localCore', content: CoreSection },
]

export function visibleDesktopSettingsSections() {
  return desktopSettingsSections.filter(section => capabilities[section.capability])
}
