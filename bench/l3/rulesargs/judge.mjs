import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { isAbsolute, join } from 'node:path';

const [lair, seed, count, runner, lane] = process.argv.slice(2);

// Exact 8bd72631 source lines. Unicode escapes preserve the pinned diagnostics and comments.
const excerpts = [
  ["src/shared/contracts.ts", 472, [
    "export const ENGINE_IDS: readonly EngineId[] = ['codex', 'claude', 'agy', 'grok', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor'];",
  ]],
  ["src/shared/rules-types.ts", 15, [
    "export const RULE_SCOPES: readonly RuleScope[] = ['user', 'workspace'];",
  ]],
  ["src/shared/rules-types.ts", 70, [
    "export const PROJECT_RULE_NAMES = ['CLAUDE.md', 'AGENTS.md', 'CLAUDE.local.md', '.claude/CLAUDE.md', 'AGENTS.override.md'] as const;",
  ]],
  ["src/backend/common-rules.ts", 6, [
    "export const RULES_END = '<!-- lair:rules:end -->';",
  ]],
  ["src/backend/common-rules.ts", 10, [
    "export const COMMON_RULES_LIMIT = 32 * 1024;",
  ]],
  ["src/backend/requests/rules.ts", 23, [
    "type AiReadArgs = { forAi?: true; offset?: number };",
    "const isForAi = (value: unknown): boolean => (value as { forAi?: unknown } | null | undefined)?.forAi === true;",
    "const aiReadArgs = (v: Record<string, unknown>): AiReadArgs => v.forAi === true ? { forAi: true, ...(v.offset !== undefined ? { offset: v.offset as number } : {}) } : {};",
  ]],
  ["src/backend/requests/rules.ts", 59, [
    "function memoryAction(value: unknown): MemoryAction {",
    "  const v = value !== null && typeof value === 'object' ? value as Record<string, unknown> : undefined;",
    "  if (!v || typeof v.sessionId !== 'string' || !identifier.test(v.sessionId) || typeof v.turnId !== 'string' || !identifier.test(v.turnId)) {",
    "    throw new WireError(wire('wireWork.rules.reqMemory'), '\uae30\uc5b5 \uc694\uccad\uc744 \ud655\uc778\ud560 \uc218 \uc5c6\uc5b4.');",
    "  }",
    "  const base = { sessionId: v.sessionId, turnId: v.turnId };",
    "  if (v.kind === 'list') return { kind: 'list', ...base };",
    "  if (typeof v.name !== 'string' || !memoryFileName(v.name)) throw new WireError(wire('wireWork.rules.reqMemoryName'), '\uae30\uc5b5 \ud30c\uc77c \uc774\ub984\uc744 \ud655\uc778\ud560 \uc218 \uc5c6\uc5b4.');",
    "  if (v.kind === 'read') return { kind: 'read', ...base, name: v.name, ...aiReadArgs(v), ...(v.forAi === true && typeof v.version === 'string' ? { version: v.version } : {}) };",
    "  if (typeof v.version !== 'string' || !/^[a-f\\d]{64}$/.test(v.version)) throw new WireError(wire('wireWork.rules.reqMemoryVersion'), '\uae30\uc5b5 \ud30c\uc77c\uc758 \ubc84\uc804\uc744 \ud655\uc778\ud560 \uc218 \uc5c6\uc5b4.');",
    "  if (v.kind === 'forget') return { kind: 'forget', ...base, name: v.name, version: v.version };",
    "  if (v.kind === 'write' && typeof v.text === 'string' && v.text.length <= 2 * 1024 * 1024) return { kind: 'write', ...base, name: v.name, version: v.version, text: v.text };",
    "  throw new WireError(wire('wireWork.rules.reqMemory'), '\uae30\uc5b5 \uc694\uccad\uc744 \ud655\uc778\ud560 \uc218 \uc5c6\uc5b4.');",
    "}",
  ]],
  ["src/backend/requests/rules.ts", 75, [
    "function projectRulesAction(value: unknown): ProjectRulesAction & AiReadArgs {",
    "  const v = value !== null && typeof value === 'object' ? value as Record<string, unknown> : undefined;",
    "  if (!v || typeof v.projectId !== 'string' || !identifier.test(v.projectId)) throw new WireError(wire('wireWork.rules.reqProject'), '\ud504\ub85c\uc81d\ud2b8 \uc9c0\uc2dc \uc694\uccad\uc744 \ud655\uc778\ud560 \uc218 \uc5c6\uc5b4.');",
    "  if (v.kind === 'list') return { kind: 'list', projectId: v.projectId, ...aiReadArgs(v) };",
    "  if (!PROJECT_RULE_NAMES.includes(v.name as ProjectRuleName)) throw new WireError(wire('wireWork.rules.reqProjectName'), '\uc9c0\uc2dc \ud30c\uc77c \uc774\ub984\uc744 \ud655\uc778\ud560 \uc218 \uc5c6\uc5b4.');",
    "  const name = v.name as ProjectRuleName;",
    "  if (v.kind === 'read') return { kind: 'read', projectId: v.projectId, name, ...aiReadArgs(v), ...(v.forAi === true && typeof v.version === 'string' ? { version: v.version } : {}) };",
    "  if (v.kind === 'write' && typeof v.version === 'string' && /^[a-f\\d]{64}$/.test(v.version) && typeof v.text === 'string' && v.text.length <= 2 * 1024 * 1024) {",
    "    return { kind: 'write', projectId: v.projectId, name, version: v.version, text: v.text };",
    "  }",
    "  throw new WireError(wire('wireWork.rules.reqProject'), '\ud504\ub85c\uc81d\ud2b8 \uc9c0\uc2dc \uc694\uccad\uc744 \ud655\uc778\ud560 \uc218 \uc5c6\uc5b4.');",
    "}",
  ]],
  ["src/backend/requests/rules.ts", 95, [
    "function commonRulesAction(value: unknown): Exclude<CommonRulesAction, { kind: 'read' }> | (Extract<CommonRulesAction, { kind: 'read' }> & { scope?: RuleScope }) {",
    "  const v = value !== null && typeof value === 'object' ? value as Record<string, unknown> : undefined;",
    "  if (v?.kind === 'read') {",
    "    // \ubc94\uc704 \ud558\ub098 \uace0\ub974\uae30\uc640 \ubcf8\ubb38 \uc704\uce58\ub294 AI \uacbd\ub85c\ub9cc \ubcf8\ub2e4. \ud654\uba74\u00b7\uc6f9\u00b7\ud3f0 \uc77d\uae30\ub294 \ub2e4\ub978 \uce78\uc744 \ubcf4\uc9c0 \uc54a\ub294\ub2e4.",
    "    if (v.forAi !== true) return { kind: 'read' };",
    "    if (v.scope !== undefined && !RULE_SCOPES.includes(v.scope as RuleScope)) throw new WireError(wire('wireWork.rules.reqCommon'));",
    "    return { kind: 'read', ...aiReadArgs(v), ...(v.scope !== undefined ? { scope: v.scope as RuleScope } : {}),",
    "      ...(typeof v.revision === 'number' && Number.isSafeInteger(v.revision) && v.revision >= 0 ? { revision: v.revision } : {}) };",
    "  }",
    "  if (!v || !RULE_SCOPES.includes(v.scope as RuleScope)) throw new WireError(wire('wireWork.rules.reqCommon'), '\uacf5\ud1b5 \uaddc\uce59 \uc694\uccad\uc744 \ud655\uc778\ud560 \uc218 \uc5c6\uc5b4.');",
    "  const scope = v.scope as RuleScope;",
    "  if (v.kind === 'save') {",
    "    if (typeof v.text !== 'string' || Buffer.byteLength(v.text, 'utf8') > COMMON_RULES_LIMIT) throw new WireError(wire('wireWork.rules.reqCommonSize'), '\uacf5\ud1b5 \uaddc\uce59\uc740 32 KiB\uae4c\uc9c0 \uc801\uc744 \uc218 \uc788\uc5b4.');",
    "    if (v.text.includes(RULES_END) || /<!--\\s*lair:rules:start/.test(v.text)) throw new WireError(wire('wireWork.rules.reqCommonMarker'), '\uacf5\ud1b5 \uaddc\uce59 \uae00\uc5d0\ub294 \uad6c\uc5ed \ud45c\uc2dd\uc744 \ub123\uc744 \uc218 \uc5c6\uc5b4.');",
    "    if (!Array.isArray(v.engines) || v.engines.some(engine => !ENGINE_IDS.includes(engine as EngineId))) throw new WireError(wire('wireWork.rules.reqCommonEngines'), '\uc801\uc6a9\ud560 \uc5d4\uc9c4\uc744 \ud655\uc778\ud560 \uc218 \uc5c6\uc5b4.');",
    "    const consent = v.consent === undefined ? [] : v.consent;",
    "    if (!Array.isArray(consent) || consent.length > 8 || consent.some(path => typeof path !== 'string' || !isAbsolute(path) || path.length > 4096)) {",
    "      throw new WireError(wire('wireWork.rules.reqCommonConsent'), '\ucc98\uc74c \uc4f0\uae30 \ud5c8\ub77d\uc744 \ud655\uc778\ud560 \uc218 \uc5c6\uc5b4.');",
    "    }",
    "    return { kind: 'save', scope, text: v.text, engines: ENGINE_IDS.filter(engine => (v.engines as unknown[]).includes(engine)), consent: consent as string[],",
    "      expectedRevision: expectedRevisionOf(v.expectedRevision) };",
    "  }",
    "  if (v.kind === 'resolve' && typeof v.path === 'string' && isAbsolute(v.path) && (v.mode === 'restore' || v.mode === 'adopt')) {",
    "    return { kind: 'resolve', scope, path: v.path, mode: v.mode, expectedRevision: expectedRevisionOf(v.expectedRevision) };",
    "  }",
    "  throw new WireError(wire('wireWork.rules.reqCommon'), '\uacf5\ud1b5 \uaddc\uce59 \uc694\uccad\uc744 \ud655\uc778\ud560 \uc218 \uc5c6\uc5b4.');",
    "}",
  ]],
  ["src/backend/requests/rules.ts", 124, [
    "function expectedRevisionOf(value: unknown): number | null {",
    "  if (value === null) return null;",
    "  if (typeof value === 'number' && Number.isSafeInteger(value) && value >= 0) return value;",
    "  throw new WireError(wire('wireWork.rules.revisionRequired'), /* i18n-keep: AI \uc6a9 */ 'expectedRevision \uc774 \uc5c6\uc5b4. common-rules.read \ub85c \uadf8 \ubc94\uc704\uc758 revision \uc744 \uc77d\uace0 expectedRevision \uc73c\ub85c \ubcf4\ub0b4.', 'rules-revision-required');",
    "}",
  ]],
];


