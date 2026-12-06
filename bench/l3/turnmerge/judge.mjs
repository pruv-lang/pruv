import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { parseArgs } from 'node:util';

const { values: args } = parseArgs({ options: {
  'lair-copy': { type: 'string' },
  seed: { type: 'string', default: '1' },
  random: { type: 'string', default: '1000' },
  runner: { type: 'string' },
  'hand-only': { type: 'boolean' },
  json: { type: 'boolean' },
} });
assert(/^-?\d+$/.test(args.seed) && /^\d+$/.test(args.random));
const commit = '8bd72631';
function read(path) {
  const source = args['lair-copy'] ? readFileSync(join(args['lair-copy'], path), 'utf8')
    : execFileSync('git', ['-C', join(homedir(), 'Projects/lair'), 'show', commit + ':' + path],
      { encoding: 'utf8' });
  return source.split(/\r?\n/);
}

function checked(lines, start, end, sha, first) {
  const body = lines.slice(start - 1, end).join('\n');
  assert.equal(lines[start - 1], first, 'first line at ' + start);
  assert.equal(createHash('sha256').update(body).digest('hex'), sha, 'source range ' + start + '-' + end);
  return body;
}

const state = read('src/renderer/state.ts');
const shared = read('src/shared/turn-diff.ts');
const ranges = [
  [1176, 1177, '883fdc7ad9d429b7be7279e2dccf1b79282ffe3f61ef408b6acb0ce26f704e9f',
    '/** 백엔드가 보낸 요청의 지문(요청 객체 → 지문). 이 지문이 있는 요청만 known 에 넣는다(docs/notes/web-bandwidth-2026-10-18.md D3). */'],
  [1180, 1190, 'af7f44dc7230f859b5ef050882baac72d1153a8710ccf898f07b2244227a53e9',
    'function knownTurnsOf(turns: Turn[] | undefined): { known: Record<string, string>; byId: Map<string, Turn> } {'],
  [1193, 1193, '870796ac87cb8acf0170c2574fd061c069409cbb29a8f653746fcd6de5f34751',
    '/** 백엔드가 보낸 위임·압축 기록 원소의 지문(원소 객체 → 지문). 이 지문이 있는 원소만 records 에 넣는다. */'],
  [1197, 1215, '86f93ee0cabf5476981c7d9a36b273997d5ae2add765d2708fa1706eb8a970fe',
    'function knownRecordsOf(session: Session | null | undefined): { known: RecordDiffKnown; byDel: Map<string, Delegation>; byComp: Map<string, Compaction> } {'],
  [1218, 1236, '6dc680fdde6d5584fee721ad9617a878b987ad56e610431e0e59445557a8f69f',
    'function mergeRecordArray<T extends { id: string }>(received: T[] | undefined, order: string[] | undefined, sigs: Record<string, string> | undefined, kept: Map<string, T>): T[] | undefined | null {'],
  [1239, 1244, 'fccf4bb14a8f95dbca1ec208b13fd13e56d09d6ff97e7ddcd19d36a9edf8cffe',
    "function mergeRecordDiff(session: Session, diff: NonNullable<SessionState['recordDiff']>, byDel: Map<string, Delegation>, byComp: Map<string, Compaction>): { delegations?: Delegation[]; compactions?: Compaction[] } | null {"],
  [1247, 1265, '2e1561c15f9721b5726b14d0ec11b731c28c78db4c0d32217db70ebba6039545',
    'function mergeTurnDiff(value: SessionState, byId: Map<string, Turn>): Turn[] | null {'],
];
const [turnMap, knownTurns, recordComment, knownRecords, mergeArray, mergeDiff, mergeTurns] =
  ranges.map(range => checked(state, ...range));
// The requested ranges omit two closing braces and the record WeakMap declaration.
const source = [
  checked(shared, 7, 7, 'c40b3d82da55b235f576d7983c76ed14c39fd14ab2a96cf6a5b3687f80ac3155',
    'export const TURN_DIFF_KNOWN_MAX = 1000;'),
  checked(shared, 17, 17, '52ca339b6f50c441d8bdd57b29437582d542fe363c290014516831a90e648f88',
    'export const RECORD_DIFF_KNOWN_MAX = 5000;'),
  turnMap, knownTurns, '}', recordComment, 'const recordSignatures = new WeakMap<object, string>();',
  knownRecords, mergeArray, mergeDiff, mergeTurns, '}',
  'export { turnSignatures, recordSignatures, knownTurnsOf, knownRecordsOf, mergeRecordArray, mergeRecordDiff, mergeTurnDiff };',
].join('\n');
const oracle = await import('data:text/javascript;base64,' +
  Buffer.from(stripTypeScriptTypes(source)).toString('base64'));

