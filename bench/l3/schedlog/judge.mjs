import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const excerpts = [
  [79, [
    "type LogItem = AutoRunView | AutoGapView;",
    "type LogFilter = 'all' | 'effects';",
    "",
    "/** \ucabd \ub098\ub214\uc774 \ub530\ub85c\uc778 \ud750\ub984 \ud558\ub098(\uc2e4\ud589\u00b7\uacf5\ubc31, \ud6a8\uacfc). */",
    "interface Stream<T> {",
    "  items: T[];",
    "  nextOffset: number | undefined;",
    "  loaded: boolean;",
    "  error: string;",
    "}",
  ]],
  [138, [
    "const keyOf = (item: LogItem): string => item.kind === 'run' ? `run-${item.startedAt}` : `gap-${item.fromAt}`;",
  ]],
  [141, [
    "const timeOfLog = (item: LogItem): string => item.kind === 'run' ? item.endedAt : item.toAt;",
  ]],
  [146, [
    "function mergeFirst<T>(stream: Stream<T>, items: T[], nextOffset: number | undefined, key: (item: T) => string): void {",
    "  const keys = new Set(items.map(key));",
    "  let overlap = -1;",
    "  stream.items.forEach((item, index) => { if (keys.has(key(item))) overlap = index; });",
    "  const older = overlap < 0 ? [] : stream.items.slice(overlap + 1);",
    "  stream.items = [...items, ...older];",
    "  stream.nextOffset = older.length ? stream.nextOffset : nextOffset;",
    "}",
  ]],
  [155, [
    "function mergeMore<T>(stream: Stream<T>, items: T[], nextOffset: number | undefined, key: (item: T) => string): void {",
    "  const keys = new Set(stream.items.map(key));",
    "  stream.items = [...stream.items, ...items.filter(item => !keys.has(key(item)))];",
    "  stream.nextOffset = nextOffset;",
    "}",
  ]],
  [187, [
    "function heldFrom<T>(stream: Stream<T>, time: (item: T) => string): number | undefined {",
    "  const last = stream.items.at(-1);",
    "  return stream.nextOffset === undefined || !last ? undefined : Date.parse(time(last));",
    "}",
  ]],
  [193, [
    "function floorOf(current: LogState): number | undefined {",
    "  const marks = [current.runs.error ? undefined : heldFrom(current.runs, timeOfLog), current.effects.error ? undefined : heldFrom(current.effects, item => item.at)]",
    "    .filter((mark): mark is number => mark !== undefined);",
    "  return marks.length ? Math.max(...marks) : undefined;",
    "}",
  ]],
  [199, [
    "function visibleRows(current: LogState): Row[] {",
    "  const effects = current.effects.items.map((item): Row => ({ source: 'effect', at: Date.parse(item.at), item }));",
    "  if (current.filter === 'effects') return effects;",
    "  const floor = floorOf(current);",
    "  // \uc804\uccb4\uc5d0\uc11c\ub294 \uacb0\uacfc\uac00 \uc815\ud574\uc9c4(done\u00b7failed) \ub85c\uceec \uba85\ub839 \ud6a8\uacfc\ub97c \ube80\ub2e4(\uc2e4\ud589 \uc904\uc774 \ud568\uaed8 \uae30\ub85d\ub41c\ub2e4).",
    "  // unknown(\uc911\ub2e8\u00b7\uc2dc\uac04 \ucd08\uacfc)\uc740 \ub298 \ubcf4\uc778\ub2e4. \uc2dc\uac04 \ucd08\uacfc\ub294 \uc2e4\ud589 \uc904\uacfc \ud6a8\uacfc \ub450 \uc904\ub85c \ubcf4\uc77c \uc218 \uc788\ub2e4.",
    "  return [...current.runs.items.map((item): Row => ({ source: 'run', at: Date.parse(timeOfLog(item)), item })),",
    "    ...effects.filter(row => (row.item as EffectRow).action !== 'local-command' || (row.item as EffectRow).result === 'unknown')]",
    "    .filter(row => floor === undefined || row.at >= floor)",
    "    .sort((a, b) => b.at - a.at);",
    "}",
  ]],
];