const sources = new Map();
const lairCopy = excerpts.map(([file, firstLine, lines]) => {
  if (!sources.has(file)) {
    sources.set(file, readFileSync(join(lair, file), 'utf8').split(/\r?\n/));
  }
  lines.forEach((line, i) => assert.equal(sources.get(file)[firstLine + i - 1], line, file + ':' + (firstLine + i)));
  return lines.join('\n');
}).join('\n');

class WireError extends Error {
  constructor(key, message) {
    super(message);
    this.key = key;
  }
}
const wire = key => key;
// Host dependencies from requests/common.ts and files.ts at 8bd72631.
const identifier = /^[a-f\d]{8}-[a-f\d]{4}-[a-f\d]{4}-[a-f\d]{4}-[a-f\d]{12}$/i;
function memoryFileName(name) {
  return typeof name === 'string' && name.length <= 255 && /\.md$/i.test(name) && !name.startsWith('.') && !/[/\\\u0000-\u001f]/.test(name);
}
const { isForAi, aiReadArgs, memoryAction, projectRulesAction, commonRulesAction, expectedRevisionOf,
  PROJECT_RULE_NAMES, RULE_SCOPES, ENGINE_IDS, RULES_END, COMMON_RULES_LIMIT } = new Function(
  'WireError', 'wire', 'identifier', 'memoryFileName', 'isAbsolute',
  stripTypeScriptTypes(lairCopy.replace(/^export /gm, ''), { mode: 'strip' }) +
  '\nreturn { isForAi, aiReadArgs, memoryAction, projectRulesAction, commonRulesAction, expectedRevisionOf,' +
  ' PROJECT_RULE_NAMES, RULE_SCOPES, ENGINE_IDS, RULES_END, COMMON_RULES_LIMIT };',
)(WireError, wire, identifier, memoryFileName, isAbsolute);