const cases = [];
const items = ids => ids?.map(id => ({ id }));
const byId = (rows, turns) => new Map((turns ? [...rows].reverse() : rows).map(row => [row.id, row]));
const flags = sigs => sigs.every(Boolean) ? '+' + sigs.length : sigs.map(Number).join('');
const parse = word => word === '' ? [] : word.split(',').map(Number);
const columns = (out, n) => {
  const parts = out.split(';').map(parse);
  assert.equal(parts.length, n);
  return parts;
};

cases.push({
  label: 'caps', input: 'K',
  check: out => assert.deepEqual(parse(out), [oracle.TURN_DIFF_KNOWN_MAX, oracle.RECORD_DIFF_KNOWN_MAX]),
});

function known(label, turns, groups, kd = false) {
  const signatures = turns ? oracle.turnSignatures : oracle.recordSignatures;
  function evaluate(rename) {
    const rows = groups.map(group => items(group?.map(([id]) => rename && id === '__proto__' ? '__proto_x' : id)));
    for (const [j, group] of groups.entries()) {
      group?.forEach(([, signed], i) => {
        if (signed) signatures.set(rows[j][i], 'sig-' + i);
      });
    }
    const result = turns ? oracle.knownTurnsOf(rows[0])
      : oracle.knownRecordsOf({ delegations: rows[0], compactions: rows[1] });
    return { rows, tables: turns ? [result.known] : [result.known.delegations, result.known.compactions],
      maps: turns ? [result.byId] : [result.byDel, result.byComp] };
  }
  const ts = evaluate(false);
  const spec = kd ? evaluate(true) : ts;
  if (kd) {
    for (let j = 0; j < groups.length; j++) {
      assert(!Object.hasOwn(ts.tables[j], '__proto__'));
      assert(Object.hasOwn(spec.tables[j], '__proto_x'));
      assert(ts.maps[j].has('__proto__'));
      const { __proto_x: signature, ...rest } = spec.tables[j];
      assert.equal(typeof signature, 'string');
      assert.deepEqual(rest, ts.tables[j]); // Renaming preserves the cap and all other writes.
    }
  }
  cases.push({
    label, input: [turns ? 'T' : 'R', ...groups.map(group => flags(group?.map(row => row[1]) ?? []))].join(' '),
    check(out) {
      for (const [j, positions] of columns(out, groups.length).entries()) {
        const rows = ts.rows[j] ?? [];
        const known = Object.create(null);
        let previous = turns ? rows.length : -1;
        const cap = turns ? oracle.TURN_DIFF_KNOWN_MAX : oracle.RECORD_DIFF_KNOWN_MAX;
        assert.equal(positions.length, Math.min(cap, rows.filter(row => signatures.has(row)).length));
        for (const index of positions) {
          assert(Number.isInteger(index) && index >= 0 && index < rows.length);
          assert(turns ? index < previous : index > previous);
          const row = rows[index];
          assert(signatures.has(row));
          known[row.id] = signatures.get(row);
          previous = index;
        }
        const expected = Object.fromEntries(Object.entries(spec.tables[j]).map(([id, sig]) =>
          [kd && id === '__proto_x' ? '__proto__' : id, sig]));
        assert.deepEqual({ ...known }, expected);
        assert.deepEqual([...byId(rows, turns)], [...ts.maps[j]]);
      }
    },
  });
}

function wireIds(ids = []) {
  return [ids.length, ...ids.map(id => Buffer.from(id).toString('hex') || '-')];
}

function mergeInput(received, order, kept, sigs) {
  const fresh = items(received);
  const old = items(kept);
  return {
    fresh, old, order, sigs,
    wire: [Number(Array.isArray(order)), ...wireIds(received), ...wireIds(Array.isArray(order) ? order : []), ...wireIds(kept)],
  };
}

function codeOf(item, { fresh, old }) {
  const receivedIndex = fresh?.indexOf(item) ?? -1;
  if (receivedIndex >= 0) return receivedIndex;
  const oldIndex = old.indexOf(item);
  assert(oldIndex >= 0);
  return -1 - oldIndex;
}

function observe(fresh, sigs) {
  return (fresh ?? []).map(item => sigs.get(item));
}

function mergeOracle(input, call, sigs) {
  const result = call(input.order);
  const recorded = observe(input.fresh, sigs);
  if (result === undefined) return { result, plan: [0], recorded };
  if (result) return { result, plan: [1, ...result.map(item => codeOf(item, input))], recorded };

  // Find the successful prefix by calling Lair again with shorter orders.
  // Read the WeakMap above, before the extra calls.
  if (Array.isArray(input.order)) {
    for (let n = input.order.length - 1; n >= 0; n--) {
      const prefix = call(input.order.slice(0, n));
      if (prefix) return { result, plan: [2, ...prefix.map(item => codeOf(item, input))], recorded };
    }
  }
  return { result, plan: [2], recorded };
}

