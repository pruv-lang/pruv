import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { homedir } from 'node:os';
import { join } from 'node:path';

const [copy, seed, count] = process.argv.slice(2);
function verified(path, expected) {
  const bytes = copy
    ? readFileSync(join(copy, path))
    : execFileSync('git', ['-C', process.env.LAIR_REPO ?? join(homedir(), 'Projects/lair'),
      'show', `fc7754176:${path}`]);
  if (createHash('sha256').update(bytes).digest('hex') !== expected) {
    throw new Error(`Whole-file hash mismatch: ${path}`);
  }
  return bytes.toString('utf8').split('\n');
}

const logic = verified('src/renderer/auto-compact-settings.ts',
  '1bc64df0796a2df6a6333d06c27733e523afe1a815b3c3d64eb97f82424c3194');
const limits = verified('src/shared/context-limits.ts',
  'aefb1202fcf135151febf78c3cc1d52f7690d346156a8846a4ba16492993c83f');
const source = [
  limits[9],
  ...logic.slice(31, 34),
  ...logic.slice(36, 40),
  ...logic.slice(61, 69),
  ...logic.slice(74, 82),
].join('\n').replaceAll('export ', '');

function compile(text) {
  const factory = new Function('app', stripTypeScriptTypes(text) +
    '\nreturn [globalAutoCompact, inheritedAutoCompact, effectiveAutoCompact];');
  return fixture => {
    const { snapshot, projectId, parentId, session } = fixture;
    const [global, inherited, effective] = factory({ snapshot });
    return [global(snapshot), inherited(projectId, parentId), effective(session)];
  };
}
const oracle = compile(source);
const mutations = [
  ['modern-nullish', 'snapshot.autoCompactTokens !== undefined', 'snapshot.autoCompactTokens != null'],
  ['own-nullish', 'own !== undefined', 'own != null'],
  ['project-zero-inherits', 'if (stored === 0) return null;', ''],
  ['invalid-own-reads-summary', 'own !== undefined',
    "own === null || typeof own === 'number'"],
  ['ignore-legacy-table', 'AUTO_COMPACT_LEGACY.find(([percent]) => percent === snapshot.autoCompact)?.[1] ?? null', 'null'],
];
const mutants = mutations.map(([name, site, replacement]) => {
  if (source.split(site).length !== 2) throw new Error(`Non-unique mutation site: ${name}`);
  return { name, lane: compile(source.replace(site, replacement)), kills: 0, first: null };
});

const binary = Buffer.alloc(8);
function bits(value) {
  binary.writeDoubleBE(Number.isNaN(value) ? NaN : value);
  return binary.toString('hex');
}

function observe(value) {
  if (value === undefined) return [0, bits(0)];
  if (value === null) return [1, bits(0)];
  if (typeof value === 'number') return [2, bits(value)];
  return [3, bits(0)];
}

function read(object, key) {
  return object && typeof object === 'object' ? object[key] : undefined;
}

function project(fixture) {
  const { snapshot, projectId, parentId, session } = fixture;
  const id = read(session, 'id');
  const parent = parentId ? snapshot?.sessions.find(row => row.id === parentId) : undefined;
  const project = projectId ? snapshot?.projects.find(row => row.id === projectId) : undefined;
  const summary = typeof id === 'string' ? snapshot?.sessions.find(row => row.id === id) : undefined;
  return [Number(Boolean(snapshot)), ...observe(snapshot?.autoCompactTokens), ...observe(snapshot?.autoCompact),
    ...observe(read(parent, 'effectiveAutoCompactTokens')), ...observe(read(project, 'autoCompactTokens')),
    ...observe(read(session, 'effectiveAutoCompactTokens')), ...observe(read(summary, 'effectiveAutoCompactTokens'))].join('\t');
}

function format(values) {
  return values.map(value => value === null ? `0:${bits(0)}` : `1:${bits(value)}`).join(' ');
}
const cases = [];
function check(name, fixture, want) {
  const expected = format(oracle(fixture));
  if (want !== undefined && expected !== format(want)) {
    throw new Error(`${name}: expected ${format(want)}, got ${expected}`);
  }
  for (const mutant of mutants) {
    if (format(mutant.lane(fixture)) !== expected) {
      mutant.kills++;
      mutant.first ??= name;
    }
  }
  cases.push({ name, wire: project(fixture), expected });
}

function field(object, key, value) {
  if (value !== undefined) object[key] = value;
  return object;
}

const effective = (id, value) => field(field({}, 'id', id), 'effectiveAutoCompactTokens', value);
const stored = (id, value) => field(field({}, 'id', id), 'autoCompactTokens', value);
function snapshot(modern, legacy, sessions = [], projects = []) {
  return field(field({ sessions, projects }, 'autoCompactTokens', modern), 'autoCompact', legacy);
}

