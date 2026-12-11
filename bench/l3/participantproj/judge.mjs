import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [mode, directory, seed, count, executable, lane] = process.argv.slice(2);
function source(path, hash) {
  const blob = directory
    ? readFileSync(join(directory, path))
    : execFileSync('git', ['-C', process.env.LAIR_REPO ?? '../lair', 'show', `fc7754176:${path}`]);
  assert.equal(createHash('sha256').update(blob).digest('hex'), hash, path);
  return blob.toString('utf8').split('\n');
}
const projection = source('src/backend/participant-projection.ts',
  '074509daa9e4a1cfef50e46a6fcc019c8fd05047b7c4a85826b83811567dabee');
const common = source('src/backend/requests/common.ts',
  '087ed24574e6e90557854ef9f787ff1b265e870adafcf084cde008727621e888');
source('src/shared/contracts.ts',
  'b67d829ddb756ae1d0b05cae1476e3d5e69544ff4968b2a161d836a138f2388d');

const identifierSource = common[70].replace('export const', 'const');
const projectionSource = projection.slice(5, 11).join('\n').replace('export function', 'function');
const compile = (body, identifier = identifierSource) => new Function(stripTypeScriptTypes(
  `${identifier}\n${body}`,
) + "\nreturn { identifier, participantProjectionOf };")();
const oracle = compile(projectionSource);
const upper = 'ABCDEF01-2345-F789-EBCD-0123456789AB';
const lower = '01234567-89ab-cdef-0123-456789abcdef';
const weirdPerson = '\u00a0 \n\t😀\0';
const cases = [];
const add = (name, value, group = 'fixed') => cases.push({ name, value, group });
add('null-root', null);
add('number-root', 17);
add('bool-root', false);
add('string-root', upper);
add('array-root', [upper, { projectIds: [upper] }]);
add('missing', {});
add('null-fields', { projectIds: null, personId: null, run: null });
add('scalar-fields', { projectIds: upper, personId: 7, run: true });
add('empty-projects', { projectIds: [] });
add('mixed-projects', { projectIds: [null, false, 5, {}, [lower], upper, lower, upper, 'short'] });
add('version-variant', { projectIds: [upper] });
add('duplicate', { projectIds: [upper, lower, upper] });
add('wrong-separators-and-lengths', {
  projectIds: [lower.replace('-', '_'), lower.replace('-', ''), lower + '0', lower + '\n',
    lower.replace('0', 'g'), lower.replace('0', '０'), lower.replace('0', '😀')],
});
add('empty-person', { personId: '' });
add('whitespace-person', { personId: ' \t' });
add('plain-person', { personId: 'คน' });
add('opaque-person', { personId: weirdPerson });
add('run-array', { run: [] });
add('run-object', { run: { id: 'same payload', arbitrary: [null, 3] } });
add('run-scalar-string', { run: 'text' });
add('independent-fields', { projectIds: 4, personId: 'person', run: {} });
add('surrogate-person', { personId: '\ud800', run: [] });
add('surrogate-project', { projectIds: ['\udfff', lower] });

