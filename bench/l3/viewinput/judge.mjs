import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { isAbsolute, join } from 'node:path';
import { isDeepStrictEqual } from 'node:util';

// Exact pinned source lines, including the TypeScript annotations.
const pinned = [
  ["src/backend/requests/common.ts", [
    [71, [
      "export const identifier = /^[a-f\\d]{8}-[a-f\\d]{4}-[a-f\\d]{4}-[a-f\\d]{4}-[a-f\\d]{12}$/i;"
    ]]
  ]],
  ["src/backend/inputs/common.ts", [
    [28, [
      "export const validId =(id: unknown) => typeof id === 'string' && identifier.test(id);"
    ]],
    [89, [
      "export function fits(schema: v.GenericSchema, value: unknown): boolean {",
      "  return v.is(schema, value);",
      "}"
    ]],
    [94, [
      "export const idSchema = v.pipe(v.string(), v.regex(identifier));"
    ]],
    [96, [
      "export const sessionSchema = v.object({ sessionId: idSchema });"
    ]],
    [115, [
      "export const sha256Schema = v.pipe(v.string(), v.regex(/^[\\da-f]{64}$/));"
    ]]
  ]],
  ["src/backend/inputs/views.ts", [
    [9, [
      "const browserTurnSchema = v.object({ sessionId: idSchema, turnId: idSchema });",
      "const browserCaptureSchema = v.object({",
      "  sessionId: idSchema,",
      "  turnId: idSchema,",
      "  captureId: v.pipe(v.string(), v.regex(/^[A-Za-z0-9-]{8,64}$/)),",
      "  thumb: v.optional(v.boolean()),",
      "});",
      "",
      "const sourceProjectSchema = v.object({ projectId: idSchema });",
      "const sourceAddSchema = v.object({",
      "  action: v.literal('add'),",
      "  path: v.custom<string>(value => typeof value === 'string' && value.length > 0 && value.length <= 32768 && isAbsolute(value) && !value.includes('\\0')),",
      "});",
      "const sourceReadSchema = v.object({ action: v.picklist(['remove', 'reread']), sourceId: idSchema });",
      "",
      "const sourceListSchema = v.object({ action: v.literal('list'), projectId: idSchema });",
      "const atLeastOneSchema = v.custom<number>(value => Number.isSafeInteger(value) && (value as number) >= 1);",
      "const sourceEvidenceSchema = v.object({ action: v.literal('evidence'), sessionId: idSchema, turnId: idSchema, s: atLeastOneSchema, c: atLeastOneSchema });",
      "",
      "const size = (value: unknown, max: number) => value === undefined || (Number.isSafeInteger(value) && (value as number) >= 1 && (value as number) <= max);",
      "// target·view 는 배열도 객체로 받는다(지금 조건식 그대로).",
      "const docTargetSchema = v.custom<Record<string, unknown>>(value => {",
      "  const target = value as Record<string, unknown> | null | undefined;",
      "  return target !== null && typeof target === 'object'",
      "    && ((validId(target.projectId) && validId(target.sourceId)) || typeof target.sessionId === 'string' || typeof target.workspacePath === 'string');",
      "});",
      "const docViewSchema = v.custom<Record<string, unknown>>(value => {",
      "  const view = value as Record<string, unknown> | null | undefined;",
      "  return view !== null && typeof view === 'object' && (view.kind === 'docx'",
      "    || (view.kind === 'sheet' && (view.sheet === undefined || (typeof view.sheet === 'string' && view.sheet.length <= 200)) && size(view.row, 10_000_000) && size(view.col, 100_000) && size(view.rows, 1000) && size(view.cols, 200))",
      "    || (view.kind === 'text' && size(view.line, 2_000_000_000) && view.line !== undefined && size(view.before, 5000) && size(view.after, 5000)));",
      "});",
      "const sourceDocumentSchema = v.object({",
      "  action: v.literal('document'),",
      "  target: docTargetSchema,",
      "  view: docViewSchema,",
      "  expectSource: v.optional(sha256Schema),",
      "});",
      "",
      "export const VIEWS_INPUTS = {",
      "  'source-change': r => {",
      "    if (!fits(sourceProjectSchema, r)) return undefined;",
      "    if (fits(sourceAddSchema, r)) return { kind: 'source-change', action: 'add', projectId: r.projectId as string, path: r.path as string };",
      "    if (fits(sourceReadSchema, r)) return { kind: 'source-change', action: r.action as 'remove' | 'reread', projectId: r.projectId as string, sourceId: r.sourceId as string };",
      "    return undefined;",
      "  },",
      "  'source-view': r => {",
      "    if (fits(sourceListSchema, r)) return { kind: 'source-view', action: 'list', projectId: r.projectId as string };",
      "    if (fits(sourceEvidenceSchema, r)) {",
      "      return { kind: 'source-view', action: 'evidence', sessionId: r.sessionId as string, turnId: r.turnId as string, s: r.s as number, c: r.c as number, ...(r.excerpt === true ? { excerpt: true } : {}) };",
      "    }",
      "    if (fits(sourceDocumentSchema, r)) {",
      "      // 원격 밖 파일 표시는 주 프로세스(서버판은 관문 앞)가 싣는다. 이 컴퓨터 창이 보낸 값은 주 프로세스가 지운다(docs/notes/file-view-outside-2026-10-05.md F4).",
      "      return { kind: 'source-view', action: 'document', target: r.target as DocTarget, view: r.view as Extract<AppRequest, { action: 'document' }>['view'],",
      "        ...(typeof r.expectSource === 'string' ? { expectSource: r.expectSource } : {}),",
      "        ...(r.remoteOutsideOk === true ? { remoteOutsideOk: true } : {}), ...(typeof r.byDevice === 'string' && validId(r.byDevice) ? { byDevice: r.byDevice } : {}) } as unknown as Extract<AppRequest, { kind: 'source-view' }>;",
      "    }",
      "    return undefined;",
      "  },",
      "  'session-images': r => {",
      "    if (!fits(sessionSchema, r)) return undefined;",
      "    return { kind: 'session-images', sessionId: r.sessionId as string };",
      "  },",
      "  'browser-stop': r => {",
      "    if (!fits(browserTurnSchema, r)) return undefined;",
      "    return { kind: 'browser-stop', sessionId: r.sessionId as string, turnId: r.turnId as string };",
      "  },",
      "  'browser-capture': r => {",
      "    if (!fits(browserCaptureSchema, r)) return undefined;",
      "    return { kind: 'browser-capture', sessionId: r.sessionId as string, turnId: r.turnId as string, captureId: r.captureId as string, ...(r.thumb === true ? { thumb: true } : {}) };",
      "  },",
      "} satisfies InputReaders<ViewsInputKind>;"
    ]]
  ]]
];

