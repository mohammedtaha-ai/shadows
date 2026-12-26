// Test fixture: speaks sidecar protocol 1 on `hello` (protocol 2 when its hook path is
// `other-protocol.exe`, no answer at all when it is `never-ready.exe`), answers `state` with
// its params, ends without a word when a call says `die`, and answers every other method with
// an error code.
import { createInterface } from 'node:readline';
const speaks = process.env.AYLUL_HOOK_EXE === 'other-protocol.exe' ? 2 : 1;
createInterface({ input: process.stdin }).on('line', line => {
  const { id, method, params } = JSON.parse(line);
  if (process.env.AYLUL_HOOK_EXE === 'never-ready.exe') return;
  if (params.die) process.exit(1);
  const reply = method === 'hello'
    ? (params.protocol === speaks ? { id, result: { protocol: speaks } } : { id, error: 'protocol_unsupported' })
    : method === 'state' ? { id, result: params } : { id, error: 'not_pending' };
  process.stdout.write(JSON.stringify(reply) + '\n');
});
