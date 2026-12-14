import {readFileSync, openSync, writeFileSync, closeSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {cases} from './generator.mjs';

const source = readFileSync(process.argv[2]+'/src/shared/evidence.ts', 'utf8');
const api = await import('data:text/javascript;base64,'+Buffer.from(stripTypeScriptTypes(source)).toString('base64'));
const input = openSync('work/inputs','w'), output = openSync('work/oracle','w');
let count = 0, parsed = 0, spans = 0, matches = 0, unique = 0;
for (const [tag, text, s, c] of cases()) {
  const p = api.parseCiteKey(text);
  const ranges = api.excludedRanges(text);
  const hits = api.findCitations(text);
  const refs = api.uniqueCitations(text);
  const row = [p ? p.s+','+p.c : '-', api.citeKey({s,c}), ranges.length];
  for (const [a,b] of ranges) row.push(a,b);
  row.push(hits.length);
  for (const hit of hits) row.push(hit.s,hit.c,hit.start,hit.end);
  row.push(refs.length);
  for (const ref of refs) row.push(ref.s,ref.c);
  writeFileSync(input,[tag,s,c,'s'+Buffer.from(text).toString('hex')].join(' ')+'\n');
  writeFileSync(output,row.join(' ')+'\n');
  count++; parsed += Number(!!p); spans += ranges.length; matches += hits.length; unique += refs.length;
}
closeSync(input);
closeSync(output);
console.log({count,parsed,spans,matches,unique});
