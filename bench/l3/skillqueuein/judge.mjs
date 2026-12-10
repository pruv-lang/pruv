// LMAP-ABK judge: runs the pinned Lair readers, cut from a copy of Lair dc75b4738 by the line ranges run.py checks
// (`<lair-dir> <ranges.json> <cases.json>`), against a minimal Valibot stand-in. No Lair source line is kept here.
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { resolve, sep } from 'node:path';
import { pathToFileURL } from 'node:url';
import { isDeepStrictEqual } from 'node:util';

const object = value => value !== null && typeof value === 'object';
const string = value => typeof value === 'string';
const boolean = value => typeof value === 'boolean';
const v = {
  object: entries => value => object(value) && Object.entries(entries).every(([key, test]) => test(value[key])),
  string: () => string,
  boolean: () => boolean,
  unknown: () => () => true,
  pipe: (...tests) => value => tests.every(test => test(value)),
  regex: pattern => value => pattern.test(value),
  picklist: choices => value => choices.includes(value),
  optional: test => value => value === undefined || test(value),
  literal: expected => value => value === expected,
  custom: test => test,
  check: test => test,
  minLength: min => value => value.length >= min,
  maxLength: max => value => value.length <= max,
  is: (test, value) => test(value),
};

function oracle(lair, ranges) {
  const source = ranges.flatMap(([path, first, last]) =>
    readFileSync(new URL(path, lair), 'utf8').split(/\r?\n/).slice(first - 1, last)).join('\n')
    .replace(/^import .*$/gm, '')
    .replace(/^type SessionListInputKind = [\s\S]*?;\n/m, '')
    .replace(/^export /gm, '')
    .replace(/const (ENGINE_SKILLS|ENGINE_IDS): readonly \w+\[\]/g, 'const $1')
    .replace(/<Array<'claude' \| 'codex'>>|<number>/g, '')
    .replace(/schema: v\.GenericSchema, value: unknown\): boolean/g, 'schema, value)')
    .replace(/\(value: unknown\): RecordScopeRequest \| undefined/g, '(value)')
    .replace(/\(item: unknown\): item is string/g, '(item)')
    .replace(/ as (?:Record<string, unknown> \| undefined|\{ anchor\?: unknown \}|unknown\[\]|Array<'claude' \| 'codex'>)/g, '')
    .replace(/ as (?:'[^']+'(?: \| '[^']+')?|string\b|number\b|boolean\b|UiLanguage\b|EngineId\b|SkillEngine\b|const\b)/g, '')
    .replace(/ satisfies InputReaders<\w+>/g, '');
  return new Function('v', source +
    '\nreturn { SKILLS_INPUTS, SESSION_LIST_INPUTS, ENGINE_IDS, readRecordScope,' +
    ' skillIdSchema, customSkillIdSchema, customSkillEnginesSchema, snapshotSchema, markSeenSchema };')(v);
}

// Wire encoding of the Rust-shaped inputs: a TextField is [tag, text] (0 absent, 1 string, 2 null, 3 other), a flag is
// 0 absent / 1 true / 2 false / 3 other.
const str = value => string(value) ? value : '';
const text = value => value === undefined ? [0, ''] : string(value) ? [1, value] : value === null ? [2, ''] : [3, ''];
const flag = value => value === undefined ? 0 : value === true ? 1 : value === false ? 2 : 3;
const turns = value => value === undefined ? [0, 0] : Number.isSafeInteger(value) ? [1, value]
  : Number.isInteger(value) ? [1, value > 0 ? Number.MAX_SAFE_INTEGER : -Number.MAX_SAFE_INTEGER] : [2, 0];
const through = value => value === undefined ? [0, '', false]
  : string(value) ? [1, value, Number.isFinite(Date.parse(value))] : [2, '', false];

function engines(value) {
  if (value === undefined) return [0, 0, 0];
  if (!Array.isArray(value)) return [1, 0, 0];
  const present = [];
  value.forEach(engine => present.push(str(engine)));
  return [2, value.length, present.length, ...present];
}

// A target that is not an object travels as four absent fields.
function target(value) {
  const shape = value === undefined ? 0 : object(value) ? 1 : 2;
  const r = shape === 1 ? value : {};
  return [shape, ...text(r.engine), ...text(r.model), ...text(r.effort), ...text(r.account)];
}

function fields(ref, op, value) {
  const r = value ?? {};
  switch (op) {
    case 'skill-id-ok': case 'custom-skill-id-ok': return [str(value)];
    case 'engines-list-ok': return engines(value);
    case 'translate-target-keep': return target(value);
    case 'fingerprint-keep': return text(value);
    case 'turn-limit-ok': return turns(value);
    case 'through-ok': return through(value);
    case 'skills-list': return [object(value), ...text(r.language), ...text(r.projectId), flag(r.refresh)];
    case 'skill-translate-plan': return [str(r.listId), ...text(r.language), flag(r.stop)];
    case 'skill-translate-run': return [object(value), str(r.listId), ...text(r.language), flag(r.stop),
      ...target(r.target), ...text(r.fingerprint)];
    case 'lair-custom-skills-list': return [object(value), ...text(r.projectId), flag(r.includeGlobal)];
    case 'lair-custom-skill-register': return [...text(r.scope), ...text(r.projectId), str(r.sourceFolder), ...engines(r.engines)];
    case 'lair-custom-skill-set-enabled': return [...text(r.projectId), str(r.id), flag(r.enabled)];
    case 'lair-custom-skill-delete': return [...text(r.projectId), str(r.id)];
    case 'skills-off-list': case 'mark-all-seen': return [];
    case 'skills-off-restore': return [str(r.engine), str(r.key)];
    case 'skill-read': return [str(r.listId), str(r.id)];
    case 'skill-set-off': return [str(r.listId), str(r.id), str(r.engine), flag(r.off), ...text(r.language)];
    case 'snapshot': return [object(value), ...text(r.sessionId), ...turns(r.turnLimit),
      ref.readRecordScope(r.recordScope) !== undefined];
    case 'queue-edit': return [str(r.sessionId), str(r.itemId), ...text(r.text)];
    case 'queue-cancel': case 'queue-send': return [str(r.sessionId), str(r.itemId)];
    case 'queue-resume': case 'queue-clear': case 'delete-session': case 'undo-delete-session': return [str(r.sessionId)];
    case 'mark-seen': return [str(r.sessionId), ...through(r.through)];
    case 'end-temporary': return [str(r.sessionId), flag(r.stop)];
    default: throw new Error(op);
  }
}