const revisionKey = 'revisionRequired';
const errors = {
  memory: ['reqMemory', 'reqMemoryName', 'reqMemoryVersion'],
  project: ['reqProject', 'reqProjectName'],
  common: ['reqCommon', 'reqCommonSize', 'reqCommonMarker', 'reqCommonEngines', 'reqCommonConsent', revisionKey],
};
const error = key => ({ error: 'wireWork.rules.' + key });
function capture(call) {
  try { return call(); } catch (e) {
    if (!(e instanceof WireError)) throw e;
    return { error: e.key };
  }
}

function revision(value) {
  if (value === null) return [1, 0];
  if (Number.isInteger(value)) {
    const int = BigInt(value);
    if (-(1n << 63n) <= int && int < (1n << 63n)) return [2, int];
  }
  return [0, 0];
}
function rebuildRevision(code, raw) {
  if (code === -1) return null;
  assert.ok(code >= 0 && Number.isSafeInteger(code));
  return code === 0 && Object.is(raw, -0) ? -0 : code;
}
const hex = text => Buffer.from(typeof text === 'string' ? text : '').toString('hex');
const field = value => typeof value === 'boolean' ? Number(value) : value;
const row = (...values) => values.map(field).join('\t');
const validId = value => typeof value === 'string' && identifier.test(value);
const pathOk = value => typeof value === 'string' && isAbsolute(value);
function ai(bits) {
  assert.ok([0, 1, 3].includes(bits));
  return { ...(bits & 1 ? { forAi: true } : {}), ...(bits & 2 ? { offset: undefined } : {}) };
}
function readFields(bits, raw) {
  const out = ai(bits & 3);
  if (bits & 2) out.offset = raw.offset;
  if (bits & 4) out.version = raw.version;
  return out;
}

