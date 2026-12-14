import assert from 'node:assert/strict';
import {readFileSync,writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {cases} from './generator.mjs';

const ts=name=>readFileSync(process.argv[2]+'/src/'+name+'.ts','utf8');
const source=[ts('shared/reply-blocks'),ts('shared/common-memory'),
  'const {splitReply,visibleReply}=(()=>{',ts('logic/reply-blocks'),'return {splitReply,visibleReply}})();',
  ts('logic/narration')].join('\n').replace(/^import .*$/gm,'').replace(/^export /gm,'');
const api=Function('"use strict";\n'+stripTypeScriptTypes(source)+
  '\nreturn {splitProgress,stripMarkers,narrationOn,foldsAsProgress,turnDisplay,displayText,visibleReply,splitReply};')();
function check(file,type,obj){
  const body=ts('shared/'+file).split('export interface '+type+' ')[1].split('\n}')[0];
  for(const [,name] of body.matchAll(/^  (\w+)\??:/gm))assert.notEqual(obj[name],undefined,type+'.'+name);
}
const str=s=>'s'+Buffer.from(s??'').toString('hex');
const bit=b=>+Boolean(b);
const opt=(v,f)=>v===undefined?[0]:[1,f(v)];
const list=(xs,f)=>[xs?.length??0,...(xs??[]).flatMap(f)];
const activity=a=>[str(a.id),str(a.kind),str(a.title),str(a.detail),bit(a.progressOnly),bit(a.truncated),
  ...opt(a.asksUser,bit),...opt(a.noteId,str)];
const approval=a=>[...opt(a.itemId,str),str(a.kind)];
const inputs=[],oracle=[];
for(const t of cases()){
  if(!inputs.length){
    check('contracts','Turn',t);
    check('contracts','AppliedRules',t.rules);
    check('contracts','RuleFile',t.rules.files[0]);
    check('send-cancel-types','TurnCancelFields',t);
    check('request-source','RequestSourceFields',t);
    for(const type of ['TurnCompactionFields','TurnStartChoiceFields']){
      const name=ts('shared/turn-parts').split('export interface '+type+' { ')[1].match(/^(\w+)\?:/)[1];
      assert.notEqual(t[name],undefined,type+'.'+name);
    }
    check('session-run','Activity',t.activity[0]);
    check('approval','Approval',t.approvals[0]);
  }
  const reply=t.reply??'';
  for(const growing of [false,true]){
    inputs.push([bit(growing),str(reply),str(t.status),...opt(t.rules?.app?.narration,bit),
      ...list(t.activity,activity),...list(t.approvals,approval)].join(' '));
    const split=api.splitProgress(reply,growing),view=api.turnDisplay(t,growing);
    oracle.push([str(split.body),...list(split.progress,str),bit(split.endsWithProgress),str(api.stripMarkers(reply)),
      str(api.visibleReply(reply,growing)),str(api.splitReply(reply).body),bit(api.narrationOn(t)),
      ...list(t.activity,a=>bit(api.foldsAsProgress(t,a))),str(view.body),
      ...list(view.notes,n=>[str(n.id),str(n.text),bit(n.truncated)]),...opt(view.live,str),
      ...opt(view.last,str),...list(view.replyProgress,str),str(api.displayText(view))].join(' '));
  }
}
writeFileSync('work/inputs',inputs.join('\n')+'\n');
writeFileSync('work/oracle',oracle.join('\n')+'\n');
