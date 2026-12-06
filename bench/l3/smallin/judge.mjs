import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

// Exact pinned TypeScript lines. Only the decision fragments are evaluated.
const pinned = [
  [
    "src/backend/inputs/session-parent.ts",
    [
      [
        5,
        [
          "const turnSchema = v.object({ sessionId: idSchema, turnId: idSchema });",
          "const setParentSchema = v.object({ sessionId: idSchema, parentSessionId: idSchema });",
          "",
          "export const SESSION_PARENT_INPUTS = {",
          "  'session-set-parent': r => {",
          "    if (!fits(setParentSchema, r)) return undefined;",
          "    return { kind: 'session-set-parent', sessionId: r.sessionId as string, parentSessionId: r.parentSessionId as string };",
          "  },",
          "  // 하위 대화 관계(docs/notes/sub-sessions-2026-10-19.md 4.8절)",
          "  'session-detach-parent': r => {",
          "    if (!fits(sessionSchema, r)) return undefined;",
          "    return { kind: 'session-detach-parent', sessionId: r.sessionId as string };",
          "  },",
          "  'session-children': r => {",
          "    if (!fits(sessionSchema, r)) return undefined;",
          "    return { kind: 'session-children', sessionId: r.sessionId as string };",
          "  },",
          "  'report-to-parent': r => {",
          "    if (!fits(sessionSchema, r)) return undefined;",
          "    return { kind: 'report-to-parent', sessionId: r.sessionId as string };",
          "  },",
          "  'local-handoff-draft': r => {",
          "    if (!fits(turnSchema, r)) return undefined;",
          "    return { kind: 'local-handoff-draft', sessionId: r.sessionId as string, turnId: r.turnId as string };",
          "  },",
          "} satisfies InputReaders<'session-set-parent' | 'session-detach-parent' | 'session-children' | 'report-to-parent' | 'local-handoff-draft'>;"
        ]
      ]
    ]
  ],
  [
    "src/backend/inputs/command-allows.ts",
    [
      [
        7,
        [
          "const offsetSchema = v.custom<number>(value => typeof value === 'number' && Number.isSafeInteger(value) && value >= 0);",
          "const listSchema = v.object({ sessionId: idSchema, offset: v.optional(offsetSchema) });",
          "const removeSchema = v.object({ sessionId: idSchema, allowId: idSchema });",
          "",
          "export const COMMAND_ALLOWS_INPUTS = {",
          "  'command-allows-list': r => {",
          "    if (!fits(listSchema, r)) return undefined;",
          "    return { kind: 'command-allows-list', sessionId: r.sessionId as string, ...(r.offset !== undefined ? { offset: r.offset as number } : {}) };",
          "  },",
          "  'command-allow-remove': r => {",
          "    if (!fits(removeSchema, r)) return undefined;",
          "    return { kind: 'command-allow-remove', sessionId: r.sessionId as string, allowId: r.allowId as string };",
          "  },",
          "} satisfies InputReaders<CommandAllowInputKind>;"
        ]
      ]
    ]
  ],
  [
    "src/backend/inputs/attachment-clips.ts",
    [
      [
        5,
        [
          "const clipRemoveSchema = v.object({ sessionId: idSchema, clipId: idSchema });",
          "const sceneSetSchema = v.object({ sessionId: idSchema, attachmentId: idSchema, included: v.boolean() });",
          "",
          "export const ATTACHMENT_CLIP_INPUTS = {",
          "  'attachment-clip-remove': r => {",
          "    if (!fits(clipRemoveSchema, r)) return undefined;",
          "    return { kind: 'attachment-clip-remove', sessionId: r.sessionId as string, clipId: r.clipId as string };",
          "  },",
          "  'attachment-scene-set': r => {",
          "    if (!fits(sceneSetSchema, r)) return undefined;",
          "    return { kind: 'attachment-scene-set', sessionId: r.sessionId as string, attachmentId: r.attachmentId as string, included: r.included as boolean };",
          "  },",
          "} satisfies InputReaders<'attachment-clip-remove' | 'attachment-scene-set'>;"
        ]
      ]
    ]
  ],
  [
    "src/backend/inputs/cli.ts",
    [
      [
        8,
        [
          "const cliOverviewSchema = v.object({ limit: v.optional(v.pipe(v.number(), v.integer(), v.minValue(1), v.maxValue(CLI_LIST_MAX_LIMIT))) });",
          "",
          "export const CLI_INPUTS = {",
          "  'cli-overview': r => {",
          "    if (!fits(cliOverviewSchema, r)) return undefined;",
          "    return { kind: 'cli-overview', ...(r.limit !== undefined ? { limit: r.limit as number } : {}) };",
          "  },",
          "} satisfies InputReaders<CliInputKind>;"
        ]
      ]
    ]
  ],
  [
    "src/backend/inputs/settings-compare.ts",
    [
      [
        7,
        [
          "const CHANGES_MAX = 64;",
          "const changesSchema = v.pipe(v.array(v.object({ key: v.pipe(v.string(), v.maxLength(100)), value: v.custom<SettingsValue>(() => true) })), v.maxLength(CHANGES_MAX));",
          "",
          "export const SETTINGS_COMPARE_INPUTS: InputReaders<SettingsRequest['kind']> = {",
          "  'settings-read': () => ({ kind: 'settings-read' }),",
          "  'settings-write': r => fits(v.object({ changes: changesSchema, confirmed: v.literal(true) }), r)",
          "    ? { kind: 'settings-write', changes: (r.changes as { key: string; value: SettingsValue }[]).map(change => ({ key: change.key, value: change.value })), confirmed: true } : undefined,",
          "};"
        ]
      ]
    ]
  ],
  [
    "src/backend/inputs/budget.ts",
    [
      [
        6,
        [
          "const schema = v.object({ sessionId: idSchema, budgetId: idSchema, choice: v.picklist(['extend', 'end']), size: v.optional(v.picklist(BUDGET_SIZES)) });",
          "",
          "export const BUDGET_INPUTS = {",
          "  'budget-decide': r => {",
          "    if (!fits(schema, r)) return undefined;",
          "    return { kind: 'budget-decide', sessionId: r.sessionId as string, budgetId: r.budgetId as string, choice: r.choice as 'extend' | 'end', ...(r.size !== undefined ? { size: r.size as BudgetSize } : {}) };",
          "  },",
          "} satisfies InputReaders<'budget-decide'>;"
        ]
      ]
    ]
  ],
  [
    "src/backend/inputs/session-approval.ts",
    [
      [
        6,
        [
          "const schema = v.object({ sessionId: idSchema, approval: v.nullable(approvalModeSchema) });",
          "",
          "export const SESSION_APPROVAL_INPUTS = {",
          "  'set-session-approval': r => {",
          "    if (!fits(schema, r)) return undefined;",
          "    return { kind: 'set-session-approval', sessionId: r.sessionId as string, approval: r.approval as ApprovalMode | null };",
          "  },",
          "} satisfies InputReaders<'set-session-approval'>;"
        ]
      ]
    ]
  ],
  [
    "src/backend/requests/common.ts",
    [
      [
        71,
        [
          "export const identifier = /^[a-f\\d]{8}-[a-f\\d]{4}-[a-f\\d]{4}-[a-f\\d]{4}-[a-f\\d]{12}$/i;"
        ]
      ]
    ]
  ],
  [
    "src/backend/inputs/common.ts",
    [
      [
        89,
        [
          "export function fits(schema: v.GenericSchema, value: unknown): boolean {",
          "  return v.is(schema, value);",
          "}"
        ]
      ],
      [
        94,
        [
          "export const idSchema = v.pipe(v.string(), v.regex(identifier));"
        ]
      ],
      [
        96,
        [
          "export const sessionSchema = v.object({ sessionId: idSchema });"
        ]
      ],
      [
        99,
        [
          "export const approvalModeSchema = v.picklist(['ask', 'workspace', 'full']);"
        ]
      ]
    ]
  ],
  [
    "src/shared/cli-door.ts",
    [
      [
        108,
        [
          "export const CLI_LIST_MAX_LIMIT = 200;"
        ]
      ]
    ]
  ],
  [
    "src/shared/schedule-lists.ts",
    [
      [
        35,
        [
          "export const BUDGET_SIZES = [1, 2, 4, 8, 'unlimited'] as const;"
        ]
      ]
    ]
  ],
  [
    "src/shared/request-budget.ts",
    [
      [
        2,
        [
          "import { BUDGET_SIZES, BUDGET_UNIT_MAX, BUDGET_UNIT_MIN } from './schedule-lists';"
        ]
      ],
      [
        5,
        [
          "export { BUDGET_SIZES };"
        ]
      ]
    ]
  ],
  [
    "src/shared/core-types.ts",
    [
      [
        2,
        [
          "export type ApprovalMode = 'ask' | 'workspace' | 'full';"
        ]
      ]
    ]
  ]
];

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
  const snippets = new Map(pinned.map(([path, chunks]) => {
    const actual = readFileSync(join(tree, path), 'utf8').split(/\r?\n/);
    const code = chunks.map(([line, expected]) => {
      assert.deepEqual(actual.slice(line - 1, line - 1 + expected.length), expected,
                       `${path}:${line} at b7af0679`);
      return expected.join('\n');
    });
    return [path, code.join('\n')];
  }));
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
    const module = eraseTypes(snippets.get(pinned[index][0]));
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
  return [Number(value !== undefined), Number(number), Number(integer), bounded];
}

