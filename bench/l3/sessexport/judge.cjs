const fs = require('node:fs')
const crypto = require('node:crypto')
const assert = require('node:assert/strict')
const {DatabaseSync} = require('node:sqlite')
const {fixture, checkFields} = require('./generate.cjs')
const [root, mode, name] = process.argv.slice(2)
const ts = require(root+'/oracle.cjs')
const native = require(root+'/addon.node')
const cases = ['empty','patches','old','versions','edges','markers','rich','questions','fences','clipping','numbers','partial','dates','product','full']
const path = n => root+'/'+n+'.db'
const sha = body => crypto.hash('sha256',body)

function prepare(n) {
  const {session,turns,memories,legacy,date}=fixture(n)
  const db = new DatabaseSync(path(n))
  const table = name => 'CREATE TABLE '+name+'(session_id TEXT, position INTEGER, id TEXT, record TEXT, PRIMARY KEY(session_id,position));'
  db.exec('BEGIN;'+table('turns')+(legacy?'':table('turn_details')))
  const put = db.prepare('INSERT INTO turns VALUES(?,?,?,?)')
  const detail = !legacy && db.prepare('INSERT INTO turn_details VALUES(?,?,?,?)')
  for(const [i,t] of turns.entries()){
    if(legacy) put.run(session.id,i,t.id,JSON.stringify(t))
    else {
      const row=ts.splitStored(t)
      put.run(session.id,i,t.id,row.skeleton)
      detail.run(session.id,i,t.id,row.detail)
    }
  }
  if(legacy) ts.migrateTurnDetails(db)
  db.exec('COMMIT')
  db.close()
  fs.writeFileSync(path(n)+'.json',JSON.stringify({session,memories,date}))
}

function load(n,en) {
  const file=path(n)
  const {session,memories,date}=JSON.parse(fs.readFileSync(file+'.json'))
  const db=new DatabaseSync(file,{readOnly:true})
  const store=Object.assign(Object.create(ts.SessionStore.prototype),{db})
  for(const {position,record} of db.prepare('SELECT position,record FROM turns ORDER BY position').iterate()){
    const t=JSON.parse(record)
    if(t.status==='completed') Object.defineProperty(t,'reply',{get(){throw Error('read lazy reply')},enumerable:true})
    ts.markDeferred(t,session.id,t.id,position)
    session.turns.push(t)
  }
  function args(){
    const {turns,queue,...meta}=session
    return {...meta,ids:turns.map(t=>t.id),pending:queue?.length??0,now:date,memories,en}
  }
  const now=new Date(date)
  return {db,args,file,run:{
    ts:()=>Buffer.from(ts.sessionMarkdown(store.withDetails(session),now,memories,en?'en':'ko',d=>d.fullTask)),
    hand:()=>native.hand(file,JSON.stringify(args())),
    pruv:()=>native.parsed(file,JSON.stringify(args()))
  }}
}

function check(n,en) {
  const {run,db,args,file}=load(n,en)
  const ref=run.ts(), expected=sha(ref)
  assert.ok(!ref.includes('PRIVATE '),n)
  if(n==='product'&&!en) assert.equal(expected,'550b2b1c22a4345a0232f886afe354187050924415a17758afa67b7ab505de44')
  if(n==='full'&&!en) assert.equal(expected,'b50c559eb14b0caebb7c8b32cbb018e635a219eab6959772641b5c0f6b7f3dff')
  for(const method of ['hand','pruv']){
    const actual=run[method]()
    assert.ok(actual.length>0,method+' rejected '+n)
    if(sha(actual)!==expected){
      const a=actual.toString(), b=ref.toString()
      let i=0
      while(i<a.length&&a[i]===b[i])i++
      throw Error(JSON.stringify({n,en,method,i,got:a.slice(i,i+120),expected:b.slice(i,i+120)}))
    }
  }
  if(n==='patches'){
    const wrong=JSON.stringify({...args(),ids:['wrong']})
    for(const f of [native.hand,native.parsed])assert.equal(f(file,wrong).length,0)
  }
  db.close()
  console.log(JSON.stringify({n,en,bytes:ref.length,sha:expected}))
}

if(mode==='prepare'){
  console.log('Turn fields:',checkFields(root))
  for(const n of cases)prepare(n)
} else if(mode==='check') {
  for(const n of cases)for(const en of [false,true])check(n,en)
} else {
  const {run,db}=load(name,false)
  global.gc()
  const quiet=process.memoryUsage.rss()/1048576
  const before=process.resourceUsage().maxRSS/1024
  const start=performance.now()
  const body=run[mode]()
  const ms=performance.now()-start
  const peak=process.resourceUsage().maxRSS/1024
  assert.ok(body.length)
  assert.ok(peak>before,"Startup high-water mark masks export peak")
  console.log(JSON.stringify({mode,ms,quiet,before,peak,growth:peak-quiet,increment:peak-before,bytes:body.length,sha:sha(body)}))
  db.close()
}
