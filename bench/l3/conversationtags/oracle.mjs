import {readFileSync, openSync, writeFileSync, closeSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {pathToFileURL} from 'node:url';
import assert from 'node:assert/strict';
import {cases} from './generator.mjs';

const base = process.argv[2];
const read = name => readFileSync(base+'/src/'+name+'.ts', 'utf8');
const url = source => 'data:text/javascript;base64,'+Buffer.from(stripTypeScriptTypes(source)).toString('base64');
const valibot = pathToFileURL(base+'/package/dist/index.mjs').href;
const colors = url(read('shared/conversation-color'));
const backend = url(read('backend/conversation-color').replace('../shared/conversation-color', colors));
function cut(source, pattern) {
    const m = source.match(pattern);
    assert.ok(m, String(pattern));
    return m[0];
}
// Include only declarations used by these readers. Both WireErrors pass a sentence.
const wire = read('shared/i18n/wire');
const errors = url(cut(wire, /^export function wire<[^]*?^}/m)+'\n'+cut(wire, /^export class WireError [^]*?^}/m));
const {WireError} = await import(errors);
const common = read('backend/inputs/common');
const inputs = url([
    `import * as v from '${valibot}';`,
    cut(read('backend/requests/common'), /^export const identifier = .*$/m),
    cut(common, /^export const CONTROL_CHARS = .*$/m),
    cut(common, /^export function fits\([^]*?^}/m),
    cut(common, /^export const idSchema = .*$/m),
].join('\n'));
const source = read('backend/inputs/conversation-tags')
    .replace("'valibot'", "'"+valibot+"'")
    .replace('../../shared/conversation-color', colors)
    .replace('../../shared/i18n/wire', errors)
    .replace('../conversation-color', backend)
    .replace('./common', inputs);
const {CONVERSATION_TAGS_INPUTS: readers} = await import(url(source));
const hex = s => 's'+Buffer.from(s).toString('hex');
function encode(value, rows=[], parent=-1, key='') {
    const index = rows.length;
    const k = value === null ? 0 : typeof value === 'boolean' ? 1 : typeof value === 'number' ? 2
        : typeof value === 'string' ? 3 : Array.isArray(value) ? 4 : 5;
    const bits = Buffer.alloc(8);
    if (k === 2) bits.writeDoubleBE(value);
    rows.push([parent, hex(key), k, hex(k === 3 ? value : ''), k === 1 ? +value : bits.readBigUInt64BE()].join(' '));
    if (k >= 4) for (const [key, item] of Object.entries(value)) encode(item, rows, index, key);
    return rows;
}
const input = openSync('work/inputs','w'), output = openSync('work/oracle','w');
const counts = {};
for (const [op, kind, r] of cases()) {
    let result;
    try {
        result = readers[kind](r);
    } catch (error) {
        if (!(error instanceof WireError)) throw error;
        result = error.i18n;
    }
    const row = JSON.stringify(result) ?? 'undefined';
    const key = kind+' '+(result?.key ?? result?.kind ?? 'undefined');
    counts[key] = (counts[key] ?? 0)+1;
    writeFileSync(input, [op,...encode(r)].join(' ')+'\n');
    writeFileSync(output, row+'\n');
}
closeSync(input);
closeSync(output);
console.log(counts);
