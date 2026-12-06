import assert from 'node:assert/strict';
import fs from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import path from 'node:path';
import vm from 'node:vm';

const [copy, casesFile] = process.argv.slice(2);
const fixture = fs.readFileSync(new URL('./lair-lines.ts', import.meta.url), 'utf8');
const sections = fixture.replaceAll('\r\n', '\n').split(/^\/\/ @source /m);
assert.equal(sections.shift(), '');
assert.equal(sections.length, 2);
const [queue, limits] = sections.map(section => {
    const newline = section.indexOf('\n');
    const [, file, first, last] = /^(\S+) (\d+)-(\d+)$/.exec(section.slice(0, newline));
    const lines = section.slice(newline + 1).replace(/\n$/, '').split('\n');
    assert.equal(lines.length, Number(last) - Number(first) + 1);
    const pinned = fs.readFileSync(path.join(copy, file), 'utf8').replaceAll('\r\n', '\n').split('\n');
    lines.forEach((line, i) => assert.equal(line, pinned[Number(first) + i - 1], file + ':' + (Number(first) + i)));
    return lines.join('\n');
});

const sandbox = vm.createContext({
    t: (_key, args) => args.text,
    messageOf: error => String(error),
});
const source = stripTypeScriptTypes(queue.replace(/^import .*;\n/gm, ''))
    .replace(/^export function /gm, 'function ');
const merge = /if \((last && [\s\S]*?)\) \{\n\s+last\.input =/.exec(source)[1];
const release = /const release = (.*);/.exec(source)[1];
const preview = /const points = Array\.from\(failed\.text\);\n\s*const shown = [^\n]+;/.exec(source)[0];
const cut = /const shown = (.*?) \? /.exec(preview)[1];

const oracle = vm.runInContext([
    limits.replace(/^export /, ''),
    source,
    '({',
    '    remote_text_total_max: () => REMOTE_TEXT_TOTAL_MAX,',
    "    code_points: text => countOf({ type: 'text', text }),",
    '    merge_verdict: (last, input, added, REMOTE_TEXT_TOTAL_MAX) => Number(Boolean(' + merge + ')),',
    '    preview: (failed, FAILED_TEXT_PREVIEW) => { ' + preview + ' return shown; },',
    '    preview_cut: (failed, FAILED_TEXT_PREVIEW) => { ' + preview + ' return Number(' + cut + '); },',
    '    is_release: ' + release + ',',
    '})',
].join('\n'), sandbox);

const handlers = {
    remote_text_total_max: oracle.remote_text_total_max,
    code_points: oracle.code_points,
    merge_verdict(hasLast, started, lastIsText, inputIsText, count, added, max) {
        const last = hasLast ? { started: Boolean(started), input: { type: lastIsText ? 'text' : 'key' }, count } : undefined;
        return oracle.merge_verdict(last, { type: inputIsText ? 'text' : 'key' }, added, max);
    },
    preview: (text, max) => oracle.preview({ text }, max),
    preview_cut: (text, max) => oracle.preview_cut({ text }, max),
    is_release: (kind, phase) => Number(oracle.is_release({
        type: kind === 1 ? 'mouse' : 'key',
        phase: phase === 1 ? 'up' : 'down',
    })),
};
const reached = new Map();
for (const [entry, ...args] of JSON.parse(fs.readFileSync(casesFile, 'utf8'))) {
    const result = handlers[entry](...args);
    const row = typeof result === 'string' ? 'x' + Buffer.from(result).toString('hex') : String(result);
    console.log(row);
    reached.set(entry, (reached.get(entry) ?? 0) + 1);
}
for (const [entry, count] of reached) {
    console.error(entry + ' cases ' + count);
}
