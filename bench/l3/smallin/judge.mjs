import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

// The oracle: the exact Lair dc75b4738 lines (run.py RANGES) of SESSION_PARENT_INPUTS, COMMAND_ALLOWS_INPUTS,
// ATTACHMENT_CLIP_INPUTS, CLI_INPUTS, SETTINGS_COMPARE_INPUTS, BUDGET_INPUTS and SESSION_APPROVAL_INPUTS with
// identifier, fits, idSchema, sessionSchema, approvalModeSchema, CLI_LIST_MAX_LIMIT, BUDGET_SIZES, BudgetSize and
// ApprovalMode, types erased and run against a Valibot stand-in (SMALLIN_VALIBOT=<path> also checks the real one).
// src/backend/inputs/{session-parent,command-allows,attachment-clips,cli,settings-compare,budget,session-approval}.ts
// src/backend/inputs/common.ts src/backend/requests/common.ts src/shared/cli-door.ts
// src/shared/schedule-lists.ts src/shared/request-budget.ts src/shared/core-types.ts
const object = value => value !== null && typeof value === 'object';

function valibotStandIn() {
  let issue;
  const fail = (path, rule) => {
    issue = { path, rule };
    return false;
  };
  const check = (rule, accepts) => (value, path) => accepts(value) || fail(path, rule);
  const v = {
    is: (schema, value) => schema(value, []),
    object: entries => (value, path) => {
      if (!object(value)) return fail(path, 'object');
      return Object.entries(entries).every(([key, schema]) => {
        const field = [...path, key];
        return !(key in value) && !schema.optional
          ? fail(field, 'missing')
          : schema(value[key], field);
      });
    },
    array: schema => (value, path) => {
      if (!Array.isArray(value)) return fail(path, 'array');
      for (let i = 0; i < value.length; i++) {
        if (!schema(value[i], [...path, i])) return false;
      }
      return true;
    },
    pipe: (...schemas) => (value, path) => schemas.every(schema => schema(value, path)),
    optional: schema => Object.assign((value, path) => value === undefined || schema(value, path),
                                      { optional: true }),
    nullable: schema => (value, path) => value === null || schema(value, path),
    string: () => check('string', value => typeof value === 'string'),
    boolean: () => check('boolean', value => typeof value === 'boolean'),
    number: () => check('number', value => typeof value === 'number' && !Number.isNaN(value)),
    integer: () => check('integer', Number.isInteger),
    regex: regex => check('regex', value => regex.test(value)),
    minValue: min => check('min', value => value >= min),
    maxValue: max => check('max', value => value <= max),
    maxLength: max => check('length', value => value.length <= max),
    literal: literal => check('literal', value => value === literal),
    picklist: values => check('picklist', value => values.includes(value)),
    custom: test => check('custom', test),
  };
  return { v, issue: () => issue };
}

const exportsByFile = [
  'SESSION_PARENT_INPUTS', 'COMMAND_ALLOWS_INPUTS', 'ATTACHMENT_CLIP_INPUTS',
  'CLI_INPUTS', 'SETTINGS_COMPARE_INPUTS', 'BUDGET_INPUTS', 'SESSION_APPROVAL_INPUTS',
];

function loadReaders(tree, v) {
  // run.py checks the sha256 of every range before this file cuts it.
  const ranges = JSON.parse(process.env.SMALLIN_RANGES);
  assert.equal(ranges.reduce((n, [, first, last]) => n + last - first + 1, 0), 97);
  const snippets = new Map();
  for (const [path, first, last] of ranges) {
    const actual = readFileSync(join(tree, path), 'utf8').split(/\r?\n/);
    const code = actual.slice(first - 1, last).join('\n');
    snippets.set(path, snippets.has(path) ? `${snippets.get(path)}\n${code}` : code);
  }
  const eraseTypes = code => code
    .replace(/^export /gm, '')
    .replace(/ as const/g, '')
    .replace(/<SettingsValue>|<number>/g, '')
    .replace(/: v\.GenericSchema|: unknown|\): boolean/g, match => match.startsWith(')') ? ')' : '')
    .replace(/: InputReaders<SettingsRequest\['kind'\]>/g, '')
    .replace(/ satisfies InputReaders<[^\n]+>/g, '')
    .replace(/ as \{ key: string; value: SettingsValue \}\[\]/g, '')
    .replace(/ as 'extend' \| 'end'| as ApprovalMode \| null| as (string|number|boolean|BudgetSize)/g, '');
  const shared = [
    'src/backend/requests/common.ts', 'src/backend/inputs/common.ts',
    'src/shared/cli-door.ts', 'src/shared/schedule-lists.ts',
  ].map(path => eraseTypes(snippets.get(path))).join('\n');
  return Object.assign({}, ...exportsByFile.map((binding, index) => {
    const module = eraseTypes(snippets.get(ranges[index][0]));
    return new Function('v', `${shared}\n${module}\nreturn ${binding};`)(v);
  }));
}

const groups = [
  ['session-set-parent', 'session-detach-parent', 'session-children', 'report-to-parent', 'local-handoff-draft'],
  ['command-allows-list', 'command-allow-remove'],
  ['attachment-clip-remove', 'attachment-scene-set'],
  ['cli-overview'],
  ['settings-read', 'settings-write'],
  ['budget-decide'],
  ['set-session-approval'],
];

