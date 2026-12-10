// Judge for Lair dc75b4738: the readers are built from the copy's lines cut by the RANGES run.py asserted
// (`<lair-dir> <ranges.json> <cases.json>`), run against a minimal Valibot stand-in. No Lair source line is kept here.
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { posix, resolve, sep, win32 } from 'node:path';
import { pathToFileURL } from 'node:url';
import { isDeepStrictEqual } from 'node:util';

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
  array: test => value => Array.isArray(value) && Array.from(value).every(test),
  minLength: n => value => value.length >= n,
  maxLength: n => value => value.length <= n,
  check: test => test,
  is: (test, value) => test(value),
};

function oracle(lair, ranges) {
  const source = ranges.flatMap(([path, first, last]) =>
    readFileSync(new URL(path, lair), 'utf8').split(/\r?\n/).slice(first - 1, last)).join('\n')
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
const isObject = value => value !== null && typeof value === 'object';
const textTag = value => value === undefined ? 0 : string(value) ? 1 : 2;
const list = value => Array.isArray(value) ? [value.length, ...Array.from(value, str)] : [0];
const syncRejection = { rejectedBySync: true };

function fields(op, r, host, absolute) {
  switch (op) {
    case 'engine-pick':
    case 'batch-id':
    case 'thread-id': return [str(r)];
    case 'engine-list': return list(r);
    case 'check-engine': return [isObject(r), textTag(r.engine), str(r.engine)];
    case 'engine-path': return [isObject(r), str(r.engine),
      r.path === undefined ? 0 : r.path === null ? 1 : string(r.path) ? 2 : 3, str(r.path)];
    case 'engine-install':
    case 'engine-update': return [str(r.engine)];
    case 'engine-install-cancel':
    case 'engine-update-cancel': return [str(r.engine), str(r.jobId)];
    case 'engine-update-all': return [isObject(r),
      r.engines === undefined ? 0 : Array.isArray(r.engines) ? 2 : 1, ...list(r.engines)];
    case 'engine-update-all-cancel': return [str(r.batchId)];
    case 'engine-import-list': return [str(r.source), str(r.folder), absolute(str(r.folder))];
    case 'engine-import-open': return [
      str(r.source), str(r.folder), absolute(str(r.folder)), str(r.thread), str(r.mode),
      r.targetAccount === undefined ? 0 : string(r.targetAccount) && host.account === true ? 1 : 2, str(r.targetAccount),
    ];
    case 'session-take-over': return [str(r.sessionId), str(r.requestId), str(r.projectPath), absolute(str(r.projectPath))];
    case 'system-resources': return [isObject(r), r.detail === undefined ? 0 : r.detail === true ? 1 : 2];
    case 'local-model-unload': return [r.provider === 'ollama', str(r.model), textTag(r.baseUrl), str(r.baseUrl)];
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

// The returned request is the host's work: the port decides accept / reject and which optional parts stay.
function assemble(op, r, got, host, syncKinds) {
  if (['engine-pick', 'engine-list', 'batch-id', 'thread-id'].includes(op)) return got;
  if (syncKinds.includes(op)) {
    if (got === 1) return host.response;
    if (got === -1) return syncRejection;
    return got === 0 ? undefined : { invalidCode: got };
  }
  if (got === null) return undefined;
  const request = { kind: op };
  switch (op) {
    case 'check-engine':
    case 'engine-update-all':
    case 'system-resources': return { ...request, ...got };
    case 'engine-path': return { ...request, engine: r.engine, path: r.path };
    case 'engine-install':
    case 'engine-update': return { ...request, ...got };
    case 'engine-install-cancel':
    case 'engine-update-cancel': return { ...request, engine: r.engine, jobId: r.jobId };
    case 'engine-update-all-cancel': return { ...request, batchId: r.batchId };
    case 'engine-import-list': return { ...request, source: r.source, folder: r.folder };
    case 'engine-import-open': return {
      ...request, source: r.source, folder: r.folder, thread: r.thread, mode: r.mode,
      ...(r.targetAccount !== undefined ? { targetAccount: r.targetAccount } : {}),
    };
    case 'session-take-over': return { ...request, sessionId: r.sessionId, requestId: r.requestId, projectPath: r.projectPath };
    case 'local-model-unload': return {
      ...request, provider: 'ollama', model: r.model, ...(got.baseUrl ? { baseUrl: r.baseUrl } : {}),
    };
    default: return request;
  }
}

const [lair, rangesPath, fixture, ...outputs] = process.argv.slice(2);
const makeOracle = oracle(pathToFileURL(resolve(lair) + sep), JSON.parse(readFileSync(rangesPath, 'utf8')));
const cases = JSON.parse(readFileSync(fixture, 'utf8'));
// JSON has no array holes: a case names them and they are cut here.
for (const [, r, host = {}] of cases) for (const i of host.holes ?? []) delete r.engines[i];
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
