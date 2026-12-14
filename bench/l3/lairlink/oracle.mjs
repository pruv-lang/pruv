import {readFileSync, openSync, writeFileSync, closeSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import assert from 'node:assert/strict';
import {cases} from './generator.mjs';

const read = path => readFileSync(process.argv[2]+'/src/'+path+'.ts','utf8');
const moduleURL = source => 'data:text/javascript;base64,'+Buffer.from(stripTypeScriptTypes(source)).toString('base64');
let source = read('logic/lair-link');
for (const file of ['cli-door','mcp-field-rules']) {
  source = source.replace('../shared/'+file, moduleURL(read('shared/'+file)));
}
// Expose the original prompt assignment separately. The raw limit prevents reaching this bound in a link.
const assignment = source.match(/^  const prompt = stripUnsafeText.*$/m)[0];
source += '\nexport function probe(text: string) { const params = new Map([["prompt", text]]);\n'+assignment+'\nreturn prompt.trim() ? prompt : ""; }';
const api = await import(moduleURL(source));
assert.equal(api.LAIR_LINK_MAX_CHARS,8192);
assert.equal(api.LAIR_LINK_PROMPT_MAX_CHARS,20000);
const hex = s => 's'+Buffer.from(s).toString('hex');
const mcpHex = s => 'u'+Buffer.from(s,'utf16le').swap16().toString('hex');
const list = (xs, convert = hex) => [xs.length,...xs.map(convert)];
const counts = {};
const input = openSync('work/inputs','w'), output = openSync('work/oracle','w');
for (const [smoke,op,raw,engines] of cases()) {
  let row;
  if (op !== 'L') row = [op,hex(op === 'S' ? api.stripUnsafeText(raw) : api.probe(raw))];
  else {
    const r = api.parseLairLink(raw,engines);
    if (!r.ok) row = [r.reason];
    else {
      const a = r.action;
      if (a.kind === 'open-session') row = ['session',hex(a.sessionId)];
      else if (a.kind === 'prefill-new') {
        const folder = a.folder ?? '';
        const last = folder.charCodeAt(folder.length-1);
        row = ['new',hex(folder),last >= 0xd800 && last <= 0xdbff ? last : 0,hex(a.prompt ?? ''),hex(a.engine ?? '')];
      } else {
        const t = a.transport;
        row = [t.kind,hex(a.name),mcpHex(t.url ?? t.command),...list(t.args ?? [],mcpHex),...list(a.envNames),...list(a.headerNames),a.droppedValues];
      }
      row.push(hex(r.normalized));
    }
  }
  counts[row[0]] = (counts[row[0]] ?? 0)+1;
  writeFileSync(input,[smoke,op,hex(raw),...list(engines)].join(' ')+'\n');
  writeFileSync(output,row.join(' ')+'\n');
}
closeSync(input); closeSync(output);
assert.equal(Object.keys(counts).length,17);
console.log(counts);