function code(value, values) {
  const i = values.indexOf(value);
  return i < 0 ? -1 : i;
}

function wire(group, kind, r) {
  const head = [group, kind, Number(object(r))];
  const session = word(r?.sessionId);
  switch (group) {
    case 0: return [...head, session, word(kind === 1 ? r?.parentSessionId : r?.turnId)];
    case 1: {
      const [present, , integer, offset] = numeric(r?.offset);
      return [...head, session, word(r?.allowId), present, integer, offset];
    }
    case 2: return [...head, session, word(kind === 1 ? r?.clipId : r?.attachmentId),
                    Number(typeof r?.included === 'boolean')];
    case 3: return [...head, ...numeric(r?.limit)];
    case 4: {
      const array = Array.isArray(r?.changes);
      const changes = array ? r.changes : [];
      const fields = changes.flatMap(change => [
        !object(change) ? 1 : typeof change.key !== 'string' ? 2 : 'value' in change ? 0 : 3,
        word(change?.key),
      ]);
      return [...head, Number(array), Number(r?.confirmed === true), changes.length, ...fields];
    }
    case 5: return [...head, session, word(r?.budgetId), code(r?.choice, [undefined, 'extend', 'end']),
                    code(r?.size, [undefined, 1, 2, 4, 8, 'unlimited'])];
    case 6: return [...head, session, code(r?.approval, [null, 'ask', 'workspace', 'full'])];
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
const expected = cases.map(([group, op, value]) => {
  const kind = groups[group].indexOf(op) + 1;
  lines.push(wire(group, kind, value).join(' '));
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