let state = Number(seed) >>> 0;
function pick(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % n;
}
function uuid() {
  return [8, 4, 4, 4, 12].map(length => Array.from({ length }, () => 'abcdef0123456789ABCDEF'[pick(22)]).join('')).join('-');
}
const scalar = [null, false, 11, 'text'];
const noise = [' ', '', weirdPerson, lower, 'é', 'other', '𝄞'];
for (let i = 0; i < Number(count); i++) {
  const group = i % 5;
  const name = `seed-${i}`;
  if (group === 0) {
    add(name, [null, [uuid()], ...scalar][pick(scalar.length + 2)], 'non-record-or-array');
    continue;
  }
  const value = {};
  if (group !== 1 || pick(2) === 0) {
    if (group <= 2 && pick(2) === 0) {
      value.projectIds = scalar[pick(scalar.length)];
    } else {
      const length = group === 4 ? 20 + pick(45) : pick(16);
      const first = uuid();
      value.projectIds = Array.from({ length }, () => {
        const good = uuid();
        return [good, good, first, first, good.slice(1), good.replace('-', '/'), 'x' + good.slice(1),
          null, 0, {}, [], '🎵'][pick(12)];
      });
    }
  }
  switch (pick(group === 4 ? 4 : 5)) {
    case 0: break;
    case 1: value.personId = scalar[pick(3)]; break;
    case 2: value.personId = uuid(); break;
    default: value.personId = noise[pick(group === 4 ? 6 : noise.length)]; break;
  }
  switch (pick(5)) {
    case 0: break;
    case 1: value.run = scalar[pick(scalar.length)]; break;
    case 2: value.run = [null, { text: '\ud800' }]; break;
    default: value.run = { tag: i, other: null }; break;
  }
  add(name, value, ['','sparse-fields','independent-fields','mixed-array','long-array'][group]);
}

for (let i = 0; i < Math.min(96, Number(count)); i++) {
  const surrogate = String.fromCharCode(0xd800 + pick(2048));
  const value = i % 2 ? { personId: surrogate, run: {} } : { projectIds: [uuid(), surrogate] };
  add(`seed-surrogate-${i}`, value, 'unpaired-surrogate');
}

// The observation adapter records kinds and input order; the decision runs in the selected lane.
function kind(value) {
  if (value === undefined) return 0;
  if (value === null) return 1;
  if (typeof value === 'string') return 2;
  if (Array.isArray(value)) return 4;
  if (typeof value === 'object') return 3;
  if (typeof value === 'boolean') return 5;
  if (typeof value === 'number') return 6;
  throw new Error('outside plain wire data');
}
function own(value, key) {
  return value != null && Object.hasOwn(value, key) ? value[key] : undefined;
}
const hex = text => Buffer.from(text, 'utf8').toString('hex');
const unhex = text => Buffer.from(text, 'hex').toString('utf8');
function observe(value, handle) {
  const projectIds = own(value, 'projectIds');
  const person = own(value, 'personId');
  const run = own(value, 'run');
  const elementKinds = Array.isArray(projectIds) ? projectIds.map(kind) : [];
  const candidates = Array.isArray(projectIds)
    ? projectIds.map(item => typeof item === 'string' ? item : upper)
    : [];
  const text = typeof person === 'string' ? person : '';
  const objects = new Map();
  if (kind(run) === 3 || kind(run) === 4) {
    objects.set(handle, run);
  }
  const fields = [kind(value), kind(projectIds), elementKinds.join(''), kind(person), hex(text),
    kind(run), handle, ...candidates.map(hex)];
  return {
    input: fields.join('|'),
    utf8: text.isWellFormed() && candidates.every(s => s.isWellFormed()),
    objects,
  };
}
function reconstruct(serialized, objects) {
  const [person, handle, ...projects] = serialized.split('|');
  const out = { projectIds: projects.map(unhex) };
  if (person !== '-') out.personId = unhex(person);
  if (handle !== '-') {
    assert(objects.has(Number(handle)), 'unknown returned handle');
    out.run = objects.get(Number(handle));
  }
  return out;
}
function compare(result, expected, label) {
  assert.deepEqual(Object.keys(result).sort(), Object.keys(expected).sort(), label);
  assert.deepEqual(result.projectIds, expected.projectIds, label);
  assert.equal(result.personId, expected.personId, label);
  assert.strictEqual(result.run, expected.run, label);
}