check('legacy-50', { snapshot: snapshot(undefined, 50) }, [150000, 150000, 150000]);
check('legacy-70', { snapshot: snapshot(undefined, 70) }, [250000, 250000, 250000]);
check('unknown-legacy', { snapshot: snapshot(undefined, 60) }, [null, null, null]);
check('absent-snapshot', {}, [null, null, null]);
check('modern-null', { snapshot: snapshot(null, 70) }, [null, null, null]);
check('parent-beats-project-off', {
  snapshot: snapshot(undefined, 70, [effective('parent', 150000)], [stored('project', 0)]),
  parentId: 'parent', projectId: 'project',
}, [250000, 150000, 250000]);
check('project-off', {
  snapshot: snapshot(undefined, 70, [], [stored('project', 0)]), projectId: 'project',
}, [250000, null, 250000]);
check('parent-zero', {
  snapshot: snapshot(undefined, 70, [effective('parent', 0)], [stored('project', 150000)]),
  parentId: 'parent', projectId: 'project',
}, [250000, 0, 250000]);
check('own-null', {
  snapshot: snapshot(undefined, 70, [effective('session', 150000)]), session: effective('session', null),
}, [250000, 250000, null]);
check('own-absent', {
  snapshot: snapshot(undefined, 70, [effective('session', 150000)]), session: effective('session', undefined),
}, [250000, 250000, 150000]);
check('own-string', {
  snapshot: snapshot(undefined, 70, [effective('session', 150000)]), session: effective('session', '200000'),
}, [250000, 250000, 250000]);
check('empty-ids', {
  snapshot: snapshot(undefined, 70, [effective('', 150000)], [stored('', 0)]),
  parentId: '', projectId: '', session: effective('', undefined),
}, [250000, 250000, 150000]);
check('first-match-with-missing-value', {
  snapshot: snapshot(undefined, 70,
    [effective('same', undefined), effective('same', 150000)], [stored('same', undefined), stored('same', 0)]),
  parentId: 'same', projectId: 'same', session: effective('same', undefined),
}, [250000, 250000, 250000]);
check('invalid-id-no-coercion', {
  snapshot: snapshot(undefined, 70, [effective('1', 150000), effective(1, 200000)]),
  session: effective(1, undefined),
}, [250000, 250000, 250000]);
check('own-number-without-snapshot', { snapshot: null, session: effective('session', -0) }, [null, null, -0]);

const modernValues = [undefined, null, 150000, 200000, 250000];
const legacyValues = [undefined, null, 50, 70, 60];
const unknownValues = [undefined, null, 0, -0, 150000, -1, NaN, Infinity, -Infinity, 0.5, '150000', '', true, {}, [150000]];

for (const [m, modern] of modernValues.entries()) {
  for (const [l, legacy] of legacyValues.entries()) {
    for (const [v, value] of unknownValues.entries()) {
      const other = unknownValues[(m + l + v * 3) % unknownValues.length];
      const snap = snapshot(modern, legacy, [effective('parent', value), effective('', other)],
        [stored('project', other), stored('', value)]);
      check(`cross-${m}-${l}-${v}`, {
        snapshot: snap, parentId: 'parent', projectId: 'project', session: effective('', value),
      });
      check(`cross-missing-parent-${m}-${l}-${v}`, {
        snapshot: snap, parentId: '', projectId: 'project', session: effective('', undefined),
      });
    }
  }
}

let state = Number(seed) >>> 0;
function word() {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return state;
}
const pick = list => list[(word() >>> 8) % list.length];
const selectedIds = [undefined, '', 'a', 'b', 'missing'];
function numberOrValue(index) {
  if (index % 7 !== 0) return pick(unknownValues);
  binary.writeUInt32BE(word(), 0);
  binary.writeUInt32BE(word(), 4);
  return binary.readDoubleBE();
}
const fixed = cases.length;
for (let i = 0; i < Number(count); i++) {
  const sessions = [
    effective(pick(['a', 'b', '']), numberOrValue(i)),
    effective(pick(['a', 'b', '']), numberOrValue(i + 1)),
    effective(pick(['a', 'b', '']), numberOrValue(i + 2)),
  ];
  const projects = [
    stored(pick(['a', 'b', '']), numberOrValue(i + 3)),
    stored(pick(['a', 'b', '']), numberOrValue(i + 4)),
  ];
  const snap = snapshot(pick(modernValues), pick(legacyValues), sessions, projects);
  check(`seeded-${i}`, {
    snapshot: i % 13 === 0 ? null : i % 11 === 0 ? undefined : snap,
    parentId: pick(selectedIds), projectId: pick(selectedIds),
    session: i % 8 === 0 ? pick([undefined, null, 'a', 1, true]) :
      effective(pick([...selectedIds, 1, null, {}]), numberOrValue(i + 5)),
  });
}

console.error(`oracle: ${fixed} fixed + ${cases.length - fixed} seeded (seed ${seed}); hashes 2/2`);
for (const { name, kills, first } of mutants) {
  if (!kills) throw new Error(`Surviving mutant: ${name}`);
  console.error(`oracle/${name}: killed (${kills} cases; first ${first})`);
}
process.stdout.write(JSON.stringify(cases));
