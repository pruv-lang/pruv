import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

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
    for (const [lane, got] of columns.entries()) {
      if (got !== expected[i]) {
        if (mismatches < 8) console.error(`case ${i} lane ${lane}: expected [${expected[i]}], got [${got}]`);
        mismatches++;
      }
    }
  }
  console.log(`${lines.length} cases per lane, ${mismatches} differences`);
  process.exitCode = Number(mismatches !== 0);
} else {
  assert.equal(mode, 'prepare');
  const pinned = readFileSync(join(target, 'src/renderer/schedule-local-log.ts'), 'utf8').split('\n');
  // first line, last line, sha256 prefix of the joined range at the pinned commit
  const ranges = [[79, 88, 'a4ccadaa47ba11bc'], [122, 160, 'bc1b5167c3974408'], [186, 227, 'f097356be401e402']];
  const typescript = ranges.map(([first, last, digest]) => {
    const part = pinned.slice(first - 1, last);
    assert.equal(part.length, last - first + 1, `pinned range ${first}-${last} length`);
    const text = part.join('\n');
    assert.equal(createHash('sha256').update(text).digest('hex').slice(0, 16), digest, `pinned range ${first}-${last}`);
    return text;
  }).join('\n') + '\nexport { keyOf, effectKeyOf, timeOfLog, mergeFirst, mergeMore, visibleRows, labelOf };';
  const js = stripTypeScriptTypes(typescript);
  const oracle = await import('data:text/javascript;base64,' + Buffer.from(js).toString('base64'));
  const { inputs, expected, fixed, groups } = cases(oracle, Number(seedArg), Number(countArg));
  writeFileSync(join(directory, 'cases.txt'), inputs.join('\n') + '\n');
  writeFileSync(join(directory, 'expected.json'), JSON.stringify(expected));
  console.log(`Verified pinned ranges at dc75b4738 and prepared ${inputs.length} cases (${fixed} fixed); `
    + `group sizes ${JSON.stringify(groups)}`);
}

