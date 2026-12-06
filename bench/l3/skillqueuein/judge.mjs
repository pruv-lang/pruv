import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { isDeepStrictEqual } from 'node:util';

// Exact Lair b7af0679 source lines.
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
    "src/backend/input-limits.ts",
    [
      [
        8,
        [
          "export const CUSTOM_SKILL_ID = /^[a-f0-9-]{36}$/i;"
        ]
      ]
    ]
  ],
  [
    "src/backend/inputs/common.ts",
    [
      [
        39,
        [
          "export const TEXT_MAX = 50_000;"
        ]
      ],
      [
        42,
        [
          "export const FILE_PATH_MAX = 4096;"
        ]
      ],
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
          "export const idSchema = v.pipe(v.string(), v.regex(identifier));",
          "/** 대화 번호 칸 하나만 보는 요청. */",
          "export const sessionSchema = v.object({ sessionId: idSchema });"
        ]
      ],
      [
        117,
        [
          "export const filePathSchema = v.pipe(v.string(), v.minLength(1), v.maxLength(FILE_PATH_MAX));"
        ]
      ]
    ]
  ],
  [
    "src/backend/requests/skills.ts",
    [
      [
        51,
        [
          "export const ENGINE_SKILLS: readonly SkillEngine[] = ['claude', 'codex', 'grok'];"
        ]
      ]
    ]
  ],
  [
    "src/shared/contracts.ts",
    [
      [
        472,
        [
          "export const ENGINE_IDS: readonly EngineId[] = ['codex', 'claude', 'agy', 'grok', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor'];"
        ]
      ]
    ]
  ],
  [
    "src/backend/session-record-view.ts",
    [
      [
        71,
        [
          "export function readRecordScope(value: unknown): RecordScopeRequest | undefined {",
          "  if (value === 'view') return 'view';",
          "  if (typeof value !== 'object' || value === null) return undefined;",
          "  const anchor = (value as { anchor?: unknown }).anchor;",
          "  if (!Array.isArray(anchor) || anchor.length !== 2) return undefined;",
          "  const [a, b] = anchor as unknown[];",
          "  const ok = (item: unknown): item is string => typeof item === 'string' && item.length > 0 && item.length <= 200;",
          "  return ok(a) && ok(b) ? { anchor: [a, b] } : undefined;",
          "}"
        ]
      ]
    ]
  ],
  [
    "src/backend/inputs/skills.ts",
    [
      [
        1,
        [
          "// 스킬 목록·번역·읽기·끄기·사용자 스킬 앱 요청 입력 검사 11종(docs/notes/refactor-phase3-input-2026-10-16.md 3-1c). 스키마는 모양 판정(fits)에만 쓰고 반환 객체는 읽기 함수가 만든다.",
          "import * as v from 'valibot';",
          "import { ENGINE_IDS, type EngineId, type SkillEngine } from '../../shared/contracts';",
          "import type { UiLanguage } from '../../shared/i18n/core';",
          "import { ENGINE_SKILLS, type SkillKind } from '../requests/skills';",
          "import { filePathSchema, fits, idSchema, type InputReaders } from './common';",
          "import { CUSTOM_SKILL_ID } from '../input-limits';",
          "",
          "/** 번역 대상 모델·생각 강도·계정 글자 한도. */",
          "const TRANSLATE_TARGET_TEXT_MAX = 200;",
          "",
          "/** 스킬 목록 번호·항목 번호. */",
          "const SKILL_ID = /^[A-Za-z0-9_-]{1,64}$/;",
          "",
          "const skillIdSchema = v.pipe(v.string(), v.regex(SKILL_ID));",
          "const customSkillIdSchema = v.pipe(v.string(), v.regex(CUSTOM_SKILL_ID));",
          "const languageSchema = v.picklist(['ko', 'en']);",
          "const engineSkillSchema = v.picklist(ENGINE_SKILLS);",
          "",
          "const skillsListSchema = v.object({ language: v.optional(languageSchema), projectId: v.optional(idSchema), refresh: v.optional(v.boolean()) });",
          "const skillTranslateSchema = v.object({ listId: skillIdSchema, language: languageSchema, stop: v.optional(v.boolean()) });",
          "const customSkillListSchema = v.object({ projectId: v.optional(idSchema), includeGlobal: v.optional(v.boolean()) });",
          "// 배열 칸은 v.array 로 항목을 읽지 않는다. 희소 배열의 구멍을 every 가 건너뛰는 지금 동작을 지킨다(길이 → 항목 순서).",
          "const customSkillEnginesSchema = v.custom<Array<'claude' | 'codex'>>(value => Array.isArray(value) && value.length >= 1 && value.length <= 2",
          "  && value.every(e => e === 'claude' || e === 'codex'));",
          "// projectId 는 범위가 project(또는 생략)일 때만 읽기 함수가 idSchema 로 검사한다. 'global' 이면 값이 무엇이든 무시한다.",
          "const customSkillRegisterSchema = v.object({",
          "  scope: v.optional(v.picklist(['global', 'project'])),",
          "  projectId: v.optional(v.unknown()),",
          "  sourceFolder: filePathSchema,",
          "  engines: customSkillEnginesSchema,",
          "});",
          "const customSkillSetEnabledSchema = v.object({ projectId: v.optional(idSchema), id: customSkillIdSchema, enabled: v.boolean() });",
          "const customSkillDeleteSchema = v.object({ projectId: v.optional(idSchema), id: customSkillIdSchema });",
          "const skillsOffRestoreSchema = v.object({ engine: engineSkillSchema, key: v.pipe(v.string(), v.minLength(1), v.maxLength(4096)) });",
          "const skillRefSchema = v.object({ listId: skillIdSchema, id: skillIdSchema });",
          "const skillSetOffSchema = v.object({ engine: engineSkillSchema, off: v.boolean(), language: v.optional(languageSchema) });",
          "",
          "export const SKILLS_INPUTS = {",
          "  'skills-list': r => {",
          "    if (!fits(skillsListSchema, r)) return undefined;",
          "    return { kind: 'skills-list', ...(r.projectId !== undefined ? { projectId: r.projectId as string } : {}), ...(r.refresh !== undefined ? { refresh: r.refresh as boolean } : {}),",
          "      ...(r.language !== undefined ? { language: r.language as UiLanguage } : {}) };",
          "  },",
          "  'skill-translate-plan': r => {",
          "    if (!fits(skillTranslateSchema, r)) return undefined;",
          "    return { kind: 'skill-translate-plan', listId: r.listId as string, language: r.language as 'ko' | 'en' };",
          "  },",
          "  'skill-translate-run': r => {",
          "    if (!fits(skillTranslateSchema, r)) return undefined;",
          "    // 대상·지문은 틀리면 요청을 거절하지 않고 버린다.",
          "    const asked = r.target as Record<string, unknown> | undefined;",
          "    const target = asked && typeof asked === 'object' && ENGINE_IDS.includes(asked.engine as EngineId) && typeof asked.model === 'string' && asked.model.length <= TRANSLATE_TARGET_TEXT_MAX",
          "      && (asked.effort === undefined || (typeof asked.effort === 'string' && asked.effort.length <= TRANSLATE_TARGET_TEXT_MAX))",
          "      && (asked.account === undefined || (typeof asked.account === 'string' && asked.account.length <= TRANSLATE_TARGET_TEXT_MAX))",
          "      ? { engine: asked.engine as EngineId, model: asked.model, ...(asked.effort !== undefined ? { effort: asked.effort as string } : {}), ...(asked.account !== undefined ? { account: asked.account as string } : {}) } : undefined;",
          "    const fingerprint = typeof r.fingerprint === 'string' && r.fingerprint.length <= 800 ? r.fingerprint : undefined;",
          "    return { kind: 'skill-translate-run', listId: r.listId as string, language: r.language as 'ko' | 'en', ...(r.stop === true ? { stop: true as const } : {}), ...(target ? { target } : {}),",
          "      ...(fingerprint !== undefined ? { fingerprint } : {}) };",
          "  },",
          "  'lair-custom-skills-list': r => {",
          "    if (!fits(customSkillListSchema, r)) return undefined;",
          "    // 전역을 모르는 옛 화면·폰은 includeGlobal 을 보내지 않는다. 프로젝트 번호도 includeGlobal:true 도 없으면 무엇을 읽을지 알 수 없어 거절한다.",
          "    if (r.projectId === undefined && r.includeGlobal !== true) return undefined;",
          "    return { kind: 'lair-custom-skills-list', ...(r.projectId !== undefined ? { projectId: r.projectId as string } : {}), ...(r.includeGlobal !== undefined ? { includeGlobal: r.includeGlobal as boolean } : {}) };",
          "  },",
          "  'lair-custom-skill-register': r => {",
          "    if (!fits(customSkillRegisterSchema, r)) return undefined;",
          "    const global = r.scope === 'global';",
          "    // scope 를 생략하거나 'project' 면 projectId 가 필수다. 'global' 은 projectId 를 받아도 버린다.",
          "    if (!global && !fits(idSchema, r.projectId)) return undefined;",
          "    return { kind: 'lair-custom-skill-register', ...(r.scope !== undefined ? { scope: r.scope as 'global' | 'project' } : {}), ...(global ? {} : { projectId: r.projectId as string }),",
          "      sourceFolder: r.sourceFolder as string, engines: r.engines as Array<'claude' | 'codex'> };",
          "  },",
          "  'lair-custom-skill-set-enabled': r => {",
          "    if (!fits(customSkillSetEnabledSchema, r)) return undefined;",
          "    return { kind: 'lair-custom-skill-set-enabled', ...(r.projectId !== undefined ? { projectId: r.projectId as string } : {}), id: r.id as string, enabled: r.enabled as boolean };",
          "  },",
          "  'lair-custom-skill-delete': r => {",
          "    if (!fits(customSkillDeleteSchema, r)) return undefined;",
          "    return { kind: 'lair-custom-skill-delete', ...(r.projectId !== undefined ? { projectId: r.projectId as string } : {}), id: r.id as string };",
          "  },",
          "  'skills-off-list': () => ({ kind: 'skills-off-list' }),",
          "  'skills-off-restore': r => {",
          "    if (!fits(skillsOffRestoreSchema, r)) return undefined;",
          "    return { kind: 'skills-off-restore', engine: r.engine as SkillEngine, key: r.key as string };",
          "  },",
          "  'skill-read': r => {",
          "    if (!fits(skillRefSchema, r)) return undefined;",
          "    return { kind: 'skill-read', listId: r.listId as string, id: r.id as string };",
          "  },",
          "  // 읽기와 같은 공통 조건 뒤 끄기만 engine·off·language 를 더 본다.",
          "  'skill-set-off': r => {",
          "    if (!fits(skillRefSchema, r)) return undefined;",
          "    if (!fits(skillSetOffSchema, r)) return undefined;",
          "    return { kind: 'skill-set-off', listId: r.listId as string, id: r.id as string, engine: r.engine as SkillEngine, off: r.off as boolean,",
          "      ...(r.language !== undefined ? { language: r.language as UiLanguage } : {}) };",
          "  },",
          "} satisfies InputReaders<SkillKind>;"
        ]
      ]
    ]
  ],
  [
    "src/backend/inputs/session-list.ts",
    [
      [
        1,
        [
          "// 대화 목록·대기열·읽음·삭제 앱 요청 입력 검사 12종(docs/notes/refactor-phase3-input-2026-10-16.md 3-1d). 스키마는 모양 판정(fits)에만 쓰고 반환 객체는 읽기 함수가 만든다.",
          "import * as v from 'valibot';",
          "import { readRecordScope } from '../session-record-view';",
          "import { TEXT_MAX, fits, idSchema, sessionSchema, type InputReaders } from './common';",
          "",
          "type SessionListInputKind = 'snapshot' | 'queue-edit' | 'queue-cancel' | 'queue-send' | 'queue-resume' | 'queue-clear' | 'mark-seen'",
          "  | 'mark-all-seen' | 'delete-session' | 'undo-delete-session' | 'end-temporary';",
          "",
          "const snapshotSchema = v.object({",
          "  sessionId: v.optional(idSchema),",
          "  turnLimit: v.optional(v.custom<number>(value => Number.isInteger(value) && (value as number) >= 1 && (value as number) <= 100_000)),",
          "});",
          "const queueEditSchema = v.object({ sessionId: idSchema, itemId: idSchema, text: v.pipe(v.string(), v.maxLength(TEXT_MAX)) });",
          "const queueItemSchema = v.object({ sessionId: idSchema, itemId: idSchema });",
          "const markSeenSchema = v.object({",
          "  sessionId: idSchema,",
          "  through: v.pipe(v.string(), v.maxLength(40), v.check(value => Number.isFinite(Date.parse(value)))),",
          "});",
          "const endTemporarySchema = v.object({ sessionId: idSchema, stop: v.optional(v.literal(true)) });",
          "",
          "export const SESSION_LIST_INPUTS = {",
          "  'snapshot': r => {",
          "    if (!fits(snapshotSchema, r)) return undefined;",
          "    const recordScope = readRecordScope(r.recordScope);",
          "    return { kind: 'snapshot', ...(r.sessionId ? { sessionId: r.sessionId as string } : {}), ...(r.turnLimit ? { turnLimit: r.turnLimit as number } : {}),",
          "      // 위임·압축 범위 요청(B-667). 'view'·앞 구간 객체만 인정하고 다른 값은 없는 것으로 본다(거절하지 않는다).",
          "      ...(recordScope ? { recordScope } : {}) };",
          "  },",
          "  'queue-edit': r => {",
          "    if (!fits(queueEditSchema, r)) return undefined;",
          "    return { kind: 'queue-edit', sessionId: r.sessionId as string, itemId: r.itemId as string, text: r.text as string };",
          "  },",
          "  'queue-cancel': r => {",
          "    if (!fits(queueItemSchema, r)) return undefined;",
          "    return { kind: r.kind as 'queue-cancel', sessionId: r.sessionId as string, itemId: r.itemId as string };",
          "  },",
          "  'queue-send': r => {",
          "    if (!fits(queueItemSchema, r)) return undefined;",
          "    return { kind: r.kind as 'queue-send', sessionId: r.sessionId as string, itemId: r.itemId as string };",
          "  },",
          "  'queue-resume': r => {",
          "    if (!fits(sessionSchema, r)) return undefined;",
          "    return { kind: r.kind as 'queue-resume', sessionId: r.sessionId as string };",
          "  },",
          "  'queue-clear': r => {",
          "    if (!fits(sessionSchema, r)) return undefined;",
          "    return { kind: r.kind as 'queue-clear', sessionId: r.sessionId as string };",
          "  },",
          "  'mark-seen': r => {",
          "    if (!fits(markSeenSchema, r)) return undefined;",
          "    return { kind: 'mark-seen', sessionId: r.sessionId as string, through: r.through as string };",
          "  },",
          "  'mark-all-seen': () => ({ kind: 'mark-all-seen' }),",
          "  'delete-session': r => {",
          "    if (!fits(sessionSchema, r)) return undefined;",
          "    return { kind: 'delete-session', sessionId: r.sessionId as string };",
          "  },",
          "  'undo-delete-session': r => {",
          "    if (!fits(sessionSchema, r)) return undefined;",
          "    return { kind: 'undo-delete-session', sessionId: r.sessionId as string };",
          "  },",
          "  'end-temporary': r => {",
          "    if (!fits(endTemporarySchema, r)) return undefined;",
          "    return { kind: 'end-temporary', sessionId: r.sessionId as string, ...(r.stop ? { stop: true as const } : {}) };",
          "  },",
          "} satisfies InputReaders<SessionListInputKind>;"
        ]
      ]
    ]
  ]
];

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