const cases = [];
function add(label, input, expected, decode = Number) {
  cases.push({ label, input, expected, decode });
}
function request(domain, raw, label) {
  const v = raw !== null && typeof raw === 'object' ? raw : {};
  const forAi = isForAi(v);
  const offset = v.offset !== undefined;
  const expected = capture(() => ({
    memory: memoryAction, project: projectRulesAction, common: commonRulesAction,
  })[domain](raw));
  const kinds = {
    memory: ['list', 'read', 'write', 'forget'],
    project: ['list', 'read', 'write'],
    common: ['read', 'save', 'resolve'],
  };
  const kind = kinds[domain].indexOf(v.kind);
  const textIsStr = typeof v.text === 'string';
  let input;
  if (domain === 'common') {
    const scope = v.scope === undefined ? 0 : RULE_SCOPES.includes(v.scope) ? 1 : 2;
    const engineCodes = Array.isArray(v.engines) ? v.engines.map(e => ENGINE_IDS.indexOf(e)) : [];
    const consentState = v.consent === undefined ? 0 : Array.isArray(v.consent) ? 1 : 2;
    const consent = consentState === 1 ? v.consent.map(p => pathOk(p) ? p.length : -1) : [];
    input = row(domain, kind, forAi, offset, scope, ...revision(v.revision), textIsStr, hex(v.text),
      Array.isArray(v.engines), engineCodes, consentState, consent, pathOk(v.path),
      v.mode === 'restore' || v.mode === 'adopt', ...revision(v.expectedRevision));
  } else {
    const memory = domain === 'memory';
    input = row(domain, memory ? validId(v.sessionId) && validId(v.turnId) : validId(v.projectId), kind,
      memory ? memoryFileName(v.name) : PROJECT_RULE_NAMES.indexOf(v.name), forAi, offset,
      hex(v.version), typeof v.version === 'string', textIsStr, textIsStr ? v.text.length : 0);
  }

  add(domain + '/' + label, input, expected, answer => {
    assert.match(answer, /^-?\d+(?:,-?\d+){0,2}$/);
    const [code, value, saveRevision] = answer.split(',').map(Number);
    if (code < 0) {
      assert.ok(errors[domain][-code - 1]);
      return error(errors[domain][-code - 1]);
    }
    if (domain === 'common') {
      if (code === 0) return { kind: 'read' };
      if (code >= 8 && code <= 15) return { kind: 'read', forAi: true,
        ...(code & 1 ? { offset: v.offset } : {}), ...(code & 2 ? { scope: v.scope } : {}),
        ...(code & 4 ? { revision: v.revision } : {}) };
      if (code === 16) {
        assert.ok(Number.isInteger(value) && 0 <= value && value < 1024);
        return { kind: 'save', scope: v.scope, text: v.text,
          engines: ENGINE_IDS.filter((_, i) => value & (1 << i)),
          consent: v.consent === undefined ? [] : v.consent,
          expectedRevision: rebuildRevision(saveRevision, v.expectedRevision) };
      }
      assert.equal(code, 24);
      return { kind: 'resolve', scope: v.scope, path: v.path, mode: v.mode,
        expectedRevision: rebuildRevision(value, v.expectedRevision) };
    }
    const memory = domain === 'memory';
    const base = memory ? { sessionId: v.sessionId, turnId: v.turnId } : { projectId: v.projectId };
    if (code < 8) {
      if (memory) assert.equal(code, 0);
      return { kind: 'list', ...base, ...readFields(code, v) };
    }
    if (code < 16) {
      assert.ok([8, 9, 11, 13, 15].includes(code));
      return { kind: 'read', ...base, name: v.name, ...readFields(code - 8, v) };
    }
    if (memory && code === 16) return { kind: 'forget', ...base, name: v.name, version: v.version };
    assert.equal(code, memory ? 24 : 16);
    return { kind: 'write', ...base, name: v.name, version: v.version, text: v.text };
  });
}