function cases(oracle, seed, randomCount) {
  let state = seed >>> 0;
  const pick = n => {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return Math.floor(state / 2 ** 32 * n);
  };
  const any = xs => xs[pick(xs.length)];
  const inputs = [];
  const expected = [];
  const groups = {};
  const bit = Number;
  const hex = text => {
    assert(text.isWellFormed(), 'ill-formed text is outside the input domain');
    return Buffer.from(text, 'utf8').toString('hex') || '-';
  };
  const offset = value => value ?? 'x';
  const stream = (items, nextOffset, error = false) => ({ items, nextOffset, error: error ? 'error' : '', loaded: true });
  const iso = ms => new Date(ms).toISOString();
  const log = (k, ms) => k % 2 === 0
    ? { kind: 'run', startedAt: 'id-' + k, endedAt: iso(ms) }
    : { kind: 'gap', fromAt: 'id-' + k, toAt: iso(ms) };
  // `detail` is left out of the record when undefined, as an absent field.
  const effect = (id, ms, action = 'other', result = 'done', detail = undefined) =>
    ({ id, at: iso(ms), action, result, ...(detail === undefined ? {} : { detail }) });
  function merge(old, page, oldNext, newNext, key) {
    const a = old.map((row, index) => ({ row, index }));
    const b = page.map((row, index) => ({ row, index }));
    const keys = rows => [rows.length, ...rows.map(row => hex(key(row)))];

    const first = stream(a, oldNext);
    oracle.mergeFirst(first, b, newNext, entry => key(entry.row));
    assert(b.every((entry, i) => entry === first.items[i]));
    const older = first.items.slice(b.length);
    assert(older.every((entry, i) => entry === a[a.length - older.length + i]));
    inputs.push(['first', ...keys(old), ...keys(page), offset(oldNext), offset(newNext)].join(' '));
    expected.push(`${a.length - older.length} ${offset(first.nextOffset)}`);

    const more = stream(a, oldNext);
    oracle.mergeMore(more, b, newNext, entry => key(entry.row));
    assert(a.every((entry, i) => entry === more.items[i]));
    assert.equal(more.nextOffset, newNext);
    inputs.push(['more', ...keys(old), ...keys(page)].join(' '));
    expected.push(more.items.slice(a.length).map(x => x.index).join(' '));
  }
  function visible(runs, effects, rn, en, re = false, ee = false) {
    for (const effectsOnly of [false, true]) {
      const current = { filter: effectsOnly ? 'effects' : 'all', runs: stream(runs, rn, re), effects: stream(effects, en, ee) };
      const outcome = { done: 0, failed: 1, unknown: 2 };
      inputs.push(['visible', bit(effectsOnly), bit(rn !== undefined), bit(re),
        runs.length, ...runs.map(x => Date.parse(oracle.timeOfLog(x))), bit(en !== undefined), bit(ee),
        effects.length, ...effects.flatMap(x => [Date.parse(x.at), hex(x.action), hex(oracle.labelOf(x)), outcome[x.result]]),
      ].join(' '));
      const index = (list, item) => {
        const at = list.indexOf(item);
        assert(at >= 0);
        return at;
      };
      expected.push(oracle.visibleRows(current).flatMap(row => {
        if (row.source === 'run') return [`r${index(runs, row.item)}a`];
        if (!row.group) return [`e${index(effects, row.item)}a`];
        assert.equal(row.group[0], row.item);
        groups[row.group.length] = (groups[row.group.length] ?? 0) + 1;
        return [`e${index(effects, row.item)}l${row.group.length}`,
          ...row.group.slice(1).map(item => `e${index(effects, item)}m`)];
      }).join(' '));
    }
  }

  // Hand-written boundaries.
  const byId = oracle.effectKeyOf;
  const ids = (...list) => list.map(id => effect(id, 0));
  merge([], [], undefined, 0, byId);
  merge([], ids('', '', '한'), undefined, undefined, byId);
  merge(ids('a'), [], 2, undefined, byId);
  merge(ids('a', 'b'), ids('z', 'z'), 2, 4, byId);
  merge(ids('a', '한', 'a', 'tail'), ids('a', '한', 'new', 'new'), 0, undefined, byId);
  merge(ids('a', 'b'), ids('b'), 20, 0, byId);
  merge(ids('hit', ''), ids('hit'), undefined, 17, byId);
  merge(ids('ab', 'c', '😀', 'tail'), ids('a', 'bc', '😀'), 1, 2, byId);
  merge([log(0, 1), log(1, 2)], [log(0, 9)], 8, 0, oracle.keyOf);
  visible([], [], 0, 0);
  visible([log(0, -1)], [], undefined, 0);
  visible([], [effect('x', 0, 'local-command')], 0, 0);
  const tiedRuns = [log(0, 10), log(1, 5), log(2, 10), log(3, 5)];
  const tiedEffects = [effect('x', 4), effect('y', 10, 'local-command'), effect('z', 10, 'local-command', 'unknown'),
    effect('w', 10), effect('v', 7)];
  for (const re of [false, true]) {
    for (const ee of [false, true]) visible(tiedRuns, tiedEffects, 0, 1, re, ee);
  }
  visible([log(0, -8640000000000000), log(1, 8640000000000000)], [effect('x', -8640000000000000)], undefined, undefined);
  for (const n of [31, 32, 33, 63, 64, 65]) {
    const runs = Array.from({ length: (n + 1) >> 1 }, (_, i) => log(i, (i * 17) % 11));
    const list = Array.from({ length: n >> 1 }, (_, i) => effect(String(i), (i * 13) % 11));
    visible(runs, list, undefined, undefined);
  }
  // Control characters and other rarely generated text in keys, actions and labels (GAPS LMAPWXWY-T1).
  const odd = [...Array.from({ length: 32 }, (_, i) => String.fromCharCode(i)), '"', '\\', ' ', ' ', '﻿'];
  for (const c of odd) {
    merge(ids('a' + c, c, 'tail'), ids(c, c + 'a', 'a'), 1, 2, byId);
    const click = (at, action, label) => effect('i' + at, at, action, 'done', { label });
    visible([], [click(9, 'task-click', c), click(8, 'task-click', c), click(7, 'task-click', c + c),
      click(6, 'task-click', ''), click(5, 'task-click' + c, c), click(4, c + 'task-click', c), click(3, c, c),
      click(2, c, c), click(1, 'local-command' + c, c), click(0, 'local-command' + c, c)], undefined, undefined);
  }
  merge([], ids('a'), 3, 4, byId);
  merge(ids('a'), [], 3, 4, byId);
  visible([log(0, 3), log(1, 1)], [], 0, 0);
  visible([], [effect('one', 2, 'task-fill')], undefined, undefined);
  const same = (at, action = 'task-click', result = 'done', detail = { label: 'Save' }) => effect('s' + at, at, action, result, detail);
  for (const action of ['task-click', 'local-command', '']) {
    for (const result of ['done', 'failed', 'unknown']) {
      visible([], Array.from({ length: 6 }, (_, i) => same(6 - i, action, result)), undefined, undefined);
    }
  }
  visible([log(0, 4)], [same(6), same(5), same(3), same(2)], undefined, undefined);
  visible([], [same(6), same(5, 'task-click', 'failed'), same(4, 'task-click', 'failed'), same(3, 'task-fill', 'failed'),
    same(2, 'task-fill', 'failed', { label: 'Save ' }), same(1, 'task-fill', 'failed', { label: 'Save ' })], undefined, undefined);
  visible([], [same(6, 'a', 'done', { label: 3 }), same(5, 'a', 'done', null), same(4, 'a', 'done', undefined),
    same(3, 'a', 'done', { label: '' }), same(2, 'a', 'done', {}), same(1, 'a', 'done', 'text'),
    same(0, 'a', 'done', { label: 'x' })], undefined, undefined);
  // A settled local command between two equal effects is dropped from all rows, so they group there only.
  visible([], [same(3), same(2, 'local-command'), same(1)], undefined, undefined);
  const fixed = inputs.length;

  const keyPool = ['', 'a', 'ab', 'b', 'x', '한', '😀', 'é', 'é', 'a\0b'];
  const next = () => any([undefined, 0, 5, 100]);
  const many = create => Array.from({ length: pick(19) }, create);
  const randomLogs = () => many(() => log(pick(9), pick(13) - 6));
  const actions = ['local-command', 'task-click', 'task-fill', 'schedule-save', 'mystery'];
  const details = [{ label: '' }, { label: 'Save' }, { label: 'Save ' }, { label: '\u0001' }, { label: 'a\nb' },
    { label: 3 }, null, undefined];
  // Effects come in streaks of one template so that groups are common.
  const randomEffects = () => {
    const list = [];
    const length = pick(19);
    const times = Array.from({ length }, () => pick(13) - 6).sort((a, b) => b - a);
    let template = null;
    while (list.length < length) {
      if (!template || pick(10) < 3) {
        template = [pick(3) ? any(actions.slice(0, 3)) : any(actions), pick(4) ? 'done' : any(['failed', 'unknown']),
          pick(3) ? details[1] : any(details)];
      }
      const at = pick(8) ? times[list.length] : pick(13) - 6;
      list.push(effect(any(keyPool), at, template[0], pick(12) ? template[1] : any(['done', 'failed', 'unknown']),
        pick(12) ? template[2] : any(details)));
    }
    return list;
  };
  for (let i = 0; i < randomCount; i++) {
    if (pick(2)) merge(randomLogs(), randomLogs(), next(), next(), oracle.keyOf);
    else merge(randomEffects(), randomEffects(), next(), next(), byId);
    visible(pick(3) ? randomLogs() : [], randomEffects(), next(), next(), !!pick(2), !!pick(2));
  }
  return { inputs, expected, fixed, groups };
}
