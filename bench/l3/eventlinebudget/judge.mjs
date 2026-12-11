import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const pin = 'a72d4253d93aaa32c1b320870041bf4ed9f6e91c';
const [mode, location, seed, count, ...runners] = process.argv.slice(2);
assert(['git', 'copy'].includes(mode));
function source(path, expected) {
  const blob = mode === 'git'
    ? execFileSync('git', ['-C', location, 'show', `${pin}:${path}`])
    : readFileSync(join(location, path));
  assert.equal(createHash('sha256').update(blob).digest('hex'), expected, path);
  return blob.toString();
}

const sha256 = '6273b8c965747b1a99c2e8cbdbdfa6817edaeb6c92dd7676fa703e934b8cdf71';
const program = source('src/desktop/browser/agent-events.ts', sha256)
  .replace(/^import .*\n/gm, '').replace(/^export /gm, '');
const engine = source('src/shared/engine-text.ts', '706dbbd2d5b8058f1d90e18592054c42a2d3b821f9b3ba547a36c2e3843bd3de');
const entries = source('src/shared/engine-text-browser-results.ts', '10d6a7431091f182a2a2f4fb866d4634844822ddb86eab3d216b83cb1ae3c4ee');
const format = source('src/desktop/browser/format.ts', '4c2b83977c0205b7843edcb16ba74f610fbe37912de1f32281f7f0cb57abac02');
const engineText = engine.match(/^export function engineText[\s\S]*?^}/m)[0];
const dependencies = [engineText, entries.replace('BROWSER_RESULT_TEXT', 'RT'), format]
  .map(text => text.replace(/^export /gm, '')).join('\n');

const oldProjection = `const cost = Buffer.byteLength(text) + 1;
        if (used + cost > maxBytes) break;
        out.push(text);
        used += cost;`;
assert.equal(program.split(oldProjection).length, 2);
const adapted = program.replace(oldProjection, `const next = project(used, Buffer.byteLength(text));
        if (next > maxBytes) break;
        out.push(text);
        used = next;`);
function compile(body) {
  const js = stripTypeScriptTypes(`${dependencies}\n${body}`);
  return new Function('project', js + '\nreturn createAgentEvents();');
}
function projected(used, bytes, call, max = Number.MAX_SAFE_INTEGER) {
  if (!Number.isSafeInteger(used) || !Number.isSafeInteger(bytes) ||
      used < 0 || bytes < 0 || bytes >= max - used) return used + (bytes + 1);
  return call(used, bytes);
}

const never = () => assert.fail('invalid native call');
assert.equal(projected(2 ** 53, 2, never), 2 ** 53 + 4); // Preserve JS association and rounding.
assert.equal(projected(0.5, 2, never), 3.5);
assert.equal(projected(-1, 2, never), 2);
assert.equal(projected(7, 1, never, 8), 9);
assert.equal(projected(7, 0, (a, b) => a + b + 1, 8), 8);

const original = compile(program);
const port = compile(adapted);
const room = 'room-a';
const stream = 'session-a';
const otherRoom = 'room-b';
const otherStream = 'session-b';
const closed = (tabId, projectKey = room) => ({ kind: 'closed', projectKey, tabId, reason: 'user' });
const opened = (url, projectKey = room) => ({
  kind: 'opened', projectKey, tabId: 'tab-a', openerTabId: 'tab-b', url,
});
const download = (name, state = 'done', projectKey = room) => ({
  kind: 'download', projectKey, name, state, bytes: 1337, path: '문서/🙂.txt',
});
const drain = (max, project = room, session = stream, lang = 'ko') => [session, project, lang, max];
const unrestricted = drain(Infinity);
const joined = lines => Buffer.byteLength(lines.join('\n'));
function exercise(create, { notes, drains }, call) {
  const queue = create(call);
  for (const [session, event] of notes) queue.note(session, event);
  return drains.map(args => Array.from(queue.drain(...args)));
}
const notesOf = (...events) => events.map(event => [stream, event]);
const peek = notes => exercise(original, { notes, drains: [unrestricted] })[0];

const unicode = notesOf(download('한글🙂'));
const unicodeLines = peek(unicode);
const exact = joined(unicodeLines);
assert.equal(unicodeLines.length, 2);
assert(unicodeLines[1].includes('한글🙂'));
assert(exact > unicodeLines.join('\n').length);
const long = notesOf(opened('https://fixture.invalid/' + 'x'.repeat(500) + 'URL_END'),
  closed('tab-tail'), download('완료🙂'));
const longLines = peek(long);
assert.equal(longLines.length, 4);
assert(longLines[1].includes(long[0][1].url.slice(0, 500)));
assert(!longLines[1].includes(long[0][1].url.slice(0, 501)));
const shortPair = notesOf(opened('https://fixture.invalid/' + 'x'.repeat(500)), closed('small'));
assert(joined(peek(notesOf(shortPair[1][1]))) < joined(peek(shortPair).slice(0, 2)));

const omittedNotes = notesOf(...Array.from({ length: 21 }, (_, i) =>
  closed(`item-${i}`, i % 2 === 0 ? room : otherRoom)));
omittedNotes.splice(5, 0, [otherStream, download('unrelated', 'started', otherRoom)]);
const omittedLines = peek(omittedNotes);
assert.equal(omittedLines.length, 12); // Heading, omission line and ten retained matches.
assert(omittedLines[1].includes('1'));
assert(!omittedLines.some(line => line.includes('item-0')));
const firstAfterOmission = joined(omittedLines.slice(0, 3));