const version = '0123456789abcdef'.repeat(4);
const id = 'abcdef12-1234-1234-1234-abcdef123456';
const memory = { kind: 'write', sessionId: id, turnId: id, name: 'notes.md', version, text: '' };
const project = { kind: 'write', projectId: id, name: PROJECT_RULE_NAMES[0], version, text: '' };
const common = { kind: 'save', scope: RULE_SCOPES[0], text: '', engines: [], expectedRevision: null };
const resolve = { kind: 'resolve', scope: RULE_SCOPES[1], path: '/rules', mode: 'restore', expectedRevision: null };
const revisions = [undefined, null, -0, 0, 1.5, -1, 42, 2 ** 53 - 1, 2 ** 53, 2 ** 63,
  -(2 ** 63), Infinity, NaN, '1', {}, false];
const whitespace = [
  ...Array.from({ length: 5 }, (_, i) => String.fromCodePoint(9 + i)), ' ', '\u00a0', '\u1680',
  ...Array.from({ length: 11 }, (_, i) => String.fromCodePoint(0x2000 + i)),
  '\u2028', '\u2029', '\u202f', '\u205f', '\u3000', '\ufeff',
];

for (const v of ['', version, version.slice(1), version + '0', version + '\n', 'F' + version.slice(1),
  'é' + version.slice(2), 'g' + version.slice(1)]) {
  add('version', row('V', hex(v)), /^[a-f\d]{64}$/.test(v), answer => {
    assert.ok(answer === 'true' || answer === 'false');
    return answer === 'true';
  });
  request('memory', { ...memory, version: v }, 'version');
  request('project', { ...project, version: v }, 'version');
}
for (const text of ['', RULES_END, '<!--', '<!--lair:rules:star', '<!-- LAIR:rules:start',
  '<!--  lair:rules:end -->', '<!--\u0085lair:rules:start', '<!--\u180elair:rules:start',
  '<!--\u200blair:rules:start', '<<!--lair:rules:start', '<!--lair:rules:startSuffix',
  ...['', ...whitespace, whitespace.join('')].map(w => 'é<!--' + w + 'lair:rules:start')]) {
  add('marker/' + JSON.stringify(text), row('M', hex(text)), text.includes(RULES_END) || /<!--\s*lair:rules:start/.test(text),
    answer => {
      assert.ok(answer === 'true' || answer === 'false');
      return answer === 'true';
    });
  request('common', { ...common, text, engines: [false], consent: null, expectedRevision: undefined }, 'marker precedence');
}
for (const value of revisions) {
  const expected = capture(() => expectedRevisionOf(value));
  add('revision', row('R', ...revision(value)), expected === null ? -1 : typeof expected === 'number' ? expected || 0 : -2);
  request('common', { ...common, expectedRevision: value }, 'save revision');
  request('common', { ...resolve, expectedRevision: value }, 'resolve revision');
  for (const scope of [undefined, ...RULE_SCOPES, null, 'unknown']) {
    request('common', { kind: 'read', forAi: true, offset: null, scope, revision: value }, 'read revision and scope');
  }
}
for (const domain of ['memory', 'project', 'common']) {
  for (const raw of [undefined, null, '', 1, false, [], {}, { kind: 'read' }]) request(domain, raw, 'unknown input');
}
for (const forAi of [undefined, true, false, 'true', 1]) {
  for (const offset of [undefined, -0, null, false, 'raw']) {
    const expected = aiReadArgs({ forAi, offset });
    add('ai args', row('A', isForAi({ forAi }), offset !== undefined), expected, answer => {
      assert.ok([0, 1, 3].includes(Number(answer)));
      return readFields(Number(answer), { offset });
    });
    for (const [domain, base] of [['memory', memory], ['project', project]]) {
      for (const kind of ['list', 'read']) {
        for (const v of [undefined, '', 'unvalidated read version', false]) {
          request(domain, { ...base, kind, forAi, offset, version: v }, 'read or list fields');
        }
      }
    }
    request('common', { kind: 'read', forAi, offset, scope: null }, 'scope ignored outside AI');
  }
}
for (const text of ['x'.repeat(2097152), 'x'.repeat(2097153), '😀'.repeat(1048576), '😀'.repeat(1048576) + 'x']) {
  request('memory', { ...memory, text }, 'UTF-16 limit');
  request('project', { ...project, text }, 'UTF-16 limit');
}
for (const text of ['x'.repeat(COMMON_RULES_LIMIT), 'é'.repeat(COMMON_RULES_LIMIT / 2)]) {
  request('common', { ...common, text }, 'UTF-8 limit');
  request('common', { ...common, text: '<' + text, engines: null }, 'UTF-8 limit plus one');
}
for (const engines of [[], ENGINE_IDS, [...ENGINE_IDS].reverse(), [ENGINE_IDS[9], ENGINE_IDS[0], ENGINE_IDS[9]],
  [ENGINE_IDS[8]], [null, ENGINE_IDS[1], 'unknown'], null, 'codex']) {
  request('common', { ...common, engines }, 'engine order and validity');
  request('common', { ...common, engines, consent: null, expectedRevision: undefined }, 'engine precedence');
  if (Array.isArray(engines)) {
    const mask = ENGINE_IDS.reduce((bits, name, i) => bits + (engines.includes(name) ? 1 << i : 0), 0);
    add('engine mask', row('E', engines.map(e => ENGINE_IDS.indexOf(e))), mask);
  }
}
for (const consent of [undefined, null, {}, [], Array(8).fill('/ok'), Array(9).fill('/ok'),
  ['/' + '😀'.repeat(2047) + 'a'], ['/' + '😀'.repeat(2048)], ['relative'], [17]]) {
  request('common', { ...common, consent }, 'consent boundary');
  request('common', { ...common, consent, expectedRevision: undefined }, 'consent precedence');
}
for (const name of [...PROJECT_RULE_NAMES, 'unknown.md', null]) request('project', { ...project, name }, 'name');
for (const patch of [{ name: '.hidden.md', version: false }, { sessionId: false, name: null },
  { kind: 'forget', text: false }, { kind: '?', version: null }, { kind: '?', text: false },
  { kind: 'list', name: null, version: false }]) request('memory', { ...memory, ...patch }, 'check order');