if (mode === 'cases') {
  let fixed = 0, seeded = 0, fixedExcluded = 0, seededExcluded = 0;
  const native = [];
  const populations = {};
  for (const [i, item] of cases.entries()) {
    const { name, value, group } = item;
    const before = structuredClone(value);
    const expected = oracle.participantProjectionOf(value);
    assert.deepEqual(value, before, name);
    assert.notStrictEqual(expected.projectIds, own(value, 'projectIds'), name);
    if (Object.hasOwn(expected, 'run')) assert.strictEqual(expected.run, own(value, 'run'), name);
    const handle = i - 15;
    const observation = observe(value, handle);
    if (observation.objects.has(handle)) {
      // A fixture-only decoy has the same contents and a different identity.
      observation.objects.set(handle + 1000000, own(before, 'run'));
    }
    if (group === 'fixed') {
      if (observation.utf8) fixed++; else fixedExcluded++;
    } else {
      const tally = populations[group] ??= { compared: 0, excluded: 0 };
      if (observation.utf8) { seeded++; tally.compared++; } else { seededExcluded++; tally.excluded++; }
    }
    if (observation.utf8) native.push({ ...observation, expected, name, value });
  }
  const output = execFileSync(executable, [lane], {
    input: native.map(({ input }) => input + '\n').join(''), encoding: 'utf8', maxBuffer: 32 * 1024 * 1024,
  }).trimEnd().split('\n');
  assert.equal(output.length, native.length);
  for (const [i, { name, expected, objects, value }] of native.entries()) {
    const actual = reconstruct(output[i], objects);
    assert.notStrictEqual(actual.projectIds, own(value, 'projectIds'), name);
    compare(actual, expected, name);
  }
  console.log(`oracle: ${fixed + fixedExcluded} fixed + ${seeded + seededExcluded} seeded; ${JSON.stringify(populations)}`);
  console.log(`${lane}: ${fixed} fixed + ${seeded} seeded, 0 diffs, ${fixedExcluded} fixed + ${seededExcluded} seeded UTF-16 exclusions`);
} else if (mode === 'mutants') {
  const mutants = [
    ['uuid-version-variant', 'version-variant', identifierSource,
      '{4}-[a-f\\d]{4}-[a-f\\d]{4}-', '{4}-[1-5][a-f\\d]{3}-[89ab][a-f\\d]{3}-'],
    ['deduplication', 'duplicate', projectionSource, 'return { projectIds,', 'return { projectIds: [...new Set(projectIds)],'],
    ['text-trimming', 'whitespace-person', projectionSource, 'personId: raw.personId }', 'personId: raw.personId.trim() }'],
    ['person-uuid-validation', 'plain-person', projectionSource, '&& raw.personId ?', '&& identifier.test(raw.personId) ?'],
    ['run-array-rejection', 'run-array', projectionSource, "typeof raw.run === 'object' ?", "typeof raw.run === 'object' && !Array.isArray(raw.run) ?"],
    ['all-fields-or-nothing', 'independent-fields', projectionSource, '  return { projectIds,',
      '  if (!Array.isArray(raw.projectIds)) return { projectIds: [] };\n  return { projectIds,'],
  ];
  for (const [name, witness, original, from, to] of mutants) {
    assert.equal(original.split(from).length, 2, name);
    const changed = original.replace(from, to);
    const mutant = original === identifierSource ? compile(projectionSource, changed) : compile(changed);
    const { value } = cases.find(item => item.name === witness);
    assert.notDeepEqual(mutant.participantProjectionOf(value), oracle.participantProjectionOf(value), name);
    console.log(`mutant killed: ${name} (${witness})`);
  }
} else if (mode === 'perf') {
  for (const [name, group] of [['guard', 'non-record-or-array'], ['mixed', 'mixed-array'], ['long', 'long-array']]) {
    const rows = cases.filter(item => item.group === group).map(({ value }, i) => observe(value, i))
      .filter(({ utf8 }) => utf8).slice(0, 1024).map(({ input }) => input);
    assert(rows.length > 0, name);
    console.log(JSON.stringify({ name, rows }));
  }
} else {
  throw new Error(`unknown mode ${mode}`);
}
