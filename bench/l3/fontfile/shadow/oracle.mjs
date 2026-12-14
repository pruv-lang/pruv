import {readFileSync, openSync, writeFileSync, closeSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import assert from 'node:assert/strict';
import {cases} from './generator.mjs';

const source = path => readFileSync(process.argv[2]+'/src/'+path+'.ts','utf8');
assert.match(source('shared/theme-catalog'), /THEME_FONT_EXTENSIONS = \['ttf', 'otf', 'woff2'\] as const/);
const js = stripTypeScriptTypes(source('logic/font-file'));
const api = await import('data:text/javascript;base64,' + Buffer.from(js).toString('base64'));
const hex = b => 'b' + b.toString('hex');
const input = openSync('work/inputs','w');
const output = openSync('work/oracle','w');
function info(tables) {
  const {family,weight,italic} = api.readFontInfo(tables);
  return [hex(Buffer.from(family,'utf16le').swap16()),weight,+italic];
}
for (const [fixture,bytes,name,os2] of cases()) {
  const ts = api.sfntTables(bytes);
  const view = t => t ? [t.byteOffset - bytes.byteOffset,t.length] : [-1,0];
  const row = [api.sniffFont(bytes) ?? '-',...view(ts.name),...view(ts['OS/2']),...info(ts)];
  const w = api.woff2Layout(bytes);
  if (!w) row.push('-');
  else {
    row.push(w.dataAt,w.dataLength,w.tables.length);
    for (const t of w.tables) row.push(t.tag,t.offset,t.length);
  }
  const fields = [fixture,hex(bytes)];
  if (name) {
    fields.push(hex(name),hex(os2));
    row.push(...info({name,'OS/2':os2}));
  }
  writeFileSync(input,fields.join(' ')+'\n');
  writeFileSync(output,row.join(' ')+'\n');
}
closeSync(input);
closeSync(output);