const object = value => value !== null && typeof value === 'object';
const string = value => typeof value === 'string';
const v = {
  object: entries => value => object(value) && Object.entries(entries).every(([k, test]) => test(value[k])),
  string: () => string,
  pipe: (...tests) => value => tests.every(test => test(value)),
  regex: re => value => re.test(value),
  literal: expected => value => value === expected,
  picklist: choices => value => choices.includes(value),
  custom: test => test,
  optional: test => value => value === undefined || test(value),
  boolean: () => value => typeof value === 'boolean',
  is: (test, value) => test(value),
};

function oracle(lair) {
  const source = pinned.flatMap(([path, blocks]) => {
    const lines = readFileSync(join(lair, path), 'utf8').split(/\r?\n/);
    return blocks.flatMap(([start, expected]) => expected.map((line, i) => {
      assert.equal(lines[start + i - 1], line, path + ':' + (start + i));
      return line;
    }));
  }).join('\n')
    .replace(/^export /gm, '')
    .replace(/v\.custom<(?:string|number|Record<string, unknown>)>/g, 'v.custom')
    .replace(/\(id: unknown\)/g, '(id)')
    .replace(/\(schema: v\.GenericSchema, value: unknown\): boolean/g, '(schema, value)')
    .replace(/\(value: unknown, max: number\)/g, '(value, max)')
    .replace(/ as Record<string, unknown> \| null \| undefined/g, '')
    .replace(/ as 'remove' \| 'reread'/g, '')
    .replace(/ as Extract<AppRequest, \{ action: 'document' \}>\['view'\]/g, '')
    .replace(/ as unknown as Extract<AppRequest, \{ kind: 'source-view' \}>/g, '')
    .replace(/ as (?:string|number|DocTarget)\b/g, '')
    .replace(/ satisfies InputReaders<ViewsInputKind>/g, '');
  return new Function('v', 'isAbsolute', source +
    '\nreturn { VIEWS_INPUTS, validId, sha256Schema, size, docTargetSchema, docViewSchema, browserCaptureSchema };')(v, isAbsolute);
}

