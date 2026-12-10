// Oracle: Lair dc75b4738, cut by the ranges run.py asserts by sha256.
// src/backend/requests/common.ts (identifier); src/backend/inputs/common.ts (fits, idSchema, sha256Schema,
// noNulTextSchema); src/backend/replace-limits.ts (REPLACE_FILES, REPLACE_MATCHES, REPLACE_MATCH_TEXT);
// src/backend/inputs/project-files.ts (projectFilesAction, globsOf, budgetOf, PROJECT_FILES_READERS).
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { pathToFileURL } from 'node:url';

// Exact pinned source lines, including comments and TypeScript annotations.
const record = value => value !== null && typeof value === 'object';
const string = value => typeof value === 'string';
const is = (test, value) => test(value);
// Same predicate surface as v.is for the pinned schemas. The optional real
// dependency lane checks this surface against Valibot without loading Lair.
const predicates = {
  is, string: () => string, number: () => value => typeof value === 'number' && !Number.isNaN(value),
  pipe: (...tests) => value => tests.every(test => test(value)),
  object: entries => value => record(value) && Object.entries(entries).every(([k, test]) => test(value[k])),
  optional: test => value => value === undefined || test(value),
  regex: re => value => re.test(value),
  boolean: () => value => typeof value === 'boolean',
  custom: test => test, check: test => test,
  integer: () => Number.isInteger, safeInteger: () => Number.isSafeInteger,
  minLength: min => value => value.length >= min,
  maxLength: max => value => value.length <= max,
  minValue: min => value => value >= min,
  maxValue: max => value => value <= max,
  picklist: choices => value => choices.includes(value),
};

class WireError extends Error {}
function oracle(judged, v) {
  const source = readFileSync(judged, 'utf8').replace(/^export /gm, '');
  return new Function('v', 'WireError', 'wire',
    stripTypeScriptTypes(source) + '\nreturn { projectFilesAction, globsOf, budgetOf, replaceMatchSchema };'
  )(v, WireError, value => value);
}

const kinds = ['list-dir', 'locate', 'read-text', 'write-text', 'search', 'quick-open',
  'create', 'rename', 'trash', 'replace', 'exists', 'scripts'];
const keys = ['include', 'exclude', 'budgetMs', 'restoreOp'];
const sha = 'a1'.repeat(32);
const sample = { line: 1, start: 0, end: 0, text: '' };

function materialize(value) {
  if (Array.isArray(value)) return value.map(materialize);
  if (!record(value)) return value;
  if ('$undefined' in value) return undefined;
  if ('$units' in value) {
    const width = value.char === '😀' ? 2 : 1;
    return value.char.repeat(Math.floor(value.$units / width)) + 'x'.repeat(value.$units % width);
  }
  if ('$holes' in value) return Object.assign(new Array(value.$holes), materialize(value.items ?? {}));
  if ('$array' in value) return Object.assign([], materialize(value.$array));
  if ('$targets' in value) {
    return value.$targets.map(count => ({ path: 'p', version: sha, matches: Array(count).fill(sample) }));
  }
  if ('$repeat' in value) return Array(value.$repeat).fill(materialize(value.item));
  return Object.fromEntries(Object.entries(value).map(([k, item]) => [k, materialize(item)]));
}

const str = value => string(value) ? value : '\0';
const field = value => [string(value), str(value)];
const optional = value => [value !== undefined, ...field(value)];
const integer = value => Number.isSafeInteger(value) ? value : -1;
const budget = value => [Number.isInteger(value), integer(value)];
const match = value => [integer(value?.line), integer(value?.start), integer(value?.end), str(value?.text)];
const mode = value => ['preview', 'apply'].indexOf(value);
const vector = values => [values.length, ...values];
const shaped = target => record(target) && string(target.path) && string(target.version) && Array.isArray(target.matches);

// [count, built, then per target: path, version, size, matches]. count keeps the array's holes; building stops
// before the first item that is not a target, and after the target that passes the total cap.
// Not an array: count 1 with an empty list.
function targetList(targets) {
  if (!Array.isArray(targets)) return [1, 0];
  const built = [];
  if (targets.length <= 2000) {
    let total = 0;
    for (const target of targets) {
      if (!shaped(target)) break;
      total += target.matches.length;
      // Array.map skips holes in matches, but they still count toward the length: a valid empty match stands in.
      const matches = Array.from({ length: target.matches.length },
        (_, i) => match(i in target.matches ? target.matches[i] : sample));
      built.push([target.path, target.version, matches.length, ...matches.flat()]);
      if (total > 20000) break;
    }
  }
  return [targets.length, built.length, ...built.flat()];
}

