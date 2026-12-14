import {readFileSync, openSync, writeFileSync, closeSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import assert from 'node:assert/strict';
import {cases} from './generator.mjs';

const read = name => readFileSync(process.argv[2]+'/src/'+name+'.ts','utf8');
const url = source => 'data:text/javascript;base64,'+Buffer.from(stripTypeScriptTypes(source)).toString('base64');
function cut(source, pattern) {
    const m=source.match(pattern);
    assert.ok(m,String(pattern));
    return m[0];
}
const wire = read('shared/i18n/wire');
const errors = url(cut(wire,/^export function wire<[^]*?^}/m)+'\n'+cut(wire,/^export class WireError [^]*?^}/m));
const {WireError} = await import(errors);
const common=url(cut(read('backend/requests/common'),/^export const identifier = .*$/m));
const folders=url(read('backend/session-folder-order').replace('../shared/i18n/wire',errors));
const source=read('backend/remote-rows').replace('../shared/i18n/wire',errors)
    .replace('../logic/schedule-marks',url(read('logic/schedule-marks')))
    .replace('./requests/common',common).replace('./session-folder-order',folders);
const {readRemoteRows,readRemoteOpen}=await import(url(source));

const hex=s=>'s'+Buffer.from(s).toString('hex');
const opt=(v,f=hex)=>v==null?'-':f(v);
const bit=v=>v?1:0;
const number=n=>n;
const vec=(xs,f)=>[xs.length,...xs.flatMap(f)];
const arg=v=>typeof v==='string'?hex(v):'-';
function encode(op,input,d,deps) {
    const args=op==='open'?[3,arg(input),bit(deps.isTemporary(input))]:[
        input===undefined?0:input===null?1:Array.isArray(input)?2:4,
        ...vec(Array.isArray(input)?input:[],arg)];
    return [...args,...vec(d.sessions,s=>[hex(s.id),opt(s.pinned,bit),hex(s.updatedAt),
        bit(s.temporary),bit(s.hidden??s.temporary),hex(s.projectPath),hex(s.title),hex(s.preview),
        s.comments,s.openComments,bit(s.foreign),hex(s.draft.text),s.draft.revision,opt(s.draft.temporary,bit)]),
        ...vec(d.views,s=>[hex(s.id),hex(s.name),bit(s.local),bit(s.script),bit(s.done),
            bit(s.chat?.kind==='none'),opt(s.chat?.sessionId),opt(s.lastSessionId),
            ...vec(s.runs,r=>hex(r.sessionId??'')),opt(s.nextAt),bit(s.paused)]),
        ...vec(d.folders,f=>[hex(f.id),hex(f.name),opt(f.path),opt(f.auto,bit),hex(f.createdAt),opt(f.order,number)]),
        ...vec(d.projects,p=>[hex(p.id),hex(p.name),hex(p.path),bit(p.folders),...vec(p.folders??[],f=>hex(f.path)),
            opt(p.defaultFolderId),hex(p.createdAt),opt(p.groupId),opt(JSON.stringify(p.rolePolicy)),
            opt(p.rolePolicyState),opt(p.rolePolicyRevision),opt(p.autoCompactTokens,number)]),
        ...vec(d.tags,t=>[hex(t.id),hex(t.color),opt(t.name)]),opt(d.workspace),...vec(d.projectPaths,hex),
        ...vec(Object.entries(d.statuses),([p,s])=>[hex(p),opt(s.missing,bit),opt(s.branch),opt(s.commit),opt(s.worktree,bit)]),
        hex(d.visible),hex(d.hidden)].join(' ');
}

const inputs=openSync('work/inputs','w'), oracle=openSync('work/oracle','w');
const counts={};
for(const [op,arg,d] of cases()){
    const sessions=new Map(d.sessions.map(s=>[s.id,s]));
    const paths=[];
    const totals=new Map(d.sessions.map(s=>[s.id,s.comments]));
    const deps={sessions:()=>sessions.values(),session:id=>sessions.get(id),
        isTemporary:id=>d.ended?.includes(id) || (sessions.get(id)?.hidden??sessions.get(id)?.temporary??false),
        commentTotals:()=>totals,scheduleViews:()=>d.views,
        row:(s,map)=>({id:s.id,title:s.title,preview:s.preview,comments:map?map.get(s.id):s.openComments}),
        draft:id=>sessions.get(id).draft,syncForeign:s=>s.foreign,folders:()=>d.folders,
        projects:()=>d.projects,tags:()=>d.tags,workspacePath:()=>d.workspace,projectPaths:()=>d.projectPaths,
        folderStatus:xs=>{paths.push(...xs);return d.statuses;}};
    let result;
    try{
        result=op==='open'?readRemoteOpen(arg,h=>h?d.hidden:d.visible,deps):readRemoteRows(arg,deps);
    }catch(e){
        if(!(e instanceof WireError))throw e;
        result={code:e.i18n.key,text:e.message};
    }
    const label=result.code?'error':op==='open'?'open':result.folders?'all':'listed';
    counts[label]=(counts[label]??0)+1;
    writeFileSync(inputs,encode(op,arg,d,deps)+'\n');
    writeFileSync(oracle,JSON.stringify({result,paths})+'\n');
}
closeSync(inputs);
closeSync(oracle);
console.log(counts);
