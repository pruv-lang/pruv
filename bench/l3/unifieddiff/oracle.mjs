import {readFileSync, openSync, writeFileSync, closeSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {stripTypeScriptTypes} from 'node:module';
import assert from 'node:assert/strict';
import {cases} from './generator.mjs';

const read = path => readFileSync(process.argv[2] + '/src/' + path + '.ts', 'utf8');
const code = read('backend/unified-diff');
assert.equal(createHash('sha256').update(code).digest('hex'), '08d2d5bf341f5365e3d365fdb46ce948df344698008c705d20cc786c4a6ba391');
const api = await import('data:text/javascript;base64,' + Buffer.from(stripTypeScriptTypes(code)).toString('base64'));
const fields = read('shared/turn-parts').split('export interface FileChangeSummary {')[1].split('\n}')[0];
assert.deepEqual([...fields.matchAll(/^  (\w+)\??:/gm)].map(m => m[1]), ['path','kind','added','removed']);

const hex = s => 's' + Buffer.from(s).toString('hex');
const strings = xs => [xs.length, ...xs.map(hex)];
const rows = xs => [xs.length, ...xs.flatMap(c => {
  assert.deepEqual(Object.keys(c), ['path','kind','added','removed']);
  return [hex(c.path), c.kind, c.added, c.removed];
})];
const input = openSync('work/inputs','w');
const output = openSync('work/oracle','w');
let summaries = 0, patches = 0;
for (const c of cases()) {
  let args, result;
  if ('diff' in c) {
    ++summaries;
    const r = api.summarizeDiff(c.diff, c.limit);
    args = ['S', c.limit ?? 100, hex(c.diff)];
    result = ['S', r.dropped, ...rows(r.changes)];
  } else {
    ++patches;
    args = ['P', ...rows(c.changes), ...strings(c.patched), ...strings(c.roots)];
    const roots = new Set(c.roots);
    result = ['P', ...rows(api.withPatchPaths(c.changes, c.patched, path => roots.has(path)))];
  }
  writeFileSync(input, [c.smoke ?? '-', ...args].join(' ') + '\n');
  writeFileSync(output, result.join(' ') + '\n');
}
closeSync(input);
closeSync(output);
console.log({summaries, patches});