function fields(op, value) {
  if (op === 'action-ok') return [op, ...field(value[0]), value[1]];
  if (op === 'glob') return [op, ...optional(value)];
  if (op === 'budget') return [op, ...budget(value)];
  if (op === 'match') return [op, ...match(value)];
  if (op === 'short') {
    return [op, value.count, value.targets.length, ...value.targets.flatMap(t =>
      [t.path, t.version, t.matches.length, ...t.matches.flatMap(match)])];
  }
  const kind = kinds.indexOf(value?.kind);
  const folder = field(value?.folder);
  const path = field(value?.path);
  const query = field(value?.query);
  const globs = [...optional(value?.include), ...optional(value?.exclude)];
  const timing = budget(value?.budgetMs);
  let args = [];
  switch (kind) {
    case 0: case 1: case 2: args = [...folder, ...path]; break;
    case 3: args = [...folder, ...path, ...field(value.text), ...field(value.version)]; break;
    case 4: args = [...folder, ...query, ...globs, ...timing]; break;
    case 5: args = [...folder, ...query, ...timing]; break;
    case 6: args = [...folder, ...path, typeof value.dir === 'boolean']; break;
    case 7: args = [...folder, ...field(value.from), ...field(value.to)]; break;
    case 8: args = [...folder, ...path, ...optional(value.restoreOp)]; break;
    case 9: {
      const phase = mode(value.mode);
      args = [...folder, phase, ...query, ...field(value.replacement), ...globs,
        ...(phase === 1 ? targetList(value.targets) : [])];
      break;
    }
    case 10: {
      // count keeps the holes; no list when it is not an array or a present item is not a string.
      const array = Array.isArray(value.paths);
      const count = array ? value.paths.length : 0;
      const present = array && count <= 20 ? value.paths.flatMap(item => [item]) : [];
      const listed = array && present.every(string);
      args = [...folder, listed, count, ...vector(listed ? present : [])];
      break;
    }
    case 11: args = folder; break;
  }
  return [op, ...field(value?.kind), ...args];
}

function expected(ref, v, op, value) {
  switch (op) {
    case 'action-ok': {
      const [name, ok] = value;
      return Number(kinds.includes(name) && ok);
    }
    case 'glob': {
      const result = ref.globsOf({ include: value });
      return result === undefined ? -1 : Number(Object.hasOwn(result, 'include'));
    }
    case 'budget': return Number(Object.hasOwn(ref.budgetOf({ budgetMs: value }), 'budgetMs'));
    case 'match': return Number(v.is(ref.replaceMatchSchema, value));
    case 'short': return -1; // Direct fixtures: a list shorter than its count, or placeholder fields.
    default:
      try {
        const result = ref.projectFilesAction(value);
        return keys.reduce((mask, key, i) => mask + (Object.hasOwn(result, key) ? 2 ** i : 0), 0);
      } catch (error) {
        if (!(error instanceof WireError)) throw error;
        return -1;
      }
  }
}

// Independent expectations for the documented KD rows.
const spec = { 'exists-holes': 0, 'exists-present-undefined': -1, 'match-holes': 0,
  'target-holes': -1, 'array-objects': 0, 'write-nul': 0, 'bad-budget': 0 };

const [judged, fixture, ...outputs] = process.argv.slice(2);
const real = process.env.PROJFILESIN_VALIBOT
  ? await import(pathToFileURL(process.env.PROJFILESIN_VALIBOT)) : null;
const ref = oracle(judged, predicates);
const realRef = real && oracle(judged, real);
const cases = JSON.parse(readFileSync(fixture, 'utf8')).map(([op, value, kd]) => [op, materialize(value), kd]);
if (outputs[0] === '--wire') {
  const encode = value => string(value) ? Buffer.from(value).toString('hex') || '-' : String(Number(value));
  writeFileSync(outputs[1], cases.map(([op, value]) => {
    const [tag, ...args] = fields(op, value);
    return [tag, ...args.map(encode)].join(' ');
  }).join('\n') + '\n');
} else {
  const wants = cases.map(([op, value, kd], i) => {
    const want = expected(ref, predicates, op, value);
    if (realRef) assert.equal(expected(realRef, real, op, value), want, 'Valibot fixture ' + i);
    if (kd) assert.equal(want, spec[kd], kd);
    return want;
  });
  console.log(JSON.stringify(outputs.map(path => {
    const lines = readFileSync(path, 'utf8').trimEnd().split('\n');
    assert.equal(lines.length, cases.length);
    const examples = [];
    let differences = 0;
    lines.forEach((line, i) => {
      const got = JSON.parse(line);
      if (got !== wants[i]) {
        differences++;
        if (examples.length < 8) examples.push({ i, op: cases[i][0], want: wants[i], got });
      }
    });
    return { differences, examples };
  })));
}
