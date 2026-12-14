import {readFileSync, writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import assert from 'node:assert/strict';
import {cases} from './generator.mjs';

const ts = name => readFileSync(process.argv[2]+'/src/backend/'+name+'.ts','utf8');
const open = ts('sub-sessions').match(/^export function hasOpenQuestion\b[^]*?^}/m)[0];
const source = open+'\n'+ts('session-summary').replace(/^import .*$/gm,'');
const api = Function('"use strict";\n'+stripTypeScriptTypes(source).replace(/^export /gm,'')+
  '\nreturn {sortedSessions,snapshotRows,sessionSummary};')();

// Test transport only. Pass through stored branch and WireText payloads losslessly.
const str = v => v===undefined ? '-' : 's'+Buffer.from(v).toString('hex');
const opaque = v => str(JSON.stringify(v));
const bit = v => +Boolean(v);
const flag = v => v===undefined ? '-' : bit(v);
const num = v => v===undefined ? '-' : v===null ? 'null' : v;
const list = (vs,f) => [vs?.length??0,...(vs??[]).flatMap(f)];
const optional = (v,f) => v===undefined ? [0] : [1,...f(v)];
const person = v => [str(v.personId),str(v.name)];
const terminal = v => [str(v.state),flag(v.started),str(v.doneAt)];
const schedule = v => [str(v.scheduleId),str(v.name)];
function entry({session:s,attention:a,parts:p,canDelete}) {
  return [str(s.id),str(s.title),bit(s.temporary),opaque(s.settingsAssistant),flag(s.pinned),
    str(s.folderId),str(s.projectId),str(s.tagId),bit(s.noFolder),str(s.projectPath),str(s.engine),
    str(s.model),str(s.createdAt),str(s.updatedAt),
    ...list(s.turns,t=>[str(t.status),str(t.createdAt),...list(t.asyncQuestions,q=>str(q.id))]),
    ...list(s.queue,q=>str(q.state)),...list(s.compactions,c=>[str(c.status),str(c.kind),str(c.createdAt)]),
    ...list(s.delegations,d=>[str(d.status),str(d.mode),str(d.createdAt)]),
    ...optional(s.chatFolder,f=>[bit(f.made),str(f.path)]),str(s.worktreeId),opaque(s.branch),
    str(s.parent?.sessionId),num(s.autoCompactTokens),
    ...optional(s.sync,v=>[str(v.conflictOf),opaque(v.conflictTitleI18n)]),
    ...optional(s.scheduled,schedule),str(s.approvalOverride),...optional(s.runAs,person),
    str(s.importedFrom?.source),...optional(s.terminal,terminal),
    ...list(a,v=>[str(v.kind),str(v.at),str(v.sync)]),
    p.commentCount,str(p.syncForeign),str(p.approval),str(p.locked.lockedReason),opaque(p.locked.lockedReasonI18n),
    bit(p.ending),str(p.sourceRoot),bit(p.parentLive),bit(p.running),num(p.effectiveAutoCompact),bit(canDelete)];
}
function marks(r) {
  return [flag(r.unread),...optional(r.unreadOutcome,v=>[str(v.at),bit(v.answerOnly)]),flag(r.asking)];
}
function row(r) {
  return [str(r.id),str(r.title),flag(r.temporary),flag(r.settingsAssistant),flag(r.ending),flag(r.pinned),
    str(r.folderId),str(r.projectId),str(r.tagId),flag(r.noFolder),str(r.projectPath),str(r.engine),str(r.model),
    str(r.createdAt),str(r.updatedAt),str(r.status),str(r.approval),str(r.lockedReason),opaque(r.lockedReasonI18n),
    str(r.chatFolderPath),str(r.worktreeId),str(r.sourceRoot),...marks(r),opaque(r.branch),
    str(r.parentId),num(r.autoCompactTokens),num(r.effectiveAutoCompactTokens),flag(r.openQuestion),
    str(r.syncForeign),flag(r.syncConflict),opaque(r.conflictTitleI18n),
    ...optional(r.scheduled,v=>[...schedule(v),flag(v.onlyScheduled)]),str(r.approvalOverride),
    ...optional(r.runAs,person),num(r.commentCount),num(r.queued),num(r.held),flag(r.compacting),
    flag(r.summarizing),str(r.workingSince),num(r.delegating),num(r.delegatingCommands),
    flag(r.fromLair),...optional(r.terminal,terminal)];
}

const sessions=new Map(), inputs=[], oracle=[];
let count=0;
for(const {entries,hide,reuse} of cases()){
  const old=new Map(sessions), byId=new Map();
  sessions.clear();
  for(const e of entries){
    const s=old.get(e.session.id)??{};
    for(const key of Object.keys(s)) delete s[key];
    Object.assign(s,structuredClone(e.session));
    sessions.set(s.id,s);
    byId.set(s.id,e);
  }
  assert.equal(sessions.size,entries.length);
  const rows = api.snapshotRows(api.sortedSessions(sessions,hide),s=>{
    const e=byId.get(s.id);
    return api.sessionSummary(s,e.attention,()=>e.canDelete,e.parts,reuse);
  },reuse);
  inputs.push([bit(hide),...list(entries,entry)].join(' '));
  // Check the public timing entry independently, including hidden sessions.
  const direct=list(entries,e=>marks(api.sessionSummary(e.session,e.attention,()=>e.canDelete,e.parts,false)));
  oracle.push([...list(rows,row),...direct].join(' '));
  count+=rows.length;
}
for(const [name,lines] of Object.entries({inputs,oracle})) writeFileSync('work/'+name,lines.join('\n')+'\n');
console.log(inputs.length,'snapshots,',count,'visible rows');