function replay(input, plan, sigs) {
  const [status, ...codes] = plan;
  const result = codes.map(code => {
    const item = code >= 0 ? input.fresh?.[code] : input.old[-1 - code];
    assert(item);
    const sig = input.sigs?.[item.id];
    if (code >= 0 && typeof sig === 'string') sigs.set(item, sig);
    return item;
  });
  return status === 0 ? undefined : status === 2 ? null : result;
}

function checkPlan(input, plan, expected, sigs) {
  assert.deepEqual(plan, expected.plan);
  const result = replay(input, plan, sigs);
  assert.deepEqual(result, expected.result);
  assert.deepEqual(observe(input.fresh, sigs), expected.recorded);
  return result;
}

function mergeCase(label, kind, inputs, hasSession = true) {
  const [del, comp] = inputs;
  const turns = kind === 'M';
  const sigs = turns ? oracle.turnSignatures : oracle.recordSignatures;
  const kept = inputs.map(input => byId(input.old, turns));
  const expected = inputs.map((input, i) => mergeOracle(input, order => turns
    ? oracle.mergeTurnDiff({ session: hasSession ? { turns: input.fresh } : null,
      turnOrder: order, turnSigs: input.sigs }, kept[i])
    : oracle.mergeRecordArray(input.fresh, order, input.sigs, kept[i]), sigs));

  let combined, recorded, mask;
  if (kind === 'D') {
    inputs.forEach(input => input.fresh?.forEach(item => sigs.delete(item)));
    combined = oracle.mergeRecordDiff({ delegations: del.fresh, compactions: comp.fresh }, {
      delegationOrder: del.order, compactionOrder: comp.order,
      delegationSigs: del.sigs, compactionSigs: comp.sigs,
    }, ...kept);
    recorded = inputs.map(input => observe(input.fresh, sigs));
    mask = combined === null ? -1 : Number(Object.hasOwn(combined, 'delegations')) +
      2 * Number(Object.hasOwn(combined, 'compactions'));
    assert.deepEqual(recorded, expected.map(part => part.recorded));
  }
  function check(out) {
    const plans = columns(out, kind === 'D' ? 3 : 1);
    const hostSigs = new WeakMap();
    const arrays = inputs.map((input, i) => checkPlan(input, plans[i], expected[i], hostSigs));
    if (kind === 'D') {
      assert.deepEqual(plans[2], [mask]);
      const hostResult = mask === -1 ? null : Object.fromEntries(
        ['delegations', 'compactions'].flatMap((key, i) =>
          mask & (1 << i) ? [[key, arrays[i]]] : []));
      assert.deepEqual(hostResult, combined);
      assert.deepEqual(inputs.map(input => observe(input.fresh, hostSigs)), recorded);
    }
  }
  const session = turns ? [Number(hasSession)] : [];
  cases.push({ label, input: [kind, ...session, ...inputs.flatMap(input => input.wire)].join(' '), check });
  // Standalone judge also exercises decoding, host replay and oracle signatures.
  check([...expected.map(part => part.plan), ...(kind === 'D' ? [[mask]] : [])].join(';'));
}

known('absent turns', true, [undefined]);
known('empty turns', true, [[]]);
known('empty records', false, [[], []]);
known('absent records', false, [undefined, undefined]);
function atCap(cap, size, turns, kd = false) {
  const rows = Array.from({ length: size }, (_, i) => ['id-' + i, true]);
  if (size > cap) {
    rows[turns ? 0 : cap][0] = rows[turns ? 1 : cap - 1][0];
  }
  if (kd) rows[turns ? size - 1 : 0][0] = '__proto__';
  return rows;
}
for (const n of [999, 1000, 1001]) {
  known('turns ' + n, true, [atCap(1000, n, true)]);
}
for (const n of [4999, 5000, 5001]) {
  known('records ' + n, false, [atCap(5000, n, false), atCap(5000, n, false).reverse()]);
}
known('KD-1 turns', true, [atCap(1000, 1001, true, true)], true);
known('KD-1 records', false, [atCap(5000, 5001, false, true), [['__proto__', true]]], true);

const fresh = ['d', 'd', '', '한', 'é', 'e\u0301', '__proto__', 'ignored'];
const kept = ['k', 'k', 'd', '__proto__'];
const sigs = Object.fromEntries([['d', 'sig'], ['', ''], ['한', 1], ['é', null],
  ['e\u0301', {}], ['__proto__', 'proto'], ['ignored', 'never']]);