const [mode, directory, target, seedArg, countArg] = process.argv.slice(2);
if (mode === 'check') {
  const expected = JSON.parse(readFileSync(join(directory, 'expected.json'), 'utf8'));
  const lines = readFileSync(target, 'utf8').split('\n');
  assert.equal(lines.pop(), '', 'missing final newline');
  assert.equal(lines.length, expected.length, 'answer count');
  let mismatches = 0;
  for (const [i, line] of lines.entries()) {
    const columns = line.split('|');
    assert.equal(columns.length, 2);
    const want = expected[i].join(' ');
    for (const [lane, got] of columns.entries()) {
      if (got !== want) {
        if (mismatches < 8) console.error(`case ${i} lane ${lane}: expected [${want}], got [${got}]`);
        mismatches++;
      }
    }
  }
  console.log(`${lines.length} cases per lane, ${mismatches} differences`);
  process.exitCode = Number(mismatches !== 0);
} else {
  assert.equal(mode, 'prepare');
  const pinned = readFileSync(join(target, 'src/renderer/schedule-local-log.ts'), 'utf8').split('\n');
  for (const [start, lines] of excerpts) {
    for (const [i, line] of lines.entries()) {
      assert.equal(line, pinned[start + i - 1], `pinned source line ${start + i}`);
    }
  }
  const typescript = excerpts.flatMap(([, lines]) => lines).join('\n')
    + '\nexport { keyOf, timeOfLog, mergeFirst, mergeMore, visibleRows };';
  const js = stripTypeScriptTypes(typescript);
  const oracle = await import('data:text/javascript;base64,' + Buffer.from(js).toString('base64'));
  const { inputs, expected } = cases(oracle, Number(seedArg), Number(countArg));
  writeFileSync(join(directory, 'cases.txt'), inputs.join('\n') + '\n');
  writeFileSync(join(directory, 'expected.json'), JSON.stringify(expected));
  console.log(`Verified pinned excerpts at 8bd72631 and prepared ${inputs.length} cases`);
}

