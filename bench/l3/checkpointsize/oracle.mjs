import assert from 'node:assert/strict';
import {readFileSync, openSync, writeSync, closeSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {cases} from './generator.mjs';

const read = path => readFileSync(process.argv[2] + '/src/' + path + '.ts', 'utf8');
const url = src => 'data:text/javascript;base64,' + Buffer.from(stripTypeScriptTypes(src)).toString('base64');
const wire = read('shared/i18n/wire').match(/^export function wire<[^]*?^}/m)[0];
const moduleUrl = url(read('backend/checkpoint-size-policy')
    .replace('../shared/i18n/wire', url(wire)) + '\nexport {largeAt, noticed, probing};');
const hex = s => Buffer.from(s).toString('hex');
const token = s => s === undefined ? '-' : 's' + hex(s);
const input = openSync('work/inputs', 'w'), output = openSync('work/oracle', 'w');
let sequence = 0;
for (const ops of cases()) {
    const ts = await import(moduleUrl + '#' + sequence++);
    const owners = new Map(), callbacks = [], rows = [];
    const row = (kind, value, key = '') => rows.push(kind + ':' + value + ':' + hex(key) + '|');
    const id = p => p === undefined ? -1 : owners.get(p);
    writeSync(input, ops.length + '\n');
    for (const [i, {kind, key = '', reason, value = 0}] of ops.entries()) {
        writeSync(input, [kind, token(key), token(reason?.key), value].join(' ') + '\n');
        switch (kind) {
            case 0: row(kind, +ts.isLargeFolder(key, value)); break;
            case 1: row(kind, +ts.noteLargeFolder(key, reason, value)); break;
            case 2: {
                callbacks[i] = ts.beginProbe(key);
                const promise = ts.pendingProbe(key);
                assert.ok(promise instanceof Promise);
                if (!owners.has(promise)) owners.set(promise, i);
                row(kind, +(id(promise) === i));
                break;
            }
            case 3: row(kind, id(ts.pendingProbe(key))); break;
            case 4: assert.equal(callbacks[value](), undefined); row(kind, -1); break;
            case 5: {
                const text = ts.takeLargeNotice(key, () => Boolean(value));
                if (text === undefined) row(kind, -1);
                else {
                    assert.deepEqual(text, {key: ts.LARGE_FOLDER_KEY});
                    row(kind, 0, text.key); // zero parameters
                }
                break;
            }
            default: assert.fail(kind);
        }
    }
    row(6, ts.MAX_FILE_BYTES);
    row(7, ts.CROSS_EDIT_LIMIT);
    row(8, ts.LARGE_FOLDER_RECHECK_MS);
    row(9, ts.largeAt.size);
    for (const [key, at] of ts.largeAt) row(10, at, key);
    row(11, ts.noticed.size);
    for (const key of ts.noticed) row(12, 1, key);
    row(13, ts.probing.size);
    for (const [key, promise] of ts.probing) row(14, id(promise), key);
    writeSync(output, rows.join('') + '\n');
}
closeSync(input);
closeSync(output);