const fixed = [
  { notes: unicode, drains: [drain(exact - 1), drain(exact), unrestricted], expected: [[], unicodeLines, []] },
  { notes: unicode, drains: [drain(exact + 1), unrestricted], expected: [unicodeLines, []] },
  { notes: long, drains: [drain(joined(longLines.slice(0, 2))), unrestricted, unrestricted],
    expected: [longLines.slice(0, 2), [longLines[0], ...longLines.slice(2)], []] },
  { notes: shortPair, drains: [drain(joined(peek(notesOf(shortPair[1][1])))), unrestricted],
    expected: [[], peek(shortPair)] },
  { notes: omittedNotes, drains: [drain(firstAfterOmission - 1), drain(Infinity, otherRoom, otherStream),
      drain(firstAfterOmission), unrestricted, drain(Infinity, otherRoom)],
    expected: [[], exercise(original, { notes: omittedNotes, drains: [drain(Infinity, otherRoom, otherStream)] })[0],
      omittedLines.slice(0, 3), [omittedLines[0], ...omittedLines.slice(3)], []] },
  { notes: notesOf(opened('https://fixture.invalid/', otherRoom)), drains: [unrestricted, drain(Infinity, otherRoom)],
    expected: [[], []] },
  { notes: unicode, drains: [drain(-1), drain(exact - 0.5), drain(NaN), unrestricted],
    expected: [[], [], unicodeLines, []] },
];

// The first rejection must not evaluate the later event's rendering fields.
const unread = { ...closed('unused'), get tabId() { assert.fail('rendered a later event'); } };
fixed.push({ notes: notesOf(shortPair[0][1], unread), drains: [drain(0)], expected: [[]] });

let state = Number(seed) >>> 0;
function pick(n) {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return (state >>> 0) % n;
}
const cases = fixed.concat(Array.from({ length: Number(count) }, (_, i) => {
  const notes = Array.from({ length: 1 + pick(26) }, (_, j) => {
    const project = pick(4) ? room : otherRoom;
    const marker = `${j}-한🙂`;
    const event = [
      () => opened('https://fixture.invalid/' + marker.repeat(1 + pick(85)), project),
      () => closed(marker, project),
      () => download(marker, ['started', 'done', 'failed', 'cancelled', 'limit'][pick(5)], project),
    ][pick(3)]();
    return [pick(7) ? stream : otherStream, event];
  });
  const lang = ['ko', 'en', 'ja', 'zh'][pick(4)];
  const lines = exercise(original, { notes, drains: [drain(Infinity, room, stream, lang)] })[0];
  const headAndEvents = lines.slice(0, 2 + pick(Math.max(1, lines.length - 1)));
  const budget = joined(headAndEvents) + i % 3 - 1;
  return { notes, drains: [drain(budget, room, stream, lang), drain(Infinity, room, stream, lang),
    drain(Infinity, otherRoom, otherStream, lang), drain(Infinity, otherRoom, stream, lang)] };
}));
const expected = cases.map(fixture => exercise(original, fixture));
fixed.forEach((fixture, i) => assert.deepEqual(expected[i], fixture.expected, `fixed case ${i}`));

const pairs = [];
function trace(used, bytes) {
  return projected(used, bytes, (a, b) => {
    pairs.push([a, b]);
    return a + (b + 1);
  });
}
cases.forEach((fixture, i) => assert.deepEqual(exercise(port, fixture, trace), expected[i], `trace ${i}`));

const max = (1n << 64n) - 1n;
const width = [[0n, 0n], [max - 1n, 0n], [0n, max - 1n], [max - 2n, 1n]];
const input = [...pairs, ...width].map(pair => pair.join(' ')).join('\n') + '\n';
for (const [i, runner] of runners.entries()) {
  const outputs = execFileSync(runner, { input, encoding: 'utf8', maxBuffer: 16 * 1024 * 1024 }).trim().split('\n');
  assert.equal(outputs.length, pairs.length + width.length);
  width.forEach(([a, b], j) => assert.equal(BigInt(outputs[pairs.length + j]), a + b + 1n));
  let cursor = 0;
  const call = (a, b) => {
    assert.deepEqual([a, b], pairs[cursor], `scalar arguments ${cursor}`);
    const result = Number(outputs[cursor++]);
    assert.equal(result, a + b + 1, `scalar result ${cursor}`);
    return result;
  };
  cases.forEach((fixture, j) => assert.deepEqual(
    exercise(port, fixture, (a, b) => projected(a, b, call)), expected[j], `drains ${j}`));
  assert.equal(cursor, pairs.length);
  console.log(`${['hand', 'rust', 'llvm'][i]}: ${cases.length} complete drain sequences, ${cursor} projections, ${width.length} native-width cases`);
}

for (const [name, text, witness] of [
  ['missing newline', program.replace('const cost = Buffer.byteLength(text) + 1;', 'const cost = Buffer.byteLength(text);'), 0],
  ['UTF-16 units', program.replace('const cost = Buffer.byteLength(text)', 'const cost = text.length'), 0],
  ['reject exact fit', program.replace('used + cost > maxBytes', 'used + cost >= maxBytes'), 0],
]) {
  assert.notDeepEqual(exercise(compile(text), fixed[witness]), expected[witness], name);
  console.log(`Killed ${name}`);
}
console.log(`Verified full SHA-256 ${sha256} (${mode}); seed ${seed}; ${fixed.length} fixed + ${count} seeded`);
