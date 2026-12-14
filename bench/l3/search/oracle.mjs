import {readFileSync,writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {cases} from './generator.mjs';
const read=f=>readFileSync(process.argv[2]+'/src/'+f+'.ts','utf8');
const bare=s=>s.replace(/^import .*$/gm,'').replace(/\bexport /g,'');
const chat=read('shared/chat-ref').split('const UUID =')[1].split('const REF_START')[0];
const ai=read('backend/requests/ai-result');
const provider=read('backend/provider-accounts');
const messages=read('shared/i18n/async-question').match(/'asyncQuestion.answerLine': .*/g);
const src=bare('const UUID ='+chat+'\n'+read('backend/requests/search')+'\n'+read('logic/search-match')+
  '\n'+read('shared/async-reply').match(/^[^]*?export function asyncReplyDisplay[^]*?\n}/)[0]+
  '\n'+read('shared/i18n/core').match(/function fill\([^]*?\n}/)[0]+
  '\nconst messages={ko:{'+messages[0]+'},en:{'+messages[1]+'}};'+
  '\nconst asyncText={in:(lang,k,p)=>fill(messages[lang][k],p)};'+
  '\n'+provider.match(/export const REDACTED = .*/)[0]+
  '\n'+provider.match(/export function redactProviderKeys\([^]*?function tablesOf\([^]*?\n}/)[0]+
  '\n'+ai.match(/const isHighSurrogate = .*/)[0]+'\n'+ai.match(/export function clipChars[^]*?\n}/)[0]);
const load=Function('uiLanguage','wire','WireError','everKeys','everKeysEscaped',stripTypeScriptTypes(src)+
  ';return {createSearchRequests,searchTokens,matchScore,normalizedMatchScore,normalized,pathMatchScore}');
async function oracle({list,q,text,skip,participant,hide=false,english=false,keys=[],escaped=[]}){
 const {createSearchRequests,searchTokens,matchScore,normalizedMatchScore,normalized,pathMatchScore}=
   load(()=>english?'en':'ko',x=>x,Error,new Set(keys),new Set(escaped));
 if(text!==undefined){
   const t=searchTokens(q),m=matchScore(t,text);
   if(m!==normalizedMatchScore(t,normalized(text)))throw Error('score');
   const buf=Buffer.alloc(8);buf.writeDoubleBE(pathMatchScore(t,text));
   return [t,m,buf.toString('hex')];
 }
 const s=list[0];
 const api=createSearchRequests({sessionList:()=>list,session:id=>list.find(x=>x.id===id&&x.alive!==false),
   copyKept:t=>t.kept,participantScope:async()=>({sessionIds:list.filter(x=>x.allowed).map(x=>x.id)}),
   archivedTasks:id=>new Map(list.find(x=>x.id===id).delegations?.filter(d=>d.full).map(d=>[d.id,d.full])),
   deliveryTexts:s=>new Map(s.turns.map(t=>[t.id,t.delivery?.text]))});
 let out=null,ids=[],detail=[];
 try {
  const {tookMs,...r}=participant?await api.participantSearch(q,[],skip,hide):await api.searchSessionsLatest(q,skip,hide);
  out=r;
  ids=(participant?await api.participantFind(s.id,q,[]):api.findInSession(s.id,q)).turnIds;
 }catch(e){if(e.message!=='wireRequests.search.queryLength')throw e}
 if(!participant && q.normalize('NFC').trim().length<=200)detail=api.findInSessionDetailed(s.id,q).items;
 return [out,ids,detail];
}
writeFileSync('work/cases.json',JSON.stringify(cases));
writeFileSync('work/expected.json',JSON.stringify(await Promise.all(cases.map(oracle))));