function oracle(lair) {
  const source = pinned.flatMap(([path, blocks]) => {
    const lines = readFileSync(join(lair, path), 'utf8').split(/\r?\n/);
    return blocks.flatMap(([start, expected]) => expected.map((line, i) => {
      assert.equal(lines[start + i - 1], line, path + ':' + (start + i));
      return line;
    }));
  }).join('\n')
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
    '\nreturn { SKILLS_INPUTS, SESSION_LIST_INPUTS, ENGINE_IDS, ENGINE_SKILLS, readRecordScope,' +
    ' skillIdSchema, customSkillIdSchema, customSkillEnginesSchema, snapshotSchema, markSeenSchema };')(v);
}

const str = value => string(value) ? value : '';
const strType = value => value === undefined ? 0 : string(value) ? 1 : 2;
const boolType = value => value === undefined ? 0 : value === false ? 1 : value === true ? 2 : 3;
const choice = (value, choices) => value === undefined ? 0 : choices.includes(value) ? choices.indexOf(value) + 1 : -1;
const finiteDate = value => string(value) && Number.isFinite(Date.parse(value));
const number = value => [Number.isInteger(value), Number.isSafeInteger(value) ? value : 0];

function engines(value) {
  if (!Array.isArray(value)) return [false, 0, 0];
  if (value.length < 1 || value.length > 2) return [true, value.length, 0];
  const present = [];
  value.forEach(engine => present.push(str(engine)));
  return [true, value.length, present.length, ...present];
}

