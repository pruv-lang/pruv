import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

// Exact pinned source lines, including comments and TypeScript annotations.
const pinned = [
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
        115,
        [
          "export const sha256Schema = v.pipe(v.string(), v.regex(/^[\\da-f]{64}$/));"
        ]
      ],
      [
        123,
        [
          "export const noNulTextSchema = (max: number, empty = false) => v.pipe(v.string(), v.minLength(empty ? 0 : 1), v.maxLength(max), v.check(value => !value.includes('\\0')));"
        ]
      ]
    ]
  ],
  [
    "src/backend/replace-limits.ts",
    [
      [
        3,
        [
          "export const REPLACE_FILES = 2000;",
          "export const REPLACE_MATCHES = 20000;",
          "/** 미리보기가 보낼 수 있는 일치 글의 최대 길이. 넘는 일치가 있는 파일은 미리보기에서 건너뛴다. */",
          "export const REPLACE_MATCH_TEXT = 10000;"
        ]
      ]
    ]
  ],
  [
    "src/backend/inputs/project-files.ts",
    [
      [
        9,
        [
          "const reject = () => new WireError(wire('wireWork.request.projectFilesInvalid'), '파일 요청을 확인할 수 없어.');",
          "",
          "/** 종류 하나의 읽기. undefined 는 거절이다. */",
          "type ProjectFilesReader = (r: Record<string, unknown>) => ProjectFilesAction | undefined;",
          "",
          "// 글 칸(NUL 없음). 폴더·경로 4096.",
          "const pathSchema = noNulTextSchema(4096);",
          "const emptyPathSchema = noNulTextSchema(4096, true);",
          "const querySchema = noNulTextSchema(1000);",
          "const quickQuerySchema = noNulTextSchema(200, true);",
          "const globSchema = noNulTextSchema(2000, true);",
          "const replacementSchema = noNulTextSchema(10000, true);",
          "/** 원격 폰의 무거운 읽기 시간 예산(1000~8000ms 정수). 틀리면 칸만 빠진다. */",
          "const budgetSchema = v.pipe(v.number(), v.integer(), v.minValue(1000), v.maxValue(8000));",
          "// 배열 칸은 Array.isArray → 길이 → 항목 순서다(구멍은 every 가 건너뛴다).",
          "const existsPathsSchema = v.custom<string[]>(value => Array.isArray(value) && value.length <= 20 && value.every(item => fits(pathSchema, item)));",
          "",
          "// 위치 확인은 빈 경로(연 폴더 자체)도 받는다. 프로젝트 화면 메뉴의 \"편집기로 열기\"(docs/notes/project-workspace-2026-09-27.md 3.1절).",
          "const listDirSchema = v.object({ folder: pathSchema, path: emptyPathSchema });",
          "const readTextSchema = v.object({ folder: pathSchema, path: pathSchema });",
          "const writeTextSchema = v.object({ folder: pathSchema, path: pathSchema, text: v.pipe(v.string(), v.maxLength(2 * 1024 * 1024)), version: sha256Schema });",
          "const searchSchema = v.object({ folder: pathSchema, query: querySchema });",
          "const quickOpenSchema = v.object({ folder: pathSchema, query: quickQuerySchema });",
          "const createSchema = v.object({ folder: pathSchema, path: pathSchema, dir: v.boolean() });",
          "const renameSchema = v.object({ folder: pathSchema, from: pathSchema, to: pathSchema });",
          "const trashSchema = v.object({ folder: pathSchema, path: pathSchema, restoreOp: v.optional(idSchema) });",
          "const replaceSchema = v.object({ folder: pathSchema, mode: v.picklist(['preview', 'apply']), query: querySchema, replacement: replacementSchema });",
          "const existsSchema = v.object({ folder: pathSchema, paths: existsPathsSchema });",
          "const folderSchema = v.object({ folder: pathSchema });",
          "",
          "// 바꾸기 적용 항목. 항목은 배열도 객체로 받는다(v.object 와 같다). 속 항목은 합계 한도 뒤에 하나씩 본다.",
          "const replaceTargetSchema = v.object({ path: pathSchema, version: sha256Schema, matches: v.custom<unknown[]>(value => Array.isArray(value)) });",
          "const replaceMatchSchema = v.pipe(",
          "  v.object({",
          "    line: v.pipe(v.number(), v.safeInteger(), v.minValue(1)),",
          "    start: v.pipe(v.number(), v.safeInteger(), v.minValue(0)),",
          "    end: v.pipe(v.number(), v.safeInteger(), v.minValue(0)),",
          "    text: noNulTextSchema(REPLACE_MATCH_TEXT, true),",
          "  }),",
          "  v.check(match => match.end >= match.start),",
          ");",
          "",
          "/** 포함·제외는 쉼표로 나눈 원문 글이다. 없거나 빈 글이면 거르지 않는다. 틀린 칸이 있으면 undefined. */",
          "function globsOf(r: Record<string, unknown>): { include?: string; exclude?: string } | undefined {",
          "  const out: { include?: string; exclude?: string } = {};",
          "  for (const key of ['include', 'exclude'] as const) {",
          "    const item = r[key];",
          "    if (item === undefined) continue;",
          "    if (!fits(globSchema, item)) return undefined;",
          "    if ((item as string).trim()) out[key] = item as string;",
          "  }",
          "  return out;",
          "}",
          "",
          "// 원격 폰의 무거운 읽기는 시간 예산을 함께 보낸다(폰 약속 16.2, 16.3 11번). 앱 창의 한도(8초)보다 길게는 받지 않는다.",
          "const budgetOf = (r: Record<string, unknown>): { budgetMs?: number } => fits(budgetSchema, r.budgetMs) ? { budgetMs: r.budgetMs as number } : {};",
          "",
          "/** 종류 표. 읽기 함수가 undefined 를 돌려주거나 표에 없는 종류면 같은 문구로 거절한다. */",
          "const PROJECT_FILES_READERS: Record<string, ProjectFilesReader> = {",
          "  'list-dir': r => {",
          "    if (!fits(listDirSchema, r)) return undefined;",
          "    return { kind: 'list-dir', folder: r.folder as string, path: r.path as string };",
          "  },",
          "  'locate': r => {",
          "    if (!fits(listDirSchema, r)) return undefined;",
          "    return { kind: 'locate', folder: r.folder as string, path: r.path as string };",
          "  },",
          "  'read-text': r => {",
          "    if (!fits(readTextSchema, r)) return undefined;",
          "    return { kind: 'read-text', folder: r.folder as string, path: r.path as string };",
          "  },",
          "  'write-text': r => {",
          "    if (!fits(writeTextSchema, r)) return undefined;",
          "    return { kind: 'write-text', folder: r.folder as string, path: r.path as string, text: r.text as string, version: r.version as string };",
          "  },",
          "  'search': r => {",
          "    if (!fits(searchSchema, r)) return undefined;",
          "    const filter = globsOf(r);",
          "    if (!filter) return undefined;",
          "    return { kind: 'search', folder: r.folder as string, query: r.query as string, caseSensitive: r.caseSensitive === true, regex: r.regex === true, ...filter, ...budgetOf(r) };",
          "  },",
          "  'quick-open': r => {",
          "    if (!fits(quickOpenSchema, r)) return undefined;",
          "    return { kind: 'quick-open', folder: r.folder as string, query: r.query as string, ...(r.folders === true ? { folders: true } : {}), ...budgetOf(r) };",
          "  },",
          "  'create': r => {",
          "    if (!fits(createSchema, r)) return undefined;",
          "    return { kind: 'create', folder: r.folder as string, path: r.path as string, dir: r.dir as boolean };",
          "  },",
          "  'rename': r => {",
          "    if (!fits(renameSchema, r)) return undefined;",
          "    return { kind: 'rename', folder: r.folder as string, from: r.from as string, to: r.to as string };",
          "  },",
          "  'trash': r => {",
          "    if (!fits(trashSchema, r)) return undefined;",
          "    return { kind: 'trash', folder: r.folder as string, path: r.path as string, ...(r.restoreOp !== undefined ? { restoreOp: r.restoreOp as string } : {}) };",
          "  },",
          "  'replace': r => {",
          "    if (!fits(replaceSchema, r)) return undefined;",
          "    const filter = globsOf(r);",
          "    if (!filter) return undefined;",
          "    const common = { folder: r.folder as string, query: r.query as string, replacement: r.replacement as string, regex: r.regex === true, caseSensitive: r.caseSensitive === true, ...filter };",
          "    if (r.mode === 'preview') return { kind: 'replace', mode: 'preview', ...common };",
          "    if (!Array.isArray(r.targets) || r.targets.length > REPLACE_FILES) return undefined;",
          "    const targets: ProjectReplaceTarget[] = [];",
          "    let total = 0;",
          "    for (const item of r.targets as unknown[]) {",
          "      if (!fits(replaceTargetSchema, item)) throw reject();",
          "      const t = item as { path: string; version: string; matches: unknown[] };",
          "      total += t.matches.length;",
          "      if (total > REPLACE_MATCHES) throw reject();",
          "      const matches = t.matches.map(entry => {",
          "        if (!fits(replaceMatchSchema, entry)) throw reject();",
          "        const m = entry as { line: number; start: number; end: number; text: string };",
          "        return { line: m.line, start: m.start, end: m.end, text: m.text };",
          "      });",
          "      targets.push({ path: t.path, version: t.version, matches });",
          "    }",
          "    return { kind: 'replace', mode: 'apply', ...common, targets };",
          "  },",
          "  'exists': r => {",
          "    if (!fits(existsSchema, r)) return undefined;",
          "    return { kind: 'exists', folder: r.folder as string, paths: r.paths as string[] };",
          "  },",
          "  'scripts': r => {",
          "    if (!fits(folderSchema, r)) return undefined;",
          "    return { kind: 'scripts', folder: r.folder as string };",
          "  },",
          "};",
          "",
          "/** 프로젝트 파일 요청 검사(docs/notes/projects-slice3-2026-09-27.md). 폴더와 파일 위치는 실행부가 다시 확인한다. */",
          "export function projectFilesAction(value: unknown): ProjectFilesAction {",
          "  const r = value !== null && typeof value === 'object' ? value as Record<string, unknown> : undefined;",
          "  if (r && typeof r.kind === 'string' && Object.hasOwn(PROJECT_FILES_READERS, r.kind)) {",
          "    const action = PROJECT_FILES_READERS[r.kind](r);",
          "    if (action) return action;",
          "  }",
          "  throw reject();",
          "}"
        ]
      ]
    ]
  ]
];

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
function oracle(lair, v) {
  const source = pinned.flatMap(([path, blocks]) => {
    const lines = readFileSync(join(lair, path), 'utf8').split(/\r?\n/);
    return blocks.flatMap(([start, expected]) => expected.map((line, i) => {
      assert.equal(lines[start + i - 1], line, path + ':' + (start + i));
      return line;
    }));
  }).join('\n').replace(/^export /gm, '');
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

function flatten(targets) {
  const paths = [], versions = [], counts = [], lines = [], starts = [], ends = [], texts = [];
  const array = Array.isArray(targets);
  const count = array ? targets.length : 0;
  if (array && count <= 2000) {
    let total = 0;
    for (const target of targets) {
      paths.push(str(target?.path));
      versions.push(str(target?.version));
      const matches = target?.matches;
      counts.push(record(target) && Array.isArray(matches) ? matches.length : -1);
      if (counts.at(-1) < 0) break;
      total += matches.length;
      if (total > 20000) break;
      for (let i = 0; i < matches.length; i++) {
        // Array.map skips holes, but they still count toward the array's length.
        const [line, start, end, text] = match(i in matches ? matches[i] : sample);
        lines.push(line); starts.push(start); ends.push(end); texts.push(text);
      }
    }
  }
  return [array, count, ...[paths, versions, counts, lines, starts, ends, texts].flatMap(vector)];
}

function fields(op, value) {
  if (op === 'action-ok') return [op, ...value];
  if (op === 'glob') return [op, ...optional(value)];
  if (op === 'budget') return [op, ...budget(value)];
  if (op === 'match') return [op, ...match(value)];
  if (op === 'flat') return [op, value.isArray, value.count, ...value.arrays.flatMap(vector)];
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
        ...(phase === 1 ? flatten(value.targets) : [])];
      break;
    }
    case 10: {
      const array = Array.isArray(value.paths);
      const count = array ? value.paths.length : 0;
      const present = array && count <= 20 ? value.paths.flatMap(item => [str(item)]) : [];
      args = [...folder, array, count, ...vector(present)];
      break;
    }
    case 11: args = folder; break;
  }
  return [op, record(value), kind, ...args];
}

function expected(ref, v, op, value) {
  switch (op) {
    case 'action-ok': {
      const [hasRecord, kind, mask] = value;
      return Number(hasRecord && kinds[kind] !== undefined && mask >= 0);
    }
    case 'glob': {
      const result = ref.globsOf({ include: value });
      return result === undefined ? -1 : Number(Object.hasOwn(result, 'include'));
    }
    case 'budget': return Number(Object.hasOwn(ref.budgetOf({ budgetMs: value }), 'budgetMs'));
    case 'match': return Number(v.is(ref.replaceMatchSchema, value));
    case 'flat': return -1; // Direct ABI fixtures contain truncated or inconsistent arrays.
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

const [lair, fixture, ...outputs] = process.argv.slice(2);
const real = process.env.PROJFILESIN_VALIBOT
  ? await import(pathToFileURL(process.env.PROJFILESIN_VALIBOT)) : null;
const ref = oracle(lair, predicates);
const realRef = real && oracle(lair, real);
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