const str = value => string(value) ? value : '';
const strType = value => value === undefined ? 0 : string(value) ? 1 : 2;
const code = (value, choices) => choices.indexOf(value) + 1;
const number = value => [Number.isSafeInteger(value), Number.isSafeInteger(value) ? value : 0];
const sized = value => [value !== undefined, ...number(value)];
function targetFields(target) {
  return [object(target), str(target?.projectId), str(target?.sourceId),
    string(target?.sessionId), string(target?.workspacePath)];
}
function viewFields(view) {
  return [object(view), code(view?.kind, ['docx', 'sheet', 'text']), strType(view?.sheet), str(view?.sheet),
    ...['row', 'col', 'rows', 'cols', 'line', 'before', 'after'].flatMap(key => sized(view?.[key]))];
}
function fields(op, value, sizeValue) {
  switch (op) {
    case 'id': case 'sha': case 'capture': return [str(value)];
    case 'size': return [...sized(sizeValue), value];
    case 'target': return targetFields(value);
    case 'view': return viewFields(value);
    case 'source-change': return [code(value.action, ['add', 'remove', 'reread']), str(value.projectId),
      str(value.path), string(value.path) && isAbsolute(value.path), str(value.sourceId)];
    case 'source-view': return [code(value.action, ['list', 'evidence', 'document']), str(value.projectId),
      str(value.sessionId), str(value.turnId), ...number(value.s), ...number(value.c), value.excerpt === true,
      ...targetFields(value.target), ...viewFields(value.view), strType(value.expectSource), str(value.expectSource),
      value.remoteOutsideOk === true, str(value.byDevice)];
    case 'session-images': return [str(value.sessionId)];
    case 'browser-stop': return [str(value.sessionId), str(value.turnId)];
    case 'browser-capture': return [str(value.sessionId), str(value.turnId), str(value.captureId),
      value.thumb === undefined ? 0 : value.thumb === true ? 1 : value.thumb === false ? 2 : 3];
    default: throw new Error(op);
  }
}

function expected(ref, op, value, sizeValue) {
  switch (op) {
    case 'id': return ref.validId(value);
    case 'sha': return v.is(ref.sha256Schema, value);
    case 'capture': return v.is(ref.browserCaptureSchema, {
      captureId: value, sessionId: '00000000-0000-0000-0000-000000000000',
      turnId: '00000000-0000-0000-0000-000000000000',
    });
    case 'size': return ref.size(sizeValue, value);
    case 'target': return v.is(ref.docTargetSchema, value);
    case 'view': return v.is(ref.docViewSchema, value);
    default: return ref.VIEWS_INPUTS[op](value);
  }
}

function assemble(kind, r, result) {
  if (typeof result === 'boolean') return result;
  const [verdict, excerpt, expectSource, remoteOutsideOk, byDevice, thumb] = result;
  const flags = [excerpt, expectSource, remoteOutsideOk, byDevice, thumb];
  const allowed = kind === 'source-view' && verdict === 2 ? [0]
    : kind === 'source-view' && verdict === 3 ? [1, 2, 3]
    : kind === 'browser-capture' && verdict === 1 ? [4] : [];
  if (flags.some((flag, i) => typeof flag !== 'boolean' || (flag && !allowed.includes(i)))) return result;
  if (verdict === 0) return undefined;
  switch (kind) {
    case 'source-change': {
      const action = ['add', 'remove', 'reread'][verdict - 1];
      const field = verdict === 1 ? 'path' : 'sourceId';
      return { kind, action, projectId: r.projectId, [field]: r[field] };
    }
    case 'source-view':
      if (verdict === 1) return { kind, action: 'list', projectId: r.projectId };
      if (verdict === 2) return { kind, action: 'evidence', sessionId: r.sessionId, turnId: r.turnId,
        s: r.s, c: r.c, ...(excerpt ? { excerpt: true } : {}) };
      if (verdict === 3) return { kind, action: 'document', target: r.target, view: r.view,
        ...(expectSource ? { expectSource: r.expectSource } : {}),
        ...(remoteOutsideOk ? { remoteOutsideOk: true } : {}), ...(byDevice ? { byDevice: r.byDevice } : {}) };
      return result;
    default:
      if (verdict !== 1) return result;
      if (kind === 'session-images') return { kind, sessionId: r.sessionId };
      if (kind === 'browser-stop') return { kind, sessionId: r.sessionId, turnId: r.turnId };
      return { kind, sessionId: r.sessionId, turnId: r.turnId, captureId: r.captureId, ...(thumb ? { thumb: true } : {}) };
  }
}

const [lair, fixture, ...outputs] = process.argv.slice(2);
const cases = JSON.parse(readFileSync(fixture, 'utf8'));
const ref = oracle(lair);
if (outputs[0] === '--wire') {
  const encode = value => typeof value === 'string' ? Buffer.from(value).toString('hex') || '-' : String(Number(value));
  writeFileSync(outputs[1], cases.map(([op, ...args]) => [op, ...fields(op, ...args).map(encode)].join(' ')).join('\n') + '\n');
} else {
  const wants = cases.map(([op, ...args]) => expected(ref, op, ...args));
  console.log(JSON.stringify(outputs.map(path => {
    const lines = readFileSync(path, 'utf8').trimEnd().split('\n');
    assert.equal(lines.length, cases.length);
    const examples = [];
    let differences = 0;
    lines.forEach((line, i) => {
      const got = assemble(cases[i][0], cases[i][1], JSON.parse(line));
      if (!isDeepStrictEqual(got, wants[i])) {
        differences++;
        if (examples.length < 8) examples.push({ i, op: cases[i][0], want: wants[i], got });
      }
    });
    return { differences, examples };
  })));
}
