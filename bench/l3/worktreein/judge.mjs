import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { isDeepStrictEqual } from 'node:util';

const [lair, fixture, ...outputs] = process.argv.slice(2);
const pinned = [
  ["backend/inputs/worktrees.ts", [
    [1, "// 작업트리·브랜치·사본 앱 요청 입력 검사 9종(docs/notes/refactor-phase3-input-2026-10-16.md 3-1f). 스키마는 모양 판정(fits)에만 쓰고 반환 객체는 읽기 함수가 만든다."],
    [2, "import * as v from 'valibot';"],
    [3, "import { PATH_MAX, filePathSchema, fits, idSchema, noNulTextSchema, sha256Schema, type InputReaders } from './common';"],
    [4, ""],
    [5, "type WorktreesInputKind = 'worktree-status' | 'worktree-prep-view' | 'worktree-prep' | 'worktree-merge-view' | 'worktree-merge' | 'copy-view'"],
    [6, "  | 'copy-change' | 'branch-view' | 'branch-change';"],
    [7, ""],
    [8, "/** 폴더 경로 칸(문자열, 1~PATH_MAX, NUL 없음). */"],
    [9, "const prepPathSchema = noNulTextSchema(PATH_MAX);"],
    [10, "const worktreeSchema = v.object({ worktreeId: idSchema });"],
    [11, "const branchNameSchema = v.pipe(v.string(), v.maxLength(300));"],
    [12, ""],
    [13, "// 작업트리 준비 요청(docs/notes/worktree-2026-10-02.md D3)"],
    [14, "const prepSourceViewSchema = v.object({ action: v.picklist(['settings', 'preview']), sourceRoot: prepPathSchema });"],
    [15, "const prepOutputViewSchema = v.object({ action: v.literal('output'), worktreeId: idSchema });"],
    [16, "const prepEnvViewSchema = v.object({ action: v.literal('env'), cwd: prepPathSchema });"],
    [17, ""],
    [18, "const prepSaveCommandSchema = v.object({"],
    [19, "  action: v.literal('save-command'),"],
    [20, "  sourceRoot: prepPathSchema,"],
    [21, "  command: noNulTextSchema(10_000, true),"],
    [22, "});"],
    [23, "const prepApproveSchema = v.object({ action: v.literal('approve'), sourceRoot: prepPathSchema, hash: sha256Schema });"],
    [24, "const prepRerunSchema = v.object({ action: v.picklist(['rerun', 'skip']), worktreeId: idSchema });"],
    [25, ""],
    [26, "const copyViewSchema = v.object({ action: v.picklist(['apply', 'clean']), worktreeId: idSchema });"],
    [27, "const copyApplySchema = v.object({ action: v.literal('apply'), expect: sha256Schema });"],
    [28, "const copyCleanSchema = v.object({ action: v.literal('clean'), discard: v.boolean() });"],
    [29, ""],
    [30, "const mergeViewSchema = v.object({ action: v.picklist(['merge', 'clean']), worktreeId: idSchema });"],
    [31, "const mergeRunSchema = v.object({"],
    [32, "  action: v.literal('merge'),"],
    [33, "  method: v.picklist(['squash', 'merge']),"],
    [34, "  message: noNulTextSchema(4000, true),"],
    [35, "  expectHead: v.pipe(v.string(), v.regex(/^[\\da-f]{40,64}$/i)),"],
    [36, "});"],
    [37, "const mergeSyncSchema = v.object({ action: v.picklist(['sync-base', 'recheck']) });"],
    [38, "const mergeCleanSchema = v.object({ action: v.literal('clean'), discard: v.boolean(), deleteBranch: v.boolean() });"],
    [39, ""],
    [40, "// 브랜치 요청(docs/notes/worktree-2026-10-02.md D7·D4)"],
    [41, "const branchListSchema = v.object({ action: v.literal('list'), folder: prepPathSchema });"],
    [42, "const branchBaseFilesSchema = v.object({ action: v.literal('base-files'), worktreeId: idSchema });"],
    [43, "const branchBaseFileSchema = v.object({ action: v.literal('base-file'), worktreeId: idSchema, path: filePathSchema });"],
    [44, "const branchCompareFilesSchema = v.object({ action: v.literal('compare-files'), sessionId: idSchema, turnId: v.optional(idSchema) });"],
    [45, "const branchCompareFileSchema = v.object({ action: v.literal('compare-file'), sessionId: idSchema, after: idSchema, path: filePathSchema });"],
    [46, "const branchDelegationFilesSchema = v.object({ action: v.literal('delegation-files'), sessionId: idSchema, delegationId: idSchema, attemptId: idSchema });"],
    [47, "const branchDelegationFileSchema = v.object({"],
    [48, "  action: v.literal('delegation-file'),"],
    [49, "  sessionId: idSchema,"],
    [50, "  delegationId: idSchema,"],
    [51, "  attemptId: idSchema,"],
    [52, "  path: filePathSchema,"],
    [53, "});"],
    [54, ""],
    [55, "const branchChangeSchema = v.object({ folder: prepPathSchema, name: branchNameSchema });"],
    [56, "const branchSwitchSchema = v.object({ action: v.picklist(['create', 'switch']) });"],
    [57, "const branchRenameSchema = v.object({ action: v.literal('rename'), from: v.optional(branchNameSchema) });"],
    [58, ""],
    [59, "export const WORKTREES_INPUTS = {"],
    [60, "  'worktree-status': r => {"],
    [61, "    if (!fits(worktreeSchema, r)) return undefined;"],
    [62, "    return { kind: 'worktree-status', worktreeId: r.worktreeId as string };"],
    [63, "  },"],
    [64, "  'worktree-prep-view': r => {"],
    [65, "    if (fits(prepSourceViewSchema, r)) return { kind: 'worktree-prep-view', action: r.action as 'settings' | 'preview', sourceRoot: r.sourceRoot as string };"],
    [66, "    if (fits(prepOutputViewSchema, r)) return { kind: 'worktree-prep-view', action: 'output', worktreeId: r.worktreeId as string };"],
    [67, "    if (fits(prepEnvViewSchema, r)) return { kind: 'worktree-prep-view', action: 'env', cwd: r.cwd as string };"],
    [68, "    return undefined;"],
    [69, "  },"],
    [70, "  'worktree-prep': r => {"],
    [71, "    if (fits(prepSaveCommandSchema, r)) return { kind: 'worktree-prep', action: 'save-command', sourceRoot: r.sourceRoot as string, command: r.command as string };"],
    [72, "    if (fits(prepApproveSchema, r)) return { kind: 'worktree-prep', action: 'approve', sourceRoot: r.sourceRoot as string, hash: r.hash as string };"],
    [73, "    if (fits(prepRerunSchema, r)) return { kind: 'worktree-prep', action: r.action as 'rerun' | 'skip', worktreeId: r.worktreeId as string };"],
    [74, "    return undefined;"],
    [75, "  },"],
    [76, "  'worktree-merge-view': r => {"],
    [77, "    if (!fits(mergeViewSchema, r)) return undefined;"],
    [78, "    return { kind: 'worktree-merge-view', action: r.action as 'merge' | 'clean', worktreeId: r.worktreeId as string };"],
    [79, "  },"],
    [80, "  'worktree-merge': r => {"],
    [81, "    if (!fits(worktreeSchema, r)) return undefined;"],
    [82, "    const worktreeId = r.worktreeId as string;"],
    [83, "    // 계획 실행기가 그 단계 호출에만 싣는 일회 표지(app-actions.ts drivePlan, 합치기 점유 면제 대조용). 계약 칸이 아니라 AI 목록에는 보이지 않는다."],
    [84, "    const stepToken = typeof r.planStepToken === 'string' && /^[\\da-f-]{36}$/i.test(r.planStepToken) ? { planStepToken: r.planStepToken } : {};"],
    [85, "    if (fits(mergeRunSchema, r)) {"],
    [86, "      return { kind: 'worktree-merge', action: 'merge', worktreeId, method: r.method as 'squash' | 'merge', message: r.message as string, expectHead: r.expectHead as string, ...stepToken };"],
    [87, "    }"],
    [88, "    if (fits(mergeSyncSchema, r)) return { kind: 'worktree-merge', action: r.action as 'sync-base' | 'recheck', worktreeId, ...stepToken };"],
    [89, "    if (fits(mergeCleanSchema, r)) return { kind: 'worktree-merge', action: 'clean', worktreeId, discard: r.discard as boolean, deleteBranch: r.deleteBranch as boolean, ...stepToken };"],
    [90, "    return undefined;"],
    [91, "  },"],
    [92, "  'copy-view': r => {"],
    [93, "    if (!fits(copyViewSchema, r)) return undefined;"],
    [94, "    return { kind: 'copy-view', action: r.action as 'apply' | 'clean', worktreeId: r.worktreeId as string };"],
    [95, "  },"],
    [96, "  'copy-change': r => {"],
    [97, "    if (!fits(worktreeSchema, r)) return undefined;"],
    [98, "    const worktreeId = r.worktreeId as string;"],
    [99, "    if (fits(copyApplySchema, r)) return { kind: 'copy-change', action: 'apply', worktreeId, expect: r.expect as string };"],
    [100, "    if (fits(copyCleanSchema, r)) return { kind: 'copy-change', action: 'clean', worktreeId, discard: r.discard as boolean };"],
    [101, "    return undefined;"],
    [102, "  },"],
    [103, "  'branch-view': r => {"],
    [104, "    if (fits(branchListSchema, r)) return { kind: 'branch-view', action: 'list', folder: r.folder as string };"],
    [105, "    if (fits(branchBaseFilesSchema, r)) return { kind: 'branch-view', action: 'base-files', worktreeId: r.worktreeId as string };"],
    [106, "    if (fits(branchBaseFileSchema, r)) return { kind: 'branch-view', action: 'base-file', worktreeId: r.worktreeId as string, path: r.path as string };"],
    [107, "    if (fits(branchCompareFilesSchema, r)) {"],
    [108, "      return { kind: 'branch-view', action: 'compare-files', sessionId: r.sessionId as string, ...(r.turnId !== undefined ? { turnId: r.turnId as string } : {}) };"],
    [109, "    }"],
    [110, "    if (fits(branchCompareFileSchema, r)) {"],
    [111, "      return { kind: 'branch-view', action: 'compare-file', sessionId: r.sessionId as string, path: r.path as string, after: r.after as string };"],
    [112, "    }"],
    [113, "    if (fits(branchDelegationFilesSchema, r)) {"],
    [114, "      return { kind: 'branch-view', action: 'delegation-files', sessionId: r.sessionId as string, delegationId: r.delegationId as string, attemptId: r.attemptId as string };"],
    [115, "    }"],
    [116, "    if (fits(branchDelegationFileSchema, r)) {"],
    [117, "      return { kind: 'branch-view', action: 'delegation-file', sessionId: r.sessionId as string, delegationId: r.delegationId as string, attemptId: r.attemptId as string, path: r.path as string };"],
    [118, "    }"],
    [119, "    return undefined;"],
    [120, "  },"],
    [121, "  'branch-change': r => {"],
    [122, "    if (!fits(branchChangeSchema, r)) return undefined;"],
    [123, "    if (fits(branchSwitchSchema, r)) return { kind: 'branch-change', action: r.action as 'create' | 'switch', folder: r.folder as string, name: r.name as string };"],
    [124, "    if (fits(branchRenameSchema, r)) {"],
    [125, "      return { kind: 'branch-change', action: 'rename', folder: r.folder as string, name: r.name as string, ...(r.from !== undefined ? { from: r.from as string } : {}) };"],
    [126, "    }"],
    [127, "    return undefined;"],
    [128, "  },"],
    [129, "} satisfies InputReaders<WorktreesInputKind>;"],
  ]],
  ["backend/inputs/common.ts", [
    [89, "export function fits(schema: v.GenericSchema, value: unknown): boolean {"],
    [90, "  return v.is(schema, value);"],
    [91, "}"],
    [42, "export const FILE_PATH_MAX = 4096;"],
    [94, "export const idSchema = v.pipe(v.string(), v.regex(identifier));"],
    [115, "export const sha256Schema = v.pipe(v.string(), v.regex(/^[\\da-f]{64}$/));"],
    [117, "export const filePathSchema = v.pipe(v.string(), v.minLength(1), v.maxLength(FILE_PATH_MAX));"],
    [123, "export const noNulTextSchema = (max: number, empty = false) => v.pipe(v.string(), v.minLength(empty ? 0 : 1), v.maxLength(max), v.check(value => !value.includes('\\0')));"],
  ]],
  ["backend/requests/common.ts", [
    [71, "export const identifier = /^[a-f\\d]{8}-[a-f\\d]{4}-[a-f\\d]{4}-[a-f\\d]{4}-[a-f\\d]{12}$/i;"],
  ]],
  ["shared/input-limits.ts", [
    [3, "export const PATH_MAX = 8192;"],
  ]],
];
const verified = pinned.map(([file, expected]) => {
  const actual = fs.readFileSync(path.join(lair, 'src', file), 'utf8').split(/\r?\n/);
  if (file === 'backend/inputs/worktrees.ts') {
    if (actual.at(-1) === '') actual.pop();
    assert.equal(actual.length, expected.length, file);
  }
  return expected.map(([line, text]) => {
    assert.equal(actual[line - 1], text, `${file}:${line}`);
    return actual[line - 1];
  });
});

