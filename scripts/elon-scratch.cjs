// Only scratch created by this invocation is disposable. Never sweep target/tmp.
const fs = require('node:fs')
const path = require('node:path')
const { spawnSync } = require('node:child_process')
const root = fs.realpathSync(path.resolve(__dirname, '..'))

function identity(dir) {
  const stat = fs.lstatSync(dir, { bigint: true })
  if (!stat.isDirectory() || stat.isSymbolicLink() || fs.realpathSync(dir) !== dir) {
    throw new Error('Unexpected scratch path: ' + dir)
  }
  return [stat.dev, stat.ino, stat.birthtimeNs].join('/')
}

function execute(commands, env) {
  for (const [file, ...args] of commands) {
    const child = spawnSync(file, args, { stdio: 'inherit', env })
    if (child.error) throw child.error
    if (child.status !== 0) return child.status ?? 1
  }
  return 0
}

function run(commands) {
  let base = root
  for (const segment of ['target', 'tmp']) {
    base = path.join(base, segment)
    if (!fs.existsSync(base)) fs.mkdirSync(base, { recursive: true })
    identity(base)
  }
  const dir = fs.mkdtempSync(path.join(base, 'el-'))
  const id = identity(dir)
  let code = 1
  try {
    code = execute(commands, { ...process.env, TMP: dir, TEMP: dir, TMPDIR: dir,
      GIT_CEILING_DIRECTORIES: [base, process.env.GIT_CEILING_DIRECTORIES].filter(Boolean).join(path.delimiter) })
    return code
  } finally {
    if (code === 0 && process.env.ELON_KEEP_TEMP !== '1') {
      try {
        if (identity(dir) !== id) throw new Error('Directory was replaced')
        fs.rmSync(dir, { recursive: true, maxRetries: 3, retryDelay: 100 })
      } catch (error) {
        console.warn('Check retained scratch:', dir, error.message)
      }
    } else {
      console.warn('Retained scratch:', dir)
    }
  }
}

function cargo() {
  const cmd = process.argv.slice(1)
  // Windows Cargo test binaries are hashed. Leave cargo run and examples alone.
  const test = /[\\/](?:deps|build[\\/][^\\/]+[\\/](?:[^\\/]+[\\/])?out)[\\/][^\\/]+-[a-f0-9]{16}\.exe$/i.test(cmd[0])
  process.exitCode = test ? run([cmd]) : execute([cmd], process.env)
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
  process.exitCode = run(jobs[mode])
}