function target(ref, value) {
  return [object(value), ref.ENGINE_IDS.includes(value?.engine),
    strType(value?.model), str(value?.model), strType(value?.effort), str(value?.effort),
    strType(value?.account), str(value?.account)];
}

function fields(ref, op, value) {
  const r = value ?? {};
  const project = [strType(r.projectId), str(r.projectId)];
  const language = choice(r.language, ['ko', 'en']);
  const session = str(r.sessionId);
  const listId = str(r.listId);
  const skillId = str(r.id);
  const engine = ref.ENGINE_SKILLS.includes(r.engine);
  switch (op) {
    case 'skill-id-ok': case 'custom-skill-id-ok': return [str(value)];
    case 'engines-list-ok': return engines(value);
    case 'translate-target-keep': return target(ref, value);
    case 'fingerprint-keep': return [string(value), str(value)];
    case 'turn-limit-ok': return number(value);
    case 'through-ok': return [str(value), finiteDate(value)];
    case 'skills-list': return [object(value), language, ...project, boolType(r.refresh)];
    case 'skill-translate-plan': return [listId, language, boolType(r.stop)];
    case 'skill-translate-run': return [listId, language, boolType(r.stop),
      ...target(ref, r.target), string(r.fingerprint), str(r.fingerprint)];
    case 'lair-custom-skills-list': return [object(value), ...project, boolType(r.includeGlobal)];
    case 'lair-custom-skill-register': return [
      choice(r.scope, ['global', 'project']), ...project, string(r.sourceFolder), str(r.sourceFolder), ...engines(r.engines)];
    case 'lair-custom-skill-set-enabled': return [...project, skillId, boolean(r.enabled)];
    case 'lair-custom-skill-delete': return [...project, skillId];
    case 'skills-off-list': case 'mark-all-seen': return [];
    case 'skills-off-restore': return [engine, str(r.key)];
    case 'skill-read': return [listId, skillId];
    case 'skill-set-off': return [listId, skillId, engine, boolean(r.off), language];
    case 'snapshot': return [object(value), strType(r.sessionId), session,
      r.turnLimit !== undefined, ...number(r.turnLimit), ref.readRecordScope(r.recordScope) !== undefined];
    case 'queue-edit': return [session, str(r.itemId), string(r.text), str(r.text)];
    case 'queue-cancel': case 'queue-send': return [session, str(r.itemId)];
    case 'mark-seen': return [session, str(r.through), finiteDate(r.through)];
    case 'end-temporary': return [session, boolType(r.stop)];
    case 'queue-resume': case 'queue-clear': case 'delete-session': case 'undo-delete-session': return [session];
    default: throw new Error(op);
  }
}