const v = {
  string: () => x => typeof x === 'string',
  boolean: () => x => typeof x === 'boolean',
  literal: value => x => value === x,
  picklist: values => x => values.includes(x),
  regex: pattern => x => pattern.test(x),
  minLength: min => x => x.length >= min,
  maxLength: max => x => x.length <= max,
  check: predicate => predicate,
  pipe: (...checks) => x => checks.every(check => check(x)),
  optional: check => x => x === undefined || check(x),
  object: entries => x => x !== null && typeof x === 'object' &&
    Object.entries(entries).every(([key, check]) => check(x[key])),
  is: (schema, value) => schema(value),
};
const source = [
  ...verified[3], ...verified[2], ...verified[1], ...verified[0].slice(7),
].join('\n')
  .replace(/^export const /gm, 'const ')
  .replace(/^export function fits\(schema: v\.GenericSchema, value: unknown\): boolean/m, 'function fits(schema, value)')
  .replace(/\(max: number,/g, '(max,')
  .replace(/ as (?:'[^']+'(?: \| '[^']+')*|string|boolean)/g, '')
  .replace(/ satisfies InputReaders<WorktreesInputKind>;/, ';');
const readers = new Function('v', source + '\nreturn WORKTREES_INPUTS;')(v);

const shapes = {
  'worktree-status': [['worktreeId']],
  'worktree-prep-view': [['action', 'sourceRoot'], ['action', 'worktreeId'], ['action', 'cwd']],
  'worktree-prep': [['action', 'sourceRoot', 'command'], ['action', 'sourceRoot', 'hash'], ['action', 'worktreeId']],
  'worktree-merge-view': [['action', 'worktreeId']],
  'worktree-merge': [['action', 'worktreeId', 'method', 'message', 'expectHead'], ['action', 'worktreeId'], ['action', 'worktreeId', 'discard', 'deleteBranch']],
  'copy-view': [['action', 'worktreeId']],
  'copy-change': [['action', 'worktreeId', 'expect'], ['action', 'worktreeId', 'discard']],
  'branch-view': [['action', 'folder'], ['action', 'worktreeId'], ['action', 'worktreeId', 'path'],
    ['action', 'sessionId'], ['action', 'sessionId', 'path', 'after'],
    ['action', 'sessionId', 'delegationId', 'attemptId'], ['action', 'sessionId', 'delegationId', 'attemptId', 'path']],
  'branch-change': [['action', 'folder', 'name'], ['action', 'folder', 'name']],
};