const mixedOrder = ['d', 'k', '', 'd', '한', 'é', 'e\u0301', '__proto__'];
for (const kind of ['M', 'A']) {
  mergeCase(kind + ' empty order', kind, [mergeInput(kind === 'A' ? undefined : [], [], [])]);
  mergeCase(kind + ' absent order', kind, [mergeInput(fresh, undefined, kept, sigs)]);
  mergeCase(kind + ' non-array order', kind, [mergeInput(fresh, 'd', kept, sigs)]);
  mergeCase(kind + ' duplicates and signatures', kind, [mergeInput(fresh, mixedOrder, kept, sigs)]);
  for (const at of [0, 2, mixedOrder.length]) {
    const order = mixedOrder.slice();
    order.splice(at, 0, 'missing');
    mergeCase(kind + ' missing at ' + at, kind, [mergeInput(fresh, order, kept, sigs)]);
  }
}
mergeCase('no session', 'M', [mergeInput(fresh, mixedOrder, kept, sigs)], false);
const statuses = [undefined, mixedOrder, ['d', 'missing', '']];
for (const [d, dOrder] of statuses.entries()) {
  for (const [c, cOrder] of statuses.entries()) {
    mergeCase('record statuses ' + d + '/' + c, 'D',
      [mergeInput(fresh, dOrder, kept, sigs), mergeInput(fresh, cOrder, kept, sigs)]);
  }
}
mergeCase('record diff with empty arrays present', 'D',
  [mergeInput(undefined, [], []), mergeInput(undefined, [], [])]);

let rng = Number(BigInt.asUintN(32, BigInt(args.seed)));
function pick(n) {
  rng = (Math.imul(rng, 1664525) + 1013904223) >>> 0;
  return (rng >>> 8) % n;
}
const keys = ['', 'a', 'b', '한', '😀', 'a b', '\0', 'é', 'e\u0301'];
function randomIds() {
  return Array.from({ length: pick(16) }, () => keys[pick(keys.length)]);
}
function randomMerge(kind) {
  const received = kind !== 'M' && !pick(5) ? undefined : randomIds();
  const old = randomIds();
  const order = pick(5) ? randomIds() : undefined;
  const randomSigs = pick(5) ? Object.fromEntries(keys.map(id => [id, [undefined, 3, null, '', id][pick(5)]])) : undefined;
  return mergeInput(received, order, old, randomSigs);
}
for (let i = 0; i < Number(args.random); i++) {
  const kind = ['T', 'R', 'A', 'D', 'M'][pick(5)];
  const label = 'random ' + i + ' ' + kind;
  if (kind === 'T' || kind === 'R') {
    const group = () => randomIds().map(id => [id, Boolean(pick(3))]);
    known(label, kind === 'T', kind === 'T' ? [group()] : [group(), group()]);
  } else {
    const inputs = kind === 'D' ? [randomMerge(kind), randomMerge(kind)] : [randomMerge(kind)];
    mergeCase(label, kind, inputs, kind !== 'M' || Boolean(pick(5)));
  }
}

const lanes = args['hand-only'] ? ['hand'] : ['hand', 'Pruv'];
const differences = Object.fromEntries(lanes.map(lane => [lane, 0]));
if (args.runner) {
  const output = execFileSync(args.runner, ['cases'], {
    input: cases.map(c => c.input).join('\n') + '\n', encoding: 'utf8', timeout: 120_000,
    maxBuffer: 16 * 1024 * 1024,
  });
  assert(output.endsWith('\n'));
  const rows = output.slice(0, -1).split('\n');
  assert.equal(rows.length, cases.length);
  for (const [i, row] of rows.entries()) {
    const answers = row.split('|');
    assert.equal(answers.length, lanes.length);
    for (const [j, lane] of lanes.entries()) {
      try {
        cases[i].check(answers[j]);
      } catch (error) {
        if (++differences[lane] <= 3) {
          console.error(lane + ' / ' + cases[i].label + ' / ' + error.message.slice(0, 500));
        }
      }
    }
  }
}

if (args.json) {
  console.log(JSON.stringify({ cases: cases.length, differences }));
  process.exitCode = Number(Object.values(differences).some(Boolean));
} else if (args.runner) {
  for (const lane of lanes) {
    console.log(lane + ': ' + cases.length + ' cases, ' + differences[lane] + ' differences');
  }
  process.exitCode = Number(Object.values(differences).some(Boolean));
} else {
  console.log('Lair ' + commit + ': checked source ranges and prepared ' + cases.length + ' cases (seed ' + args.seed + ')');
}
