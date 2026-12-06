import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { isDeepStrictEqual } from 'node:util';

const [lair, fixture, ...outputs] = process.argv.slice(2);
const lines = fs.readFileSync(path.join(lair, 'src/backend/inputs/mcp.ts'), 'utf8').split('\n');
const pinned = fs.readFileSync(new URL('./pinned-mcp.ts.txt', import.meta.url), 'utf8').split('\n');
assert.equal(lines.length, pinned.length, 'MCP source line count');
for (const [i, line] of lines.entries()) assert.equal(line, pinned[i], 'MCP source line ' + (i + 1));

const v = {
  string: () => x => typeof x === 'string',
  boolean: () => x => typeof x === 'boolean',
  number: () => x => typeof x === 'number' && !Number.isNaN(x),
  integer: () => Number.isInteger,
  minLength: n => x => x.length >= n,
  maxLength: n => x => x.length <= n,
  minValue: n => x => x >= n,
  maxValue: n => x => x <= n,
  regex: pattern => x => pattern.test(x),
  picklist: values => x => values.includes(x),
  optional: check => x => x === undefined || check(x),
  nullable: check => x => x === null || check(x),
  check: check => check,
  custom: check => check,
  pipe: (...checks) => x => checks.every(check => check(x)),
  object: fields => x => x !== null && typeof x === 'object'
    && Object.entries(fields).every(([key, check]) => check(x[key])),
};
const common = fs.readFileSync(path.join(lair, 'src/backend/inputs/common.ts'), 'utf8').split('\n');
const commonLines = new Map([
  [94, 'export const idSchema = v.pipe(v.string(), v.regex(identifier));'],
  [100, 'export const engineSchema = v.picklist(ENGINE_IDS);'],
  [105, 'export const modeSchema = v.custom<RequestMode>(value => REQUEST_MODES.includes(value as RequestMode));'],
  [113, "export const plainObjectSchema = v.custom<Record<string, unknown>>(value => value !== null && typeof value === 'object' && !Array.isArray(value));"],
]);
for (const [n, line] of commonLines) assert.equal(common[n - 1], line, 'common.ts line ' + n);
const identifier = /^[a-f\d]{8}-[a-f\d]{4}-[a-f\d]{4}-[a-f\d]{4}-[a-f\d]{12}$/i;
const requests = fs.readFileSync(path.join(lair, 'src/backend/requests/common.ts'), 'utf8').split('\n');
assert.equal(requests[70], 'export const identifier = ' + identifier.source.replace(/^/, '/').replace(/$/, '/i;'));
const ENGINE_IDS = ['codex', 'claude', 'agy', 'grok', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor'];
const REQUEST_MODES = ['research', 'plan', 'execute'];
// The minimal pinned copy can omit contracts.ts, which supplies these host facts.
const contractsPath = path.join(lair, 'src/shared/contracts.ts');
if (fs.existsSync(contractsPath)) {
  const contracts = fs.readFileSync(contractsPath, 'utf8').split('\n');
  const assertList = (n, name, type, entries) => {
    assert.equal(contracts[n - 1], "export const " + name + ": readonly " + type
      + "[] = ['" + entries.join("', '") + "'];");
  };
  assertList(132, 'REQUEST_MODES', 'RequestMode', REQUEST_MODES);
  assertList(472, 'ENGINE_IDS', 'EngineId', ENGINE_IDS);
}
const fits = (schema, value) => schema(value);
function eraseTypes(source) {
  return source.replace(/^export /gm, '')
    .replace(/v\.custom<(?:Record<string, unknown>|RequestMode|string\[\])>/g, 'v.custom')
    .replace(/ as (?:'execute' \| 'research' \| 'plan'|'cloud' \| 'datacenter'|'linear' \| 'jira'|McpPolicy \| null|string\[\]|RequestMode|McpServerInput|UiLanguage|EngineId|McpPolicy|string|boolean|number)/g, '')
    .replace(/ satisfies InputReaders<McpInputKind>/g, '');
}
const shared = [...commonLines.values()].join('\n');
const source = lines.slice(lines.findIndex(line => line.startsWith('const MCP_URL_MAX'))).join('\n');
const readers = new Function('v', 'fits', 'identifier', 'ENGINE_IDS', 'REQUEST_MODES',
  eraseTypes(shared + '\n' + source) + '\nreturn MCP_INPUTS;')(v, fits, identifier, ENGINE_IDS, REQUEST_MODES);
assert.equal(Object.keys(readers).length, 20);

const isString = x => typeof x === 'string';
const isBool = x => typeof x === 'boolean';
const optional = (x, check) => x === undefined ? 0 : check(x) ? 1 : 2;
const plainObject = x => x !== null && typeof x === 'object' && !Array.isArray(x);
const sourceCode = x => x === 'linear' ? 1 : x === 'jira' ? 2 : 0;
const text = x => isString(x) && x !== '' ? Buffer.from(x, 'utf8').toString('hex') : '-';
const project = r => [optional(r.projectId, isString), text(r.projectId)];

function fields(kind, r) {
  switch (kind) {
    case 'set-claude-user-mcp':
    case 'set-codex-user-mcp': return [isBool(r.enabled)];
    case 'mcp-save': return [plainObject(r.server)];
    case 'set-session-mcp': return [text(r.sessionId), text(r.serverId), isBool(r.off)];
    case 'mcp-calls': {
      const integer = Number.isInteger(r.limit);
      // Clamp outside the allowed interval before crossing the i64 wire.
      return [text(r.id), optional(r.limit, x => typeof x === 'number'), integer,
        integer ? Math.max(0, Math.min(101, r.limit)) : 0];
    }
    case 'mcp-login-finish': return [text(r.id), text(r.url)];
    case 'mcp-oauth-port': return [optional(r.change, isBool)];
    case 'mcp-delete':
    case 'mcp-get':
    case 'mcp-test':
    case 'mcp-login-cancel':
    case 'mcp-logout': return [text(r.id)];
    case 'mcp-mentionable': return [text(r.sessionId), ENGINE_IDS.includes(r.engine),
      optional(r.mode, x => REQUEST_MODES.includes(x)), ...project(r)];
    case 'mcp-login': return [text(r.id), optional(r.language, x => x === 'ko' || x === 'en')];
    case 'issue-source-save': return [sourceCode(r.source), r.jiraKind === 'cloud' || r.jiraKind === 'datacenter',
      isString(r.site), text(r.site), optional(r.email, isString), text(r.email)];
    case 'issue-source-remove': return [sourceCode(r.source)];
    case 'mcp-set-enabled': return [text(r.id), isBool(r.enabled)];
    case 'mcp-set-policy': return [text(r.id), optional(r.defaultPolicy, isString), text(r.defaultPolicy),
      optional(r.tool, isString), text(r.tool),
      r.policy === undefined ? 0 : r.policy === null ? 1 : isString(r.policy) ? 2 : 3, text(r.policy)];
    case 'mcp-import-scan': return project(r);
    case 'mcp-import': {
      const keys = Array.isArray(r.keys) ? r.keys : [];
      const present = keys.filter(isString);
      return [Array.isArray(r.keys) && keys.every(isString), keys.length, present.length,
        ...present.map(text), ...project(r)];
    }
    default: throw Error('Unknown reader ' + kind);
  }
}

const required = {
  'set-claude-user-mcp': ['enabled'], 'set-codex-user-mcp': ['enabled'], 'mcp-save': ['server'],
  'set-session-mcp': ['sessionId', 'serverId', 'off'], 'mcp-calls': ['id'], 'mcp-login-finish': ['id', 'url'],
  'mcp-oauth-port': [], 'mcp-delete': ['id'], 'mcp-get': ['id'],
  'mcp-test': ['id'], 'mcp-login': ['id'], 'mcp-login-cancel': ['id'], 'mcp-logout': ['id'],
  'issue-source-remove': ['source'], 'mcp-set-enabled': ['id', 'enabled'], 'mcp-set-policy': ['id'],
  'mcp-import-scan': [], 'mcp-import': ['keys'],
};
const optionalFields = ['limit', 'change', 'language', 'email', 'mode', 'projectId', 'defaultPolicy', 'tool'];
function resultObject(kind, r, [code, keep]) {
  assert(Number.isInteger(keep) && keep >= 0 && keep < 768 && (keep & 768) !== 768);
  if (code === 0) {
    assert.equal(keep, 0);
    return undefined;
  }
  const alternatives = kind === 'mcp-mentionable' || kind === 'issue-source-save';
  assert(code === 1 || (alternatives && code === 2));
  let keys = required[kind];
  if (kind === 'mcp-mentionable') keys = code === 1 ? ['sessionId'] : ['engine'];
  if (kind === 'issue-source-save') keys = code === 1 ? ['source'] : ['source', 'jiraKind', 'site'];
  const result = { kind };
  for (const key of keys) result[key] = r[key];
  for (const [i, key] of optionalFields.entries()) if (keep & (1 << i)) result[key] = r[key];
  if (keep & 256) result.policy = null;
  if (keep & 512) {
    assert(isString(r.policy));
    result.policy = r.policy;
  }
  return result;
}

const cases = JSON.parse(fs.readFileSync(fixture, 'utf8')).map(([kind, row, variant]) => {
  if (variant === 'sparse') {
    row.keys = new Array(row.length);
    for (const [i, value] of row.entries) row.keys[i] = value;
  } else if (variant === 'undefined-key') {
    row.keys = [undefined];
  } else if (variant === 'nonfinite') {
    row.limit = Number(row.limit);
  } else if (variant) {
    row[variant] = undefined;
  }
  return [kind, row];
});

if (outputs[0] === '--wire') {
  fs.writeFileSync(outputs[1], cases.map(([kind, row]) =>
    [kind, ...fields(kind, row).map(x => typeof x === 'boolean' ? Number(x) : x)].join(' ')).join('\n') + '\n');
} else {
  const expected = cases.map(([kind, row]) => readers[kind](row));
  const reports = outputs.map(file => {
    const rows = fs.readFileSync(file, 'utf8').trimEnd().split('\n').map(JSON.parse);
    assert.equal(rows.length, cases.length);
    let differences = 0;
    const examples = [];
    for (const [i, [kind, row]] of cases.entries()) {
      let actual;
      try {
        actual = resultObject(kind, row, rows[i]);
      } catch (error) {
        actual = { invalidVerdict: rows[i], error: error.message };
      }
      if (!isDeepStrictEqual(actual, expected[i])) {
        differences++;
        if (examples.length < 5) examples.push({ i, kind, row, expected: expected[i], actual });
      }
    }
    return { differences, examples };
  });
  console.log(JSON.stringify(reports));
}