function cases(oracle, seed, randomCount) {
  let state = seed >>> 0;
  const pick = n => {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return Math.floor(state / 2 ** 32 * n);
  };
  const inputs = [];
  const expected = [];
  const vec = xs => [xs.length, ...xs];
  const bit = Number;
  const offset = value => [value ?? 0, bit(value !== undefined)];
  const stream = (items, nextOffset, error = false) => ({ items, nextOffset, error: error ? 'error' : '', loaded: true });
  const iso = ms => new Date(ms).toISOString();
  const log = (k, ms) => k % 2 === 0
    ? {kind: 'run', startedAt: 'id-' + k, endedAt: iso(ms)}
    : {kind: 'gap', fromAt: 'id-' + k, toAt: iso(ms)};
  const effect = (id, ms, local, unknown) => ({
    id, at: iso(ms), action: local ? 'local-command' : 'other', result: unknown ? 'unknown' : 'done',
  });
  function joined(rows, key) {
    let length = 0;
    const parts = rows.map(row => Buffer.from(key(row), 'utf8'));
    const ends = parts.map(part => length += part.length);
    return [Buffer.concat(parts).toString('hex') || '-', ...vec(ends)];
  }
  function merge(old, page, oldNext, newNext, key) {
    const a = old.map((row, index) => ({row, index}));
    const b = page.map((row, index) => ({row, index}));
    for (const [kind, call] of [['first', oracle.mergeFirst], ['more', oracle.mergeMore]]) {
      const s = stream(a, oldNext);
      call(s, b, newNext, entry => key(entry.row));
      const prefix = kind === 'first' ? b : a;
      assert(prefix.every((entry, i) => entry === s.items[i]));
      inputs.push([kind, ...joined(old, key), ...joined(page, key),
        ...(kind === 'first' ? offset(oldNext) : []), ...offset(newNext)].join(' '));
      expected.push([...s.items.slice(prefix.length).map(x => x.index), ...offset(s.nextOffset)]);
    }
  }
  function visible(runs, effects, rn, en, re, ee) {
    for (const effectsOnly of [false, true]) {
      const current = { filter: effectsOnly ? 'effects' : 'all',
        runs: stream(runs, rn, re), effects: stream(effects, en, ee) };
      inputs.push(['visible', bit(effectsOnly), bit(rn !== undefined), bit(re),
        ...vec(runs.map(x => Date.parse(oracle.timeOfLog(x)))), bit(en !== undefined), bit(ee),
        ...vec(effects.map(x => Date.parse(x.at))),
        ...effects.map(x => bit(x.action === 'local-command')),
        ...effects.map(x => bit(x.result === 'unknown'))].join(' '));
      expected.push(oracle.visibleRows(current).map(row => row.source === 'run'
        ? runs.indexOf(row.item) : runs.length + effects.indexOf(row.item)));
    }
  }
  const effects = (...ids) => ids.map(id => effect(id, 0, false, false));
  const byId = row => row.id;
  merge([], [], undefined, 0, byId);
  merge([], effects('', '', '\uD55C'), undefined, undefined, byId);
  merge(effects('a'), [], 2, undefined, byId);
  merge(effects('a', 'b'), effects('z', 'z'), 2, 4, byId);
  merge(effects('a', '\uD55C', 'a', 'tail'), effects('a', '\uD55C', 'new', 'new'), 0, undefined, byId);
  merge(effects('a', 'b'), effects('b'), 20, 0, byId);
  merge(effects('hit', ''), effects('hit'), undefined, 17, byId);
  merge(effects('ab', 'c', '\uD83D\uDE00', 'tail'), effects('a', 'bc', '\uD83D\uDE00'), 1, 2, byId);
  merge([log(0, 1), log(1, 2)], [log(0, 9)], 8, 0, oracle.keyOf);
  visible([], [], 0, 0, false, false);
  visible([log(0, -1)], [], undefined, 0, false, false);
  visible([], [effect('x', 0, true, false)], 0, 0, false, false);
  const tiedRuns = [log(0, 10), log(1, 5), log(2, 10), log(3, 5)];
  const tiedEffects = [effect('x', 4, false, false), effect('y', 10, true, false),
    effect('z', 10, true, true), effect('w', 10, false, false), effect('v', 7, false, false)];
  for (const re of [false, true]) {
    for (const ee of [false, true]) visible(tiedRuns, tiedEffects, 0, 1, re, ee);
  }
  visible([log(0, -8640000000000000), log(1, 8640000000000000)],
    [effect('x', -8640000000000000, false, false)], undefined, undefined, false, false);
  for (const n of [31, 32, 33, 63, 64, 65]) {
    const runs = Array.from({length: (n + 1) >> 1}, (_, i) => log(i, (i * 17) % 11));
    const effects = Array.from({length: n >> 1}, (_, i) => effect(String(i), (i * 13) % 11, false, false));
    visible(runs, effects, undefined, undefined, false, false);
  }
  const ids = ['', 'a', 'ab', 'b', 'x', '\uD55C', '\uD83D\uDE00', 'e\u0301', '\u00E9', 'a\0b'];
  const next = () => [undefined, 0, 5, 100][pick(4)];
  const many = create => Array.from({length: pick(19)}, create);
  const randomLogs = () => many(() => log(pick(9), pick(13) - 6));
  const randomEffects = () => many(() => effect(ids[pick(ids.length)], pick(13) - 6, !!pick(2), !!pick(2)));
  for (let i = 0; i < randomCount; i++) {
    if (pick(2)) merge(randomLogs(), randomLogs(), next(), next(), oracle.keyOf);
    else merge(randomEffects(), randomEffects(), next(), next(), byId);
    visible(randomLogs(), randomEffects(), next(), next(), !!pick(2), !!pick(2));
  }
  return { inputs, expected };
}