// Empty text represents a non-string only where the predicate rejects empty text.
const text = x => typeof x === 'string' ? Buffer.from(x).toString('hex') || '-' : '-';
const isString = x => Number(typeof x === 'string');
const optional = x => x === undefined ? 0 : typeof x === 'string' ? 1 : 2;
const booleanType = x => Number(typeof x === 'boolean');
const encode = {
  'worktree-status': r => [text(r.worktreeId)],
  'worktree-prep-view': r => [text(r.action), text(r.sourceRoot), text(r.worktreeId), text(r.cwd)],
  'worktree-prep': r => [text(r.action), text(r.sourceRoot), text(r.command), isString(r.command), text(r.hash), text(r.worktreeId)],
  'worktree-merge-view': r => [text(r.action), text(r.worktreeId)],
  'worktree-merge': r => [text(r.action), text(r.worktreeId), text(r.method), text(r.message), isString(r.message), text(r.expectHead), booleanType(r.discard), booleanType(r.deleteBranch), text(r.planStepToken)],
  'copy-view': r => [text(r.action), text(r.worktreeId)],
  'copy-change': r => [text(r.action), text(r.worktreeId), text(r.expect), booleanType(r.discard)],
  'branch-view': r => [text(r.action), text(r.folder), text(r.worktreeId), text(r.path), text(r.sessionId), text(r.turnId), optional(r.turnId), text(r.after), text(r.delegationId), text(r.attemptId)],
  'branch-change': r => [text(r.action), text(r.folder), text(r.name), isString(r.name), text(r.from), optional(r.from)],
};
const cases = JSON.parse(fs.readFileSync(fixture, 'utf8'));
const clip = (_, value) => typeof value === 'string' && value.length > 80
  ? {prefix: value.slice(0, 40), utf16Length: value.length}
  : value;