function rejectCode(op, { path, rule }) {
  if (path.length === 0) return 2;
  switch (path[0]) {
    case 'sessionId': return 3;
    case 'parentSessionId': case 'offset': case 'allowId':
    case 'clipId': case 'budgetId': case 'approval':
      return path[0] === 'allowId' ? 5 : 4;
    case 'turnId': case 'attachmentId': case 'choice': return 5;
    case 'included': case 'size': return 6;
    case 'limit': return { number: 3, integer: 4, min: 5, max: 6 }[rule];
    case 'confirmed': return 9;
    case 'changes':
      if (path.length === 1) return rule === 'length' ? 8 : 3;
      if (path.length === 2) return 4;
      if (path[2] === 'value') return 7;
      return rule === 'length' ? 6 : 5;
    default: throw new Error(`unmapped issue for ${op}: ${path} ${rule}`);
  }
}

function word(value) {
  // UTF-8 replaces lone surrogates with U+FFFD, another single UTF-16 unit.
  return (typeof value === 'string' && Buffer.from(value, 'utf8').toString('hex')) || '-';
}

function numeric(value) {
  const number = typeof value === 'number' && !Number.isNaN(value);
  const integer = Number.isInteger(value);
  // The only bounds are far inside this clamp. Retain the sign of large integers.
  const bounded = integer ? Math.max(-(2**52), Math.min(2**54, value)) : 0;
  return [value === undefined ? 0 : number ? 1 : 2, Number(integer), bounded];
}

function boolean(value) {
  return typeof value === 'boolean' ? Number(value) : 2;
}

// The typed fields of one request, as harness.rs reads them. The op goes raw so each lane's *_of picks the kind.
function wire(group, op, r) {
  const head = [group, word(op), Number(object(r))];
  const session = word(r?.sessionId);
  switch (group) {
    case 0: return [...head, session, word(op === 'session-set-parent' ? r?.parentSessionId : r?.turnId)];
    case 1: return [...head, session, word(r?.allowId), ...numeric(r?.offset)];
    case 2: return [...head, session, word(op === 'attachment-clip-remove' ? r?.clipId : r?.attachmentId),
                    boolean(r?.included)];
    case 3: return [...head, ...numeric(r?.limit)];
    case 4: {
      const array = Array.isArray(r?.changes);
      const changes = array ? r.changes : [];
      const fields = changes.flatMap(change => {
        const record = object(change);
        const key = record && typeof change.key === 'string';
        return [Number(record), Number(key), word(key ? change.key : ''), Number(record && 'value' in change)];
      });
      return [...head, Number(array), Number(r?.confirmed === true), changes.length, ...fields];
    }
    case 5: {
      const size = r?.size === undefined ? 0 : [1, 2, 4, 8, 'unlimited'].indexOf(r.size) + 1 || 6;
      return [...head, session, word(r?.budgetId), word(r?.choice), size];
    }
    case 6: {
      const approval = r?.approval;
      const tag = approval === null ? 0 : typeof approval === 'string' ? 1 : 2;
      return [...head, session, tag, word(approval)];
    }
    default: throw new Error(`unknown group ${group}`);
  }
}

const [tree, fixtures, ...outputs] = process.argv.slice(2);
const cases = JSON.parse(readFileSync(fixtures, 'utf8'));
const standIn = valibotStandIn();
const readers = loadReaders(tree, standIn.v);
const realReaders = process.env.SMALLIN_VALIBOT
  ? loadReaders(tree, await import(pathToFileURL(process.env.SMALLIN_VALIBOT).href))
  : null;
const lines = [];
const expected = cases.map(([group, op, value, special]) => {
  // JSON cannot say NaN or a present key holding undefined.
  if (special?.[0] === 'nan') value[special[1]] = NaN;
  if (special?.[0] === 'undefined-value') value.changes[0].value = undefined;
  const kind = groups[group].indexOf(op) + 1;
  lines.push(wire(group, op, value).join(' '));
  if (!kind) {
    assert.ok(group < 3 || group === 4, 'fixed-kind entry cannot be dispatched with an unknown kind');
    return 1;
  }
  const accepted = readers[op](value) !== undefined;
  if (realReaders) assert.equal(accepted, realReaders[op](value) !== undefined, op);
  const verdict = accepted ? 0 : rejectCode(op, standIn.issue());
  assert.ok(Number.isInteger(verdict), `unmapped verdict for ${op}`);
  return verdict;
});

if (outputs[0] === '--wire') {
  writeFileSync(outputs[1], lines.join('\n') + '\n');
} else {
  const reports = outputs.map(path => {
    const actual = readFileSync(path, 'utf8').trim().split(/\r?\n/);
    assert.equal(actual.length, cases.length, path);
    const mismatches = expected.flatMap((want, index) => {
      const got = JSON.parse(actual[index]);
      return want === got ? [] : [{ index, case: cases[index], want, got }];
    });
    return { differences: mismatches.length, examples: mismatches.slice(0, 6) };
  });
  console.log(JSON.stringify(reports));
}