const ID = 'abcdef00-1234-abcd-5678-0123456789ab';
function expected(ref, op, value) {
  const translate = extra => ref.SKILLS_INPUTS['skill-translate-run']({ listId: 'list', language: 'ko', ...extra });
  switch (op) {
    case 'skill-id-ok': return v.is(ref.skillIdSchema, value);
    case 'custom-skill-id-ok': return v.is(ref.customSkillIdSchema, value);
    case 'engines-list-ok': return v.is(ref.customSkillEnginesSchema, value);
    case 'translate-target-keep': return translate({ target: value }).target !== undefined;
    case 'fingerprint-keep': return translate({ fingerprint: value }).fingerprint !== undefined;
    case 'turn-limit-ok': return v.is(ref.snapshotSchema, { turnLimit: value });
    case 'through-ok': return v.is(ref.markSeenSchema, { sessionId: ID, through: value });
    default: return (ref.SKILLS_INPUTS[op] ?? ref.SESSION_LIST_INPUTS[op])(value);
  }
}

const acceptedFields = {
  'skills-list': ['projectId', 'refresh', 'language'],
  'skill-translate-plan': ['listId', 'language'],
  'lair-custom-skills-list': ['projectId', 'includeGlobal'],
  'lair-custom-skill-set-enabled': ['projectId', 'id', 'enabled'],
  'lair-custom-skill-delete': ['projectId', 'id'],
  'skills-off-list': [],
  'skills-off-restore': ['engine', 'key'],
  'skill-read': ['listId', 'id'],
  'skill-set-off': ['listId', 'id', 'engine', 'off', 'language'],
  'queue-edit': ['sessionId', 'itemId', 'text'],
  'queue-cancel': ['kind', 'sessionId', 'itemId'],
  'queue-send': ['kind', 'sessionId', 'itemId'],
  'queue-resume': ['kind', 'sessionId'],
  'queue-clear': ['kind', 'sessionId'],
  'delete-session': ['sessionId'],
  'undo-delete-session': ['sessionId'],
  'mark-seen': ['sessionId', 'through'],
  'mark-all-seen': [],
};

// Rebuilds the reader's returned object from the decision the runner printed.
function assemble(ref, kind, r, got) {
  if (kind.endsWith('-ok') || kind.endsWith('-keep')) return got;
  if (got === null) return undefined;
  const out = { kind };
  const take = (...keys) => {
    for (const key of keys) if (r[key] !== undefined || key === 'kind') out[key] = r[key];
  };
  if (kind === 'skill-translate-run') {
    take('listId', 'language');
    if (got.stop) out.stop = true;
    if (got.target) {
      out.target = { engine: r.target?.engine, model: r.target?.model };
      for (const key of ['effort', 'account']) if (r.target?.[key] !== undefined) out.target[key] = r.target[key];
    }
    if (got.fingerprint) out.fingerprint = r.fingerprint;
  } else if (kind === 'lair-custom-skill-register') {
    if (got.scope !== 'omitted') out.scope = got.scope;
    if (got.scope !== 'global') take('projectId');
    take('sourceFolder', 'engines');
  } else if (kind === 'snapshot') {
    take('sessionId', 'turnLimit');
    if (got.recordScope) out.recordScope = ref.readRecordScope(r.recordScope);
  } else if (kind === 'end-temporary') {
    take('sessionId');
    if (got.stop) out.stop = true;
  } else {
    take(...acceptedFields[kind]);
    if (got.engine !== undefined) out.engine = got.engine;
  }
  return out;
}

const [lair, rangesPath, fixture, ...outputs] = process.argv.slice(2);
const ref = oracle(pathToFileURL(resolve(lair) + sep), JSON.parse(readFileSync(rangesPath, 'utf8')));
const cases = JSON.parse(readFileSync(fixture, 'utf8'));
for (const [op, r, holes] of cases) {
  if (holes) {
    const array = op === 'engines-list-ok' ? r : r.engines;
    for (const index of holes) delete array[index];
  }
}
if (outputs[0] === '--wire') {
  const encode = value => typeof value === 'string' ? Buffer.from(value).toString('hex') || '-' : String(Number(value));
  writeFileSync(outputs[1], cases.map(([op, value]) => [op, ...fields(ref, op, value).map(encode)].join(' ')).join('\n') + '\n');
} else {
  const wants = cases.map(([op, value]) => expected(ref, op, value));
  console.log(JSON.stringify(outputs.map(path => {
    const lines = readFileSync(path, 'utf8').trimEnd().split('\n');
    assert.equal(lines.length, cases.length);
    const examples = [];
    let differences = 0;
    lines.forEach((line, i) => {
      const [op, value] = cases[i];
      const got = assemble(ref, op, value ?? {}, JSON.parse(line));
      if (!isDeepStrictEqual(got, wants[i])) {
        differences++;
        if (examples.length < 8) examples.push({ i, op, want: wants[i], got });
      }
    });
    return { differences, examples };
  })));
}
