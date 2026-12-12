// @vitest-environment happy-dom

import { renderToStaticMarkup } from 'react-dom/server'
import { expect, it } from 'vitest'
import { RoleIcon } from './role-icon'

it('role_art_is_provider_independent', () => {
  const art = (role: string, label: string, iconKey: string, tone: string) => {
    const host = document.createElement('div')
    host.innerHTML = renderToStaticMarkup(<RoleIcon role={role} label={label} iconKey={iconKey} tone={tone} />)
    return host.querySelector('svg')!
  }
  const planner = art('planner', 'Planner', 'layers', 'violet')
  const designer = art('ui_ux', 'UI/UX Designer', 'petals', 'rose')
  const future = art('reviewer', 'Delivery Reviewer', 'constructor', 'constructor')
  expect(planner.getAttribute('aria-hidden')).toBe('true')
  expect(future.getAttribute('aria-hidden')).toBe('true')
  expect(future.getAttribute('aria-label')).toBe('Delivery Reviewer')
  const silhouettes = [planner, designer, future].map(icon => icon.querySelector('path')?.getAttribute('d'))
  expect(silhouettes.every(Boolean)).toBe(true)
  expect(new Set(silhouettes).size).toBe(3)
  expect(future.getAttribute('class')).not.toContain('constructor')
})
