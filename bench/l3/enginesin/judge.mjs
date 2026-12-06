import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { posix, resolve, sep, win32 } from 'node:path';
import { pathToFileURL } from 'node:url';
import { isDeepStrictEqual } from 'node:util';

const pinned = [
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
    "src/backend/input-limits.ts",
    [
      [
        2,
        [
          "export const ENGINE_PATH_MAX = 4096;"
        ]
      ]
    ]
  ],
  [
    "src/shared/input-limits.ts",
    [
      [
        3,
        [
          "export const PATH_MAX = 8192;"
        ]
      ]
    ]
  ],
  [
    "src/shared/requests/system-resources.ts",
    [
      [
        4,
        [
          "export const SYSTEM_RESOURCES_LIMITS = {",
          "  /** 모델 이름 글자 수(백엔드 modelSchema 의 정규식 길이와 같다). */",
          "  modelMax: 128,",
          "  /** 로컬 모델 서버 주소 글자 수. */",
          "  baseUrlMax: 2048,",
          "  /** 대화·위임 번호 글자 수(UUID 36 자에 여유). */",
          "  idMax: 64,",
          "} as const;"
        ]
      ]
    ]
  ],
  [
    "src/shared/sync-contract.ts",
    [
      [
        113,
        [
          "export const SYNC_REQUEST_KINDS: readonly SyncRequestKind[] = ['sync-probe', 'sync-create', 'sync-join', 'sync-rejoin', 'sync-unlock', 'sync-update', 'sync-passphrase', 'sync-now', 'sync-remove-device', 'sync-leave'];"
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
        22,
        [
          "const MODEL_NAME = /^[a-z\\d][a-z\\d._:/[\\]-]{0,127}$/i;"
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
          "export const idSchema = v.pipe(v.string(), v.regex(identifier));"
        ]
      ],
      [
        97,
        [
          "export const modelSchema = v.pipe(v.string(), v.regex(MODEL_NAME));"
        ]
      ],
      [
        100,
        [
          "export const engineSchema = v.picklist(ENGINE_IDS);",
          "export const accountSchema = v.custom<string>(validAccountId);",
          "/** 절대 경로 칸(문자열, PATH_MAX 이하, 절대 경로). */",
          "export const absolutePathSchema = v.custom<string>(value => typeof value === 'string' && value.length <= PATH_MAX && isAbsolute(value));"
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
    "src/backend/inputs/engines.ts",
    [
      [
        8,
        [
          "const checkEngineSchema = v.object({ engine: v.optional(engineSchema) });",
          "const engineRequestSchema = v.object({ engine: engineSchema });",
          "// 문자열 경로(4096자 이하, NUL 없음) 또는 null(되돌리기). 절대 경로인지는 다듬은 뒤 처리가 거절 응답으로 알린다.",
          "const enginePathSchema = v.object({",
          "  engine: engineSchema,",
          "  path: v.nullable(noNulTextSchema(ENGINE_PATH_MAX, true)),",
          "});",
          "const engineJobSchema = v.object({ engine: engineSchema, jobId: idSchema });",
          "// 모두 업데이트: 엔진 목록은 선택(최대 엔진 수), 취소는 일괄 번호(100자 이하).",
          "const engineUpdateAllSchema = v.object({ engines: v.optional(v.pipe(v.array(engineSchema), v.maxLength(ENGINE_IDS.length))) });",
          "const engineBatchCancelSchema = v.object({ batchId: v.pipe(v.string(), v.minLength(1), v.maxLength(100)) });",
          "",
          "export const ENGINES_INPUTS = {",
          "  'check-engine': r => {",
          "    if (!fits(checkEngineSchema, r)) return undefined;",
          "    return { kind: 'check-engine', ...(r.engine ? { engine: r.engine as EngineId } : {}) };",
          "  },",
          "  // 엔진 실행 파일 직접 지정: 엔진 ID, 문자열 경로 또는 null(되돌리기).",
          "  'engine-path': r => {",
          "    if (!fits(enginePathSchema, r)) return undefined;",
          "    return { kind: 'engine-path', engine: r.engine as EngineId, path: r.path as string | null };",
          "  },",
          "  'engine-install': r => {",
          "    if (!fits(engineRequestSchema, r)) return undefined;",
          "    return { kind: 'engine-install', engine: r.engine as EngineId };",
          "  },",
          "  'engine-install-cancel': r => {",
          "    if (!fits(engineJobSchema, r)) return undefined;",
          "    return { kind: 'engine-install-cancel', engine: r.engine as EngineId, jobId: r.jobId as string };",
          "  },",
          "  'engine-update': r => {",
          "    if (!fits(engineRequestSchema, r)) return undefined;",
          "    return { kind: 'engine-update', engine: r.engine as EngineId };",
          "  },",
          "  'engine-update-cancel': r => {",
          "    if (!fits(engineJobSchema, r)) return undefined;",
          "    return { kind: 'engine-update-cancel', engine: r.engine as EngineId, jobId: r.jobId as string };",
          "  },",
          "  'engine-update-all': r => {",
          "    if (!fits(engineUpdateAllSchema, r)) return undefined;",
          "    // 중복은 첫 번째만 남긴다.",
          "    const engines = r.engines ? [...new Set(r.engines as EngineId[])] : undefined;",
          "    return { kind: 'engine-update-all', ...(engines ? { engines } : {}) };",
          "  },",
          "  'engine-update-all-cancel': r => {",
          "    if (!fits(engineBatchCancelSchema, r)) return undefined;",
          "    return { kind: 'engine-update-all-cancel', batchId: r.batchId as string };",
          "  },",
          "  'engine-auto-update-state': () => ({ kind: 'engine-auto-update-state' }),",
          "} satisfies InputReaders<EngineKind>;"
        ]
      ]
    ]
  ],
  [
    "src/backend/inputs/engine-import.ts",
    [
      [
        8,
        [
          "const sourceSchema = v.pipe(v.string(), v.minLength(1), v.maxLength(80));",
          "const threadSchema = v.pipe(v.string(), v.minLength(1), v.maxLength(200), v.regex(/^[\\w.-]+$/));",
          "const listSchema = v.object({ source: sourceSchema, folder: absolutePathSchema });",
          "const openSchema = v.object({",
          "  source: sourceSchema, folder: absolutePathSchema, thread: threadSchema, mode: v.picklist(['fork', 'same']),",
          "  targetAccount: v.optional(accountSchema),",
          "});",
          "",
          "export const ENGINE_IMPORT_INPUTS = {",
          "  'engine-import-sources': () => ({ kind: 'engine-import-sources' }),",
          "  'engine-import-list': r => {",
          "    if (!fits(listSchema, { source: r.source, folder: r.folder })) return undefined;",
          "    return { kind: 'engine-import-list', source: r.source as string, folder: r.folder as string };",
          "  },",
          "  'engine-import-open': r => {",
          "    if (!fits(openSchema, { source: r.source, folder: r.folder, thread: r.thread, mode: r.mode, targetAccount: r.targetAccount })) return undefined;",
          "    return { kind: 'engine-import-open', source: r.source as string, folder: r.folder as string, thread: r.thread as string, mode: r.mode as 'fork' | 'same',",
          "      ...(r.targetAccount !== undefined ? { targetAccount: r.targetAccount as string } : {}) };",
          "  },",
          "} satisfies InputReaders<EngineImportInputKind>;"
        ]
      ]
    ]
  ],
  [
    "src/backend/inputs/sync.ts",
    [
      [
        7,
        [
          "const takeOverSchema = v.object({",
          "  sessionId: idSchema,",
          "  requestId: idSchema,",
          "  projectPath: absolutePathSchema,",
          "});",
          "",
          "// 동기화 요청(docs/notes/encrypted-sync-2026-10-04.md S8). 알려진 칸만 남기고, 잘못된 모양은 값을 되풀이하지 않고 거절한다(비밀 문구가 오류에 실리지 않게).",
          "const syncReaders = Object.fromEntries(",
          "  SYNC_REQUEST_KINDS.map((kind): [string, InputReader<SyncRequestKind>] => [kind, r => checkSyncRequest(r)]),",
          ") as InputReaders<SyncRequestKind>;",
          "",
          "export const SYNC_INPUTS = {",
          "  ...syncReaders,",
          "  'session-take-over': r => {",
          "    if (!fits(takeOverSchema, r)) return undefined;",
          "    return { kind: 'session-take-over', sessionId: r.sessionId as string, requestId: r.requestId as string, projectPath: r.projectPath as string };",
          "  },",
          "} satisfies InputReaders<SyncRequestKind | 'session-take-over'>;"
        ]
      ]
    ]
  ],
  [
    "src/backend/inputs/system-resources.ts",
    [
      [
        6,
        [
          "const resourcesSchema = v.object({ detail: v.optional(v.literal(true)) });",
          "const unloadSchema = v.object({ provider: v.literal('ollama'), model: modelSchema, baseUrl: v.optional(v.pipe(v.string(), v.maxLength(SYSTEM_RESOURCES_LIMITS.baseUrlMax))) });",
          "",
          "export const SYSTEM_RESOURCES_INPUTS = {",
          "  'system-resources': r => {",
          "    if (!fits(resourcesSchema, r)) return undefined;",
          "    return { kind: 'system-resources', ...(r.detail === true ? { detail: true as const } : {}) };",
          "  },",
          "  'system-resources-cleanup': () => ({ kind: 'system-resources-cleanup' }),",
          "  'local-model-unload': r => {",
          "    if (!fits(unloadSchema, r)) return undefined;",
          "    return { kind: 'local-model-unload', provider: 'ollama', model: r.model as string, ...(r.baseUrl !== undefined ? { baseUrl: r.baseUrl as string } : {}) };",
          "  },",
          "} satisfies InputReaders<SystemResourcesRequest['kind']>;"
        ]
      ]
    ]
  ]
];

const string = value => typeof value === 'string';
const v = {
  object: entries => value => value !== null && typeof value === 'object'
    && Object.entries(entries).every(([key, test]) => test(value[key])),
  string: () => string,
  pipe: (...tests) => value => tests.every(test => test(value)),
  regex: re => value => re.test(value),
  literal: expected => value => value === expected,
  picklist: choices => value => choices.includes(value),
  custom: test => test,
  optional: test => value => value === undefined || test(value),
  nullable: test => value => value === null || test(value),
  array: test => value => Array.isArray(value) && value.every(test),
  minLength: n => value => value.length >= n,
  maxLength: n => value => value.length <= n,
  check: test => test,
  is: (test, value) => test(value),
};

function oracle(lair) {
  const source = pinned.flatMap(([path, blocks]) => {
    const lines = readFileSync(new URL(path, lair), 'utf8').split(/\r?\n/);
    return blocks.flatMap(([start, expected]) => expected.map((line, i) => {
      assert.equal(lines[start + i - 1], line, path + ':' + (start + i));
      return line;
    }));
  }).join('\n')
    .replace(/^export /gm, '')
    .replace(/: readonly (?:EngineId|SyncRequestKind)\[\]/g, '')
    .replace(/\(schema: v\.GenericSchema, value: unknown\): boolean/g, '(schema, value)')
    .replace(/\(max: number, empty = false\)/g, '(max, empty = false)')
    .replace(/v\.custom<string>/g, 'v.custom')
    .replace(/: \[string, InputReader<SyncRequestKind>\]/g, '')
    .replace(/ as 'fork' \| 'same'/g, '')
    .replace(/ as string \| null/g, '')
    .replace(/ as (?:InputReaders<SyncRequestKind>|EngineId\[\]|EngineId|string|const)/g, '')
    .replace(/ satisfies InputReaders<[^>]+>/g, '');
  return new Function('v', 'isAbsolute', 'validAccountId', 'checkSyncRequest', source +
    '\nreturn { readers: { ...ENGINES_INPUTS, ...ENGINE_IMPORT_INPUTS, ...SYNC_INPUTS, ...SYSTEM_RESOURCES_INPUTS },' +
    ' engineSchema, engineUpdateAllSchema, engineBatchCancelSchema, threadSchema, SYNC_REQUEST_KINDS };');
}

const str = value => string(value) ? value : '';
const type = (value, test) => value === undefined ? 0 : test(value) ? 1 : 2;
const list = value => Array.isArray(value) ? [value.length, ...value.map(str)] : [0];
const syncRejection = { rejectedBySync: true };
const twoCodeKinds = new Set([
  'check-engine', 'engine-path', 'engine-update-all', 'engine-import-open',
  'system-resources', 'local-model-unload',
]);

function fields(op, r, host, absolute) {
  switch (op) {
    case 'engine-pick':
    case 'batch-id':
    case 'thread-id': return [str(r)];
    case 'engine-list': return list(r);
    case 'check-engine': return [type(r.engine, string), str(r.engine)];
    case 'engine-path': return [str(r.engine), r.path === null ? 2 : string(r.path) ? 1 : 0, str(r.path)];
    case 'engine-install':
    case 'engine-update': return [str(r.engine)];
    case 'engine-install-cancel':
    case 'engine-update-cancel': return [str(r.engine), str(r.jobId)];
    case 'engine-update-all': return [type(r.engines, Array.isArray), ...list(r.engines)];
    case 'engine-update-all-cancel': return [str(r.batchId)];
    case 'engine-import-list': return [str(r.source), str(r.folder), absolute(str(r.folder))];
    case 'engine-import-open': return [
      str(r.source), str(r.folder), absolute(str(r.folder)), str(r.thread),
      r.mode === 'fork' || r.mode === 'same', type(r.targetAccount, x => string(x) && host.account === true),
    ];
    case 'session-take-over': return [str(r.sessionId), str(r.requestId), str(r.projectPath), absolute(str(r.projectPath))];
    case 'system-resources': return [type(r.detail, x => x === true)];
    case 'local-model-unload': return [r.provider === 'ollama', str(r.model), type(r.baseUrl, string), str(r.baseUrl)];
    case 'engine-auto-update-state':
    case 'engine-import-sources':
    case 'system-resources-cleanup': return [];
    default:
      assert.ok(op.startsWith('sync-'), op);
      return [host.sync];
  }
}

function expected(ref, op, r) {
  switch (op) {
    case 'engine-pick': return v.is(ref.engineSchema, r);
    case 'engine-list': return v.is(ref.engineUpdateAllSchema, { engines: r });
    case 'batch-id': return v.is(ref.engineBatchCancelSchema, { batchId: r });
    case 'thread-id': return v.is(ref.threadSchema, r);
    default:
      try {
        return ref.readers[op](r);
      } catch (error) {
        if (error === syncRejection) return error;
        throw error;
      }
  }
}

function assemble(op, r, code, host, syncKinds) {
  if (['engine-pick', 'engine-list', 'batch-id', 'thread-id'].includes(op)) return code;
  if (code === 0) return undefined;
  const request = { kind: op };
  if (syncKinds.includes(op)) {
    if (code === 1) return host.response;
    if (code === -1) return syncRejection;
    return { invalidCode: code };
  }
  if (code !== 1 && (code !== 2 || !twoCodeKinds.has(op))) return { invalidCode: code };
  if (op === 'engine-path' && code === 1 && !string(r.path)) return { invalidCode: code };
  switch (op) {
    case 'check-engine': return code === 2 ? { ...request, engine: r.engine } : request;
    case 'engine-path': return { ...request, engine: r.engine, path: code === 2 ? null : r.path };
    case 'engine-install':
    case 'engine-update': return { ...request, engine: r.engine };
    case 'engine-install-cancel':
    case 'engine-update-cancel': return { ...request, engine: r.engine, jobId: r.jobId };
    case 'engine-update-all': return code === 2 ? { ...request, engines: [...new Set(r.engines)] } : request;
    case 'engine-update-all-cancel': return { ...request, batchId: r.batchId };
    case 'engine-import-list': return { ...request, source: r.source, folder: r.folder };
    case 'engine-import-open': return {
      ...request, source: r.source, folder: r.folder, thread: r.thread, mode: r.mode,
      ...(code === 2 ? { targetAccount: r.targetAccount } : {}),
    };
    case 'session-take-over': return { ...request, sessionId: r.sessionId, requestId: r.requestId, projectPath: r.projectPath };
    case 'system-resources': return code === 2 ? { ...request, detail: true } : request;
    case 'local-model-unload': return {
      ...request, provider: 'ollama', model: r.model, ...(code === 2 ? { baseUrl: r.baseUrl } : {}),
    };
    default: return request;
  }
}

const [lair, fixture, ...outputs] = process.argv.slice(2);
const makeOracle = oracle(pathToFileURL(resolve(lair) + sep));
const cases = JSON.parse(readFileSync(fixture, 'utf8'));
const absoluteFor = host => (host.platform === 'win32' ? win32 : posix).isAbsolute;
if (outputs[0] === '--wire') {
  const encode = value => string(value) ? Buffer.from(value).toString('hex') || '-' : String(Number(value));
  writeFileSync(outputs[1], cases.map(([op, r, host = {}]) =>
    [op, ...fields(op, r, host, absoluteFor(host)).map(encode)].join(' ')).join('\n') + '\n');
} else {
  const wants = cases.map(([op, r, host = {}]) => {
    const ref = makeOracle(v, absoluteFor(host), x => string(x) && host.account === true, input => {
      assert.equal(input, r);
      if (host.sync === -1) throw syncRejection;
      return host.response;
    });
    return expected(ref, op, r);
  });
  const syncKinds = makeOracle(v, posix.isAbsolute).SYNC_REQUEST_KINDS;
  console.log(JSON.stringify(outputs.map(path => {
    const lines = readFileSync(path, 'utf8').trimEnd().split('\n');
    assert.equal(lines.length, cases.length);
    const examples = [];
    let differences = 0;
    lines.forEach((line, i) => {
      const [op, r, host = {}] = cases[i];
      const got = assemble(op, r, JSON.parse(line), host, syncKinds);
      if (!isDeepStrictEqual(got, wants[i])) {
        differences++;
        if (examples.length < 8) examples.push({ i, op, want: wants[i], got });
      }
    });
    return { differences, examples };
  })));
}
