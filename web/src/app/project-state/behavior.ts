export const families=['count','stable','decimal','numeric','lines','duration','path','url','html','capital','literal','css-text','position','final-eol','occurrences','svg-box','suffix-range','events','json-equality'] as const
export type Family=typeof families[number]
type Input=number|string
type Observation={expected:string;actual:string|null}

// Only the opt-in test runner supplies a function. The browser only reads observations.
export function exercise(family:Family,call:(value:Input)=>unknown):Observation[]{
  const rows:Observation[]=[]
  const text=(x:unknown)=>{
    if(typeof x!=='string'||x.length>512) throw Error('Expected short string')
    return x
  }
  const probe=(expected:string,run:()=>string)=>{
    try { rows.push({expected,actual:text(run())}) }
    catch { rows.push({expected,actual:null}) }
  }
  if(family==='json-equality'){
    // Each group contains equivalent JSON values. Parsing each pair gives
    // separate objects even for diagonal tests. Include both argument orders.
    const groups:unknown[][]=[
      [null],[false],[0],['0'],[''],[[]],[{}],[[1,2]],[[2,1]],
      [{a:1,b:[null,'عربي🙂']},{b:[null,'عربي🙂'],a:1}],
      [{a:1,b:[null,'عربي']}],[{a:1,b:[null,'عربي🙂'],c:false}],
      [{constructor:{name:'A'}}],[{constructor:{name:'B'}}],
      [{valueOf:'text'}],[{toString:'text'}],[{hasOwnProperty:1}],
    ]
    for(const [i,left] of groups.entries())for(const [j,right] of groups.entries()){
      for(const a of left)for(const b of right){
        probe(String(i===j),()=>{
          const equal=call(JSON.stringify([a,b]))
          if(typeof equal!=='boolean')throw Error('Expected boolean')
          return String(equal)
        })
      }
    }
  }else if(family==='svg-box'){
    // All separators encode the same viewBox. Keep a plain-space control.
    for(const sep of [' ','  ','\t','\n',',',', ',' , ','\t, ']){
      probe('32x18',()=>text(call(['0','0','32','18'].join(sep))))
    }
  }else if(family==='suffix-range'){
    // A nonempty suffix longer than the representation covers all its bytes.
    for(const n of [1,2,7,8,9,16,128]){
      probe(Math.max(0,8-n)+'-7',()=>text(call(n)))
    }
  }else if(family==='events'){
    // Split at every UTF-16 boundary, including between CR and LF.
    for(const br of ['\n','\r\n','\r']){
      // A final CR can be buffered while waiting for LF. A comment resolves it.
      const stream='data: first'+br+'data: مرحبا🙂'+br+br+':end\n'
      for(let i=0;i<=stream.length;i++){
        probe('first\nمرحبا🙂',()=>text(call(JSON.stringify([stream.slice(0,i),stream.slice(i)]))))
      }
    }
  }else if(family==='capital'){
    // Single-letter words, including cased letters outside the BMP.
    for(const letter of ['a','b','é','π','д','𐐨','𐐩','𐑏','𞤢']){
      probe(letter.toUpperCase(),()=>text(call(letter)))
    }
  }else if(family==='literal'){
    for(const part of ['abc','مرحبا','\\n','C:\\new\\test','\\t','\\u0041','\\x42','\\0']){
      probe('left'+part+'right',()=>text(call(part)))
    }
  }else if(family==='css-text'){
    for(const part of ['a','a;b','/*literal*/','a/**/b','🙂','a:b','a/*x*/b']){
      probe('"'+part+'"',()=>text(call(part)))
    }
  }else if(family==='position'){
    // A non-canonical accepted coordinate is a review signal, not necessarily invalid.
    for(const br of ['\n','\r','\r\n'])for(const line of ['','a','مرحبا','🙂']){
      const value=line+br+'end'
      probe('consistent',()=>text(call(value)))
    }
  }else if(family==='final-eol'){
    for(const v of ['','a','ص','🙂','end ','a\n'])for(const br of ['\n','\r\n']){
      probe(v,()=>text(call(v+br)))
    }
  }else if(family==='occurrences'){
    for(const v of ['','a','aa','aba','a\na','a🙂a','٣a٤','baaab']){
      probe(String(v.split('a').length-1),()=>text(call(v)))
    }
  }else if(family==='count'){
    for(const scale of [1000,60000,3600000,86400000]){
      for(const sign of [-1,1])for(const offset of [-2,-1,0,1,2]){
        const x=sign*(scale*1.5+offset)
        probe('agree',()=>{
          const m=/^(-?\d+)\s+(seconds?|minutes?|hours?|days?)$/i.exec(text(call(x)))
          if(!m)throw Error('Unsupported form')
          return (Math.abs(Number(m[1]))===1)!==/s$/i.test(m[2])?'agree':'disagree'
        })
      }
    }
  }else if(family==='stable'){
    for(const word of ['person','people','child','children','men','women','fish','specimen','specimens','equipment','criterion','analyses','series','oxen','buses','status','indices','potatoes','sheep','regimens','abdomens','omens','firemen','salesmen']){
      for(const variant of [word,word.toUpperCase(),word[0].toUpperCase()+word.slice(1)]){
        probe('stable',()=>{
          const once=text(call(variant))
          return text(call(once))===once?'stable':'changed'
        })
      }
    }
  }else if(family==='decimal'){
    for(let i=1;i<=1024;i++){
      probe(String(Number((i/1024).toFixed(6)))+'KB',()=>text(call(i)))
    }
  }else if(family==='numeric'){
    for(const n of [0,1,-1,0.25,1e-8,1e18,Number.MAX_SAFE_INTEGER]){
      for(const value of [n,String(n),' '+n+' ',n.toExponential()]){
        probe('true',()=>call(value)===true?'true':'false')
      }
    }
    for(const value of ['',' ','NaN','Infinity','--1','1x'])probe('false',()=>call(value)===false?'false':'true')
  }else if(family==='lines'){
    for(const br of ['\n','\r','\r\n'])for(const a of ['',' ','\t',' \t'])for(const b of ['',' ','\t','\t ']){
      probe(' a'+br+'ب ',()=>text(call(' a'+a+br+b+'ب ')))
    }
  }else if(family==='duration'){
    // Include the integer precision boundaries of intermediate unit conversions.
    const powers=Array.from({length:53},(_,i)=>2**i)
    for(const scale of [1000,60000,3600000,86400000,...powers]){
      for(const sign of [-1,1])for(const offset of [-2,-1,0,1,2]){
        const n=sign*(scale+offset)
        probe(String(n),()=>text(call(n)))
      }
    }
  }else if(family==='path'){
    for(const dir of ['','/','a/','/a/b/','مرحبا/']){
      for(const name of ['file','..','...','.name','.a.b','a.','x.txt','صورة.png']){
        probe('matches-node',()=>text(call(dir+name)))
      }
    }
  }else if(family==='html'){
    for(const a of ['a','&','&amp;','&&','ص','🙂','']){
      for(const b of ['','&','x',';','ر']){
        probe((a+b).replaceAll('&','&amp;'),()=>text(call(a+b)))
      }
    }
  }else if(family==='url'){
    // Adjacent segments cannot join to form a new percent triplet or surrogate pair.
    const parts=[['a','a'],[' ','%20'],['%20','%20'],['%af','%af'],['%z','%25z'],
      ['ص','%D8%B5'],['🙂','%F0%9F%99%82'],['\ud800','%EF%BF%BD'],['\udfff','%EF%BF%BD']]
    for(const [a,encodedA] of parts)for(const [b,encodedB] of parts){
      if(a==='\ud800'&&b==='\udfff')continue
      probe(encodedA+encodedB,()=>text(call(a+b)))
    }
    for(const tail of ['','0','9','A','F','a','f','z','20','aF','F0','zz']){
      const expected=/^[0-9a-f]{2}$/i.test(tail)?'/%'+tail:'/%25'+tail
      probe(expected,()=>text(call('/%'+tail)))
    }
  }else throw Error('Unknown contract')
  return rows
}

