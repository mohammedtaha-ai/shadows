// Failure recovery is limited to directories registered outside the child's temp.
const fs = require('node:fs')
const path = require('node:path')
const zlib = require('node:zlib')
const root = fs.realpathSync(path.resolve(__dirname, '..'))
const day = 86400000
function identity(dir) {
  const stat = fs.lstatSync(dir, { bigint: true })
  if (!stat.isDirectory() || stat.isSymbolicLink() || fs.realpathSync(dir) !== dir) {
    throw new Error('Unexpected scratch path: ' + dir)
  }
  return [stat.dev, stat.ino, stat.birthtimeNs].join('/')
}
function folder(parent, name) {
  const dir = path.join(parent, name)
  fs.mkdirSync(dir, {recursive:true})
  identity(dir)
  return dir
}
function layout() {
  const target = folder(root, 'target')
  return {base:folder(target, 'tmp'), records:folder(target,'elon-runs')}
}
function save(file, data) {
  const tmp = file + '.' + process.pid + '.new'
  fs.writeFileSync(tmp, JSON.stringify(data), {flag:'wx', mode:0o600, flush:true})
  fs.renameSync(tmp,file)
}
function dead(pid) {
  if (!Number.isSafeInteger(pid) || pid <= 0) return false
  try { process.kill(pid,0) } catch (e) { return e.code === 'ESRCH' }
  return false
}
function inspect(dir, cutoff) {
  const files = [], dirs = []
  function visit(current) {
    identity(current)
    const names = fs.readdirSync(current)
    if (names.includes('.git') || names.includes('.keep') || names.includes('KEEP')) {
      throw new Error('protected contents')
    }
    for (const name of names) {
      const file = path.join(current,name)
      const st = fs.lstatSync(file)
      if (st.isSymbolicLink() || st.mtimeMs > cutoff) throw new Error('link or recent activity')
      if (st.isDirectory()) visit(file)
      else if (st.isFile() && st.nlink === 1) files.push([file,st])
      else throw new Error('linked or special file')
    }
    if (current !== dir) dirs.push(current)
  }
  visit(dir)
  return {files,dirs}
}
function same(file, before) {
  const now = fs.lstatSync(file)
  return now.isFile() && now.nlink === 1 && now.ino === before.ino &&
    now.dev === before.dev && now.size === before.size && now.ctimeMs === before.ctimeMs
}
function compact(dir, record, cutoff) {
  const {files,dirs} = inspect(dir,cutoff)
  const summary = {files:files.length, caches:0, packed:0, saved:0}
  for (const [file,st] of files) {
    const rel = path.relative(dir,file).split(path.sep).join('/')
    const cache = /^node-compile-cache\/v[\w.-]+\/[a-f0-9]{8}$/.test(rel)
    const db = /^\.tmp[A-Za-z0-9_-]+\/(?:test\.db|s\.sqlite3|test\.sqlite3|code\.sqlite3|t\.sqlite3)(?:-wal|-shm)?$/.test(rel)
    if ((!cache && !db) || st.size > 64*1024*1024 || !same(file,st)) continue
    const input = fs.readFileSync(file)
    let bytes = 0
    if (cache) {
      if (input.length < 20 || input.readUInt32LE(0)!==0x8adfdbb2 ||
          input.readUInt32LE(8)+20!==input.length) continue
    } else {
      if (input.length < 4096) continue
      if (file.endsWith('-wal')) {
        if (![0x377f0682,0x377f0683].includes(input.readUInt32BE())) continue
      } else if (file.endsWith('-shm')) {
        if (input.readUInt32LE()!==3007000 && input.readUInt32BE()!==3007000) continue
      } else if (!input.subarray(0,16).equals(Buffer.from('SQLite format 3\0'))) continue
      const packed = zlib.gzipSync(input,{level:3})
      if (packed.length >= input.length * 0.8) continue
      const output = file+'.gz'
      if (fs.existsSync(output)) continue
      fs.writeFileSync(output,packed,{flag:'wx',mode:0o600,flush:true})
      if (!zlib.gunzipSync(fs.readFileSync(output),{maxOutputLength:input.length}).equals(input)) {
        throw new Error('could not verify compressed evidence')
      }
      bytes = packed.length
    }
    if (identity(dir)!==record.identity || !same(file,st)) throw new Error('changed during cleanup')
    fs.unlinkSync(file)
    summary[cache?'caches':'packed']++
    summary.saved += input.length-bytes
  }
  for (const sub of dirs) {
    if (path.relative(dir,sub).split(path.sep)[0]==='node-compile-cache') {
      try { fs.rmdirSync(sub) } catch (e) { if (e.code!=='ENOTEMPTY') throw e }
    }
  }
  return summary
}
function finish(dir, file, record, cutoff=Infinity) {
  if (identity(dir)!==record.identity) throw new Error('directory replaced')
  const summary = compact(dir,record,cutoff)
  save(file,{...record, ...summary, finished:Date.now()})
  if (!fs.readdirSync(dir).length) fs.rmdirSync(dir)
  console.warn('Elon diagnostic:',file,'saved bytes:',summary.saved)
  if (fs.existsSync(dir)) console.warn('Retained evidence:',dir)
}
function recover({base,records}) {
  const cutoff = Date.now()-day
  for (const name of fs.readdirSync(records)) {
    if (!/^el-[a-zA-Z0-9]{6}\.json$/.test(name)) continue
    const file = path.join(records,name)
    const dir = path.join(base,name.slice(0,-5))
    const lock = file+'.lock'
    let claimed = false
    try {
      const st = fs.lstatSync(file)
      if (!st.isFile() || st.nlink!==1 || st.size>4096 || st.mtimeMs>cutoff) continue
      const rec = JSON.parse(fs.readFileSync(file,'utf8'))
      if (rec.version!==1 || rec.state!=='running' || rec.name!==path.basename(dir) ||
          !dead(rec.owner) || !dead(rec.child) || !Number.isFinite(rec.started) || rec.started>cutoff ||
          identity(dir)!==rec.identity || fs.lstatSync(dir).mtimeMs>cutoff) continue
      fs.mkdirSync(lock)
      claimed=true
      if (!same(file,st)) continue
      finish(dir,file,{...rec,state:'interrupted'},cutoff)
    } catch (e) {
      if (!['EEXIST','ENOENT'].includes(e.code)) console.warn('Elon kept scratch:',dir,e.message)
    } finally { if (claimed && fs.existsSync(lock)) fs.rmdirSync(lock) }
  }
}
function begin() {
  const {base,records} = layout()
  if (process.env.ELON_KEEP_TEMP!=='1') recover({base,records})
  const dir = fs.mkdtempSync(path.join(base,'el-'))
  const name = path.basename(dir)
  const file = path.join(records,name+'.json')
  const record = {version:1,name,identity:identity(dir),started:Date.now(),owner:process.pid,
    state:process.env.ELON_KEEP_TEMP==='1'?'keep':'running'}
  fs.writeFileSync(file,JSON.stringify(record),{flag:'wx',mode:0o600})
  return {dir,base,file,record}
}
module.exports={begin,identity,save,finish}
