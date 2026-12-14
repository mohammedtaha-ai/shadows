import type { components } from './schema'
import type { NativeCli } from './native-extensions'
import { client, DAEMON_URL, unwrap } from './transport'

export type NativeChange = components['schemas']['NativeChange']
export type NativeReceipt = components['schemas']['NativeReceipt']
export const providerKey = (cli: NativeCli) => ['native-extensions', DAEMON_URL, cli] as const

export function changeNative(cli: NativeCli, body: NativeChange): Promise<NativeReceipt> {
  return unwrap(client.POST('/api/extensions/native/{cli}/changes', { params: { path: { cli } }, body }))
}
export function nativeReceipt(cli: NativeCli, id: string): Promise<NativeReceipt> {
  return unwrap(client.GET('/api/extensions/native/{cli}/changes/{command_id}', {
    params: { path: { cli, command_id: id } },
  }))
}
export function reconcileNative(cli: NativeCli, id: string, commandId: string): Promise<NativeReceipt> {
  return unwrap(client.POST('/api/extensions/native/{cli}/changes/{command_id}/reconcile', {
    params: { path: { cli, command_id: id } }, body: { command_id: commandId },
  }))
}
