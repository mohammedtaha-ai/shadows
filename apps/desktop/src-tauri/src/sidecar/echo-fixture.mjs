// Test fixture: speaks sidecar protocol 1 on `hello` (protocol 2 when its hook path is
// `other-protocol.exe`), answers `state` with its params,
// every other method with an error code.
import { createInterface } from 'node:readline';
const speaks = process.env.AYLUL_HOOK_EXE === 'other-protocol.exe' ? 2 : 1;
createInterface({ input: process.stdin }).on('line', line => {
  const { id, method, params } = JSON.parse(line);
  const reply = method === 'hello'
    ? (params.protocol === speaks ? { id, result: { protocol: speaks } } : { id, error: 'protocol_unsupported' })
    : method === 'state' ? { id, result: params } : { id, error: 'not_pending' };
  process.stdout.write(JSON.stringify(reply) + '\n');
});