const ID = 'abcdef00-1234-abcd-5678-0123456789ab';
function expected(ref, op, value) {
  const translate = () => ref.SKILLS_INPUTS['skill-translate-run']({
    listId: 'list', language: 'ko', target: value, fingerprint: value,
  });
  switch (op) {
    case 'skill-id-ok': return v.is(ref.skillIdSchema, value);
    case 'custom-skill-id-ok': return v.is(ref.customSkillIdSchema, value);
    case 'engines-list-ok': return v.is(ref.customSkillEnginesSchema, value);
    case 'translate-target-keep': return translate().target !== undefined;
    case 'fingerprint-keep': return translate().fingerprint !== undefined;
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

function assemble(ref, kind, r, code) {
  if (kind.endsWith('-ok') || kind.endsWith('-keep')) return code;
  if (code === 0) return undefined;
  const out = { kind };
  const take = (...keys) => {
    for (const key of keys) if (r[key] !== undefined || key === 'kind') out[key] = r[key];
  };
  if (kind === 'skill-translate-run') {
    if (!Number.isInteger(code) || code < 1 || code > 8) return code;
    const flags = code - 1;
    take('listId', 'language');
    if (flags & 1) out.stop = true;
    if (flags & 2) {
      out.target = { engine: r.target?.engine, model: r.target?.model };
      for (const key of ['effort', 'account']) {
        if (r.target?.[key] !== undefined) out.target[key] = r.target[key];
      }
    }
    if (flags & 4) out.fingerprint = r.fingerprint;
  } else if (kind === 'lair-custom-skill-register') {
    if (![1, 2, 3].includes(code)) return code;
    if (code === 2) out.scope = 'global';
    if (code === 3) out.scope = 'project';
    if (code !== 2) take('projectId');
    take('sourceFolder', 'engines');
  } else if (kind === 'snapshot') {
    if (code !== 1 && code !== 2) return code;
    take('sessionId', 'turnLimit');
    if (code === 2) out.recordScope = ref.readRecordScope(r.recordScope);
  } else if (kind === 'end-temporary') {
    if (code !== 1 && code !== 2) return code;
    take('sessionId');
    if (code === 2) out.stop = true;
  } else {
    if (code !== 1) return code;
    take(...acceptedFields[kind]);
  }
  return out;
}

const [lair, fixture, ...outputs] = process.argv.slice(2);
const cases = JSON.parse(readFileSync(fixture, 'utf8'));
for (const [op, r, holes] of cases) {
  if (holes) {
    const array = op === 'engines-list-ok' ? r : r.engines;
    for (const index of holes) delete array[index];
  }
}
const ref = oracle(lair);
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
