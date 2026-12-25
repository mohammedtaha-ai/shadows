import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { cleanup, render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, expect, it, vi } from 'vitest'
import { actOnBranch, type Branch, type ProjectBranching } from '@/api/branches'
import { BranchActions } from './actions'

vi.mock(import('@/api/branches'), async original => ({ ...await original(), actOnBranch: vi.fn() }))
afterEach(() => { cleanup(); vi.clearAllMocks() })

const settings: ProjectBranching = { plan_branches: true, merge: 'merge', pull_requests: true, auto_merge: false }
const yes = { allowed: true, reason: null }
const no = (reason: string) => ({ allowed: false, reason })

function show(can: Partial<Branch['can']>) {
  const branch = {
    task: null, state: 'review', branch: 'shadows/orders', base: 'main', separate_folder: false, pull_request: null,
    can: { merge: yes, merge_anyway: no('Every check passed.'), update: yes, open_pull_request: no('Open.'), send_comments: no('None.'), close: yes, ...can },
  } as Branch
  render(<QueryClientProvider client={new QueryClient()}><BranchActions workflowId="w" branch={branch} settings={settings} /></QueryClientProvider>)
}

it('merges only after the person confirms', async () => {
  vi.mocked(actOnBranch).mockReturnValue(new Promise(() => {}))
  show({})
  const user = userEvent.setup()
  await user.click(screen.getByRole('button', { name: 'Merge' }))
  expect(actOnBranch).not.toHaveBeenCalled()
  await user.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Merge' }))
  expect(actOnBranch).toHaveBeenCalledWith('w', expect.any(String), 'merge', null)
})

it('offers no plain merge when Core refuses it, and says why', () => {
  show({ merge: no('The pull request\'s checks failed.'), merge_anyway: yes })
  expect(screen.queryByRole('button', { name: 'Merge' })).toBeNull()
  expect(screen.getByText('The pull request\'s checks failed.')).toBeTruthy()
})
