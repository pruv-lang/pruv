import {openSync,closeSync,writeFileSync,readFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {DatabaseSync} from 'node:sqlite';
import assert from 'node:assert/strict';
import {cases} from './generator.mjs';

const source=readFileSync(process.argv[2]+'/src/backend/record-digest.ts','utf8');
const api=await import('data:text/javascript;base64,'+Buffer.from(stripTypeScriptTypes(source)).toString('base64'));
const input=openSync('work/inputs','w'), oracle=openSync('work/oracle','w');
const hex=s=>'s'+Buffer.from(s).toString('hex');
const units=s=>'u'+Buffer.from(s,'utf16le').swap16().toString('hex');
const number=x=>{const b=Buffer.alloc(8);b.writeDoubleBE(x);return Number.isNaN(x)?'nan':b.toString('hex')};
const cell=v=>v===null?'n':typeof v==='string'?hex(v):typeof v==='number'?'d'+number(v):'b'+Buffer.from(v).toString('hex');
const list=xs=>[xs.length,...xs.map(hex)];
let count=0,tables=0,rows=0,copies=0,projects=0;
for (const [version,fill] of cases()) {
  const db=new DatabaseSync(':memory:');
  db.exec('PRAGMA user_version='+version);
  fill(db);
  const queries=[];
  const digest=api.digestRecords({prepare(sql){
    if(sql.startsWith('SELECT * FROM ')) queries.push(sql);
    return db.prepare(sql);
  }});
  const defs=db.prepare('SELECT type,name,sql FROM sqlite_master ORDER BY type,name,sql').all();
  const names=api.recordTableNames(db);
  assert.deepEqual(api.digestTables(db,names),digest.tables);
  assert.equal(digest.schema,api.digestSchema(db));
  const data=[version,defs.length,...defs.flatMap(d=>[hex(d.type),hex(d.name),cell(d.sql)]),names.length];
  const expected=[digest.userVersion,digest.schema,...list(names)];
  for (const [i,name] of names.entries()) {
    const keys=db.prepare('SELECT name FROM pragma_table_info(?) WHERE pk>0 ORDER BY pk').all(name).map(k=>k.name);
    const stmt=db.prepare(queries[i]);
    const cols=stmt.columns().map(c=>c.name);
    stmt.setReturnArrays(true);
    const values=stmt.all();
    data.push(hex(name),...list(keys),...list(cols),values.length);
    for(const row of values) data.push(...row.map(cell));
    expected.push(hex(queries[i]),digest.tables[name].rows,digest.tables[name].sha256);
    tables++; rows+=values.length;
  }
  for(const [name,sql] of [['sessions',"SELECT id,'',record FROM sessions ORDER BY id"],
      ['turns',"SELECT session_id,id,record FROM turns ORDER BY session_id,position"],
      ['project_sources','SELECT project_id,id,record FROM project_sources ORDER BY project_id,id']]){
    const records=names.includes(name)?db.prepare(sql).all():[];
    data.push(records.length);
    for(const r of records)data.push(...Object.values(r).map(hex));
  }
  // findCopies requires sessions. Empty/table-only cases exercise digest functions only.
  const result=names.includes('sessions')?api.findCopies(db):{copies:[],projectCopies:[]};
  expected.push(result.copies.length);
  for(const f of result.copies)expected.push(hex(f.sessionId),units(f.id),units(f.name),number(f.size),units(f.sha256));
  expected.push(result.projectCopies.length);
  for(const f of result.projectCopies)expected.push(hex(f.projectId),hex(f.id),units(f.name),
    'size' in f?number(f.size):'-','sha256' in f?units(f.sha256):'-');
  copies+=result.copies.length; projects+=result.projectCopies.length;
  writeFileSync(input,data.join(' ')+'\n');
  writeFileSync(oracle,expected.join(' ')+'\n');
  db.close(); count++;
}
closeSync(input);closeSync(oracle);
console.log({count,tables,rows,copies,projects});