export function analyze(input:unknown){
  if(!Array.isArray(input)||input.length===0||input.length>2048)throw Error('Invalid sample size')
  let mismatches=0,errors=0
  const examples:number[]=[]
  for(const [index,row] of input.entries()){
    if(!row||typeof row.expected!=='string'||row.expected.length>512||
       !(row.actual===null||(typeof row.actual==='string'&&row.actual.length<=512)))throw Error('Invalid result')
    if(row.actual===null)errors++
    else if(row.actual!==row.expected)mismatches++
    if(row.actual!==row.expected&&examples.length<4)examples.push(index+1)
  }
  return {total:input.length,mismatches,errors,examples}
}

export function recommend(text:string): Family | undefined {
  const signals: Family[]=[]
  const comparator=/module\.exports\s*=\s*function\s+(equal|deepEqual)\s*\(\s*\w+\s*,\s*\w+\s*\)/.exec(text)?.[1]
    ?? /exports\.(dequal)\s*=\s*dequal\b/.exec(text)?.[1]
  if(comparator && text.includes('Object.keys(')
    && (text.match(new RegExp('\\b'+comparator+'\\s*\\(', 'g'))?.length??0)>1) signals.push('json-equality')
  if(/module\.exports\s*=\s*\{[^}]*\bcalculate\b/.test(text)&&/viewBox/.test(text)&&/function parseViewbox\s*\(/i.test(text)) signals.push('svg-box')
  if(/module\.exports\s*=\s*rangeParser\b/.test(text)&&/function rangeParser\s*\(/.test(text)) signals.push('suffix-range')
  if(/function createParser\s*\(/.test(text)&&/export\s*\{[^}]*\bcreateParser\b/.test(text)&&/\bonEvent\b/.test(text)) signals.push('events')
  if(/export function capitalCase\s*\(/.test(text)) signals.push('capital')
  if(/function createDedent\(/.test(text)&&/module\.exports\s*=\s*exports\.default/.test(text)) signals.push('literal')
  if(/function declarations\(/.test(text)&&/VALUE_REGEX/.test(text)&&/module\.exports\s*=\s*index\b/.test(text)) signals.push('css-text')
  if(/\.prototype\.indexForLocation\s*=/.test(text)&&/\.prototype\.locationForIndex\s*=/.test(text)) signals.push('position')
  if(/export default function stripFinalNewline\(/.test(text)) signals.push('final-eol')
  if(/export function ccount\(/.test(text)) signals.push('occurrences')
  if (/module\.exports\s*=\s*encodeUrl\b/.test(text)) signals.push('url')
  if (/module\.exports\s*=\s*escapeHtml\b/.test(text)) signals.push('html')
  if (/export default function parseMilliseconds\(/.test(text)) signals.push('duration')
  if (/module\.exports\s*=\s*posix\b/.test(text) && /parse:\s*function parse\(/.test(text)) signals.push('path')
  if (/Math\.round\(/.test(text) && /['"]second['"]/.test(text) && /['"]hour['"]/.test(text)) signals.push('count')
  if (/\.singular\s*=/.test(text) && /\.plural\s*=/.test(text)) signals.push('stable')
  if (/\.toFixed\(/.test(text) && /fixedDecimals/.test(text)) signals.push('decimal')
  if (/isFinite\(/.test(text) && /typeof .*['"]number['"]/.test(text) && /return\s+[^;]*isFinite\(/.test(text)) signals.push('numeric')
  if (/export function trimLines\(/.test(text)) signals.push('lines')
  return signals.length===1 ? signals[0] : undefined
}

export async function verifyReport(path:string,raw:string,sources:Map<string,string>){
  const data=JSON.parse(raw)
  if(data?.format!=='elon-checks/v1'||!families.includes(data.family)||
     typeof data.source!=='string'|| !/^[\w.-]+\.[cm]?js$/i.test(data.source))throw Error('Invalid contract')
  const file=path.slice(0,path.lastIndexOf('/')+1)+data.source
  const source=sources.get(file)
  if(source===undefined)throw Error('Missing source')
  const bytes=await crypto.subtle.digest('SHA-256',new TextEncoder().encode(source))
  const digest=Array.from(new Uint8Array(bytes),n=>n.toString(16).padStart(2,'0')).join('')
  if(digest!==data.digest)throw Error('Source changed')
  const result=analyze(data.rows)
  const family:Family=data.family
  // Regenerate labels from the built-in cases, never from untrusted report strings.
  const cases:Input[]=[]
  const expected=exercise(family,value=>{ cases.push(value);return undefined })
  if(expected.length!==result.total||expected.some((r,i)=>r.expected!==data.rows[i].expected))
    throw Error('Incomplete or altered contract')
  const inputs=result.examples.map(index=>JSON.stringify(cases[index-1]))
  return {...result,family,file,inputs}
}