for (const patch of [{ path: 'relative' }, { path: null }, { mode: 'adopt' }, { mode: 'unknown' }, { scope: undefined }]) {
  request('common', { ...resolve, ...patch }, 'resolve flags');
}

// LMAPKJ-C1: this request is intentionally exercised only in Node.
assert.deepStrictEqual(commonRulesAction({ ...common, text: '\ud800' }),
  { ...common, text: '\ud800', consent: [] });

let state = Number(seed) >>> 0;
function pick(values) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return values[(state >>> 8) % values.length];
}
for (let i = 0; i < Number(count); i++) {
  const [domain, base] = pick([['memory', memory], ['project', project], ['common', common], ['common', resolve]]);
  const v = { ...base };
  if (pick([true, false])) v.kind = pick(['list', 'read', 'write', 'forget', 'save', 'resolve', null]);
  if (pick([true, false])) v.version = pick([version, 12, null, 'bad']);
  if (pick([true, false])) v.name = pick([...PROJECT_RULE_NAMES, 'memory.MD', 'x/y.md', null]);
  if (pick([true, false])) v.text = pick(['é😀', '<!--\ufefflair:rules:start', RULES_END, [], null]);
  if (pick([true, false])) v.scope = pick([...RULE_SCOPES, undefined, null]);
  if (pick([true, false])) v.engines = pick([[], [pick(ENGINE_IDS), pick(ENGINE_IDS)], ['unknown'], null]);
  if (pick([true, false])) v.consent = pick([[], ['/x'], [false], 'relative']);
  v.forAi = pick([true, false, null]);
  v.offset = pick([undefined, null, -0, 17, 'offset']);
  v.revision = pick(revisions);
  v.expectedRevision = pick(revisions);
  request(domain, v, 'random ' + i);
}

if (!runner) {
  console.log(cases.length + ' fixtures generated from pinned Lair excerpts');
} else {
  assert.ok(lane === 'hand' || lane === 'pruv');
  const run = spawnSync(runner, ['cases'], {
    input: cases.map(c => c.input).join('\n') + '\n', encoding: 'utf8', maxBuffer: 32 * 1024 * 1024,
  });
  if (run.error) throw run.error;
  if (run.status !== 0) throw Error(run.stderr || 'runner failed');
  const lines = run.stdout.trimEnd().split('\n');
  assert.equal(lines.length, cases.length);
  let differences = 0;
  for (const [i, fixture] of cases.entries()) {
    const fields = lines[i].split('|');
    assert.equal(fields.length, 2);
    try {
      assert.deepStrictEqual(fixture.decode(fields[lane === 'hand' ? 0 : 1]), fixture.expected);
    } catch (e) {
      if (differences++ < 12) console.error(i, fixture.label, fields, e.message.slice(0, 350));
    }
  }
  console.log(lane + ': ' + cases.length + ' fixtures, ' + differences + ' unexplained differences');
  process.exitCode = differences ? 1 : 0;
}
