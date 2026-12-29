const fs = require('node:fs')
const { spawn } = require('node:child_process')
const path = require('node:path')
const scratch = require('./elon-recovery.cjs')

async function execute(commands, env, job) {
  for (const [file, ...args] of commands) {
    const child = spawn(file,args,{stdio:'inherit',env})
    const done = new Promise((resolve,reject) => {
      child.once('error',reject)
      child.once('close',(code,signal)=>resolve({code,signal}))
    })
    if (job && child.pid) {
      job.record.child = child.pid
      try { scratch.save(job.file,job.record) }
      catch (e) { console.warn('Cannot update scratch record:',e.message) }
    }
    const {code,signal} = await done
    if (job && signal) job.record.signal = signal
    if (code !== 0) return code ?? 1
  }
  return 0
}

async function run(commands, kind = 'test') {
  const job = scratch.begin()
  const {dir,base,record,file} = job
  record.kind = kind
  let code = 1
  try {
    code = await execute(commands, { ...process.env, TMP: dir, TEMP: dir, TMPDIR: dir,
      GIT_CEILING_DIRECTORIES: [base, process.env.GIT_CEILING_DIRECTORIES].filter(Boolean).join(path.delimiter) },job)
    return code
  } catch (e) {
    record.error = e.code || 'launch'
    throw e
  } finally {
    record.code = code
    try {
      if (scratch.identity(dir)!==record.identity) throw new Error('Directory was replaced')
      if (record.state==='keep') {
        scratch.save(file,record)
        console.warn('Retained scratch:',dir)
      } else if (code===0) {
        fs.rmSync(dir,{recursive:true,maxRetries:3,retryDelay:100})
        fs.unlinkSync(file)
      } else {
        record.state = 'failed'
        scratch.save(file,record)
        scratch.finish(dir,file,record)
      }
    } catch (e) { console.warn('Check retained scratch:',dir,e.message) }
  }
}

function report(result) {
  result.then(code=>{process.exitCode=code}).catch(error=>{
    console.error(error.message)
    process.exitCode=1
  })
}
function cargo() {
  const cmd = process.argv.slice(1)
  // Windows Cargo test binaries are hashed. Leave cargo run and examples alone.
  const test = /[\\/](?:deps|build[\\/][^\\/]+[\\/](?:[^\\/]+[\\/])?out)[\\/][^\\/]+-[a-f0-9]{16}\.exe$/i.test(cmd[0])
  report(test ? run([cmd], 'cargo-test') : execute([cmd], process.env))
}

module.exports = { run, cargo }
if (require.main === module) {
  const [mode, ...args] = process.argv.slice(2)
  const node = process.execPath
  const jobs = {
    'web-test': [[node, 'node_modules/vitest/vitest.mjs', 'run', ...args]],
    'web-build': [[node, 'node_modules/typescript/bin/tsc', '-b'], [node, 'node_modules/vite/bin/vite.js', 'build', ...args]],
    'desktop-test': [[node, '--test', 'tests/*.test.*', ...args]],
    'desktop-build': [[node, 'scripts/build-desktop.mjs', ...args]],
    'companion-build': [[node, 'node_modules/typescript/bin/tsc', '--noEmit'], [node, 'node_modules/vite/bin/vite.js', 'build', '--mode', 'companion', ...args]],
  }
  if (!Object.hasOwn(jobs, mode)) throw new Error('Unknown job')
  report(run(jobs[mode], mode))
}