if (outputs[0] === '--wire') {
  fs.writeFileSync(outputs[1], cases.map(([kind, r]) => [kind, ...encode[kind](r)].join(' ')).join('\n') + '\n');
} else {
  const expected = cases.map(([kind, r]) => readers[kind](r));
  const reports = outputs.map(file => {
    const answers = fs.readFileSync(file, 'utf8').trimEnd().split('\n').map(line => JSON.parse(line));
    assert.equal(answers.length, cases.length, file);
    let differences = 0;
    const examples = [];
    answers.forEach(([code, keepStep, keepTurn, keepFrom], i) => {
      const [kind, r] = cases[i];
      const fields = shapes[kind][code - 1];
      assert.ok(code === 0 || fields, `invalid verdict ${code} for ${kind}`);
      const got = code === 0 ? undefined : {kind};
      if (got) {
        for (const field of fields) got[field] = r[field];
        if (keepStep) got.planStepToken = r.planStepToken;
        if (keepTurn) got.turnId = r.turnId;
        if (keepFrom) got.from = r.from;
      }
      if (!isDeepStrictEqual(got, expected[i]) || (code === 0 && (keepStep || keepTurn || keepFrom))) {
        differences++;
        if (examples.length < 4) examples.push({i, kind, r, got: got ?? null, expected: expected[i] ?? null});
      }
    });
    return {differences, examples};
  });
  process.stdout.write(JSON.stringify(reports, clip));
}
