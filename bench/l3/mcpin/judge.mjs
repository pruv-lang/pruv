import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { isDeepStrictEqual } from 'node:util';

// Oracle for run.py: the readers of `MCP_INPUTS` (src/backend/inputs/mcp.ts, with `mcpImportKeysSchema`) run over
// `idSchema`, `engineSchema`, `modeSchema`, `plainObjectSchema` (src/backend/inputs/common.ts), `identifier`
// (src/backend/requests/common.ts), `REQUEST_MODES` and `ENGINE_IDS` (src/shared/contracts.ts). The source text is
// cut from the pinned copy by the line numbers run.py passes; run.py has already checked their sha256.
const [lair, fixture, ...outputs] = process.argv.slice(2);
const ranges = JSON.parse(process.env.MCPIN_RANGES);
const cut = ([file, first, last]) => {
  const lines = fs.readFileSync(path.join(lair, file), 'utf8').split('\n');
  return lines.slice(first - 1, last).join('\n');
};
const [mcp, ...shared] = ranges.map(cut);
const mcpLines = mcp.split('\n');
assert.equal(mcpLines.length, 136, 'MCP source line count');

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
// shared: idSchema, engineSchema, modeSchema, plainObjectSchema, identifier, REQUEST_MODES, ENGINE_IDS
const [idLine, engineLine, modeLine, objectLine, identifierLine, modesLine, enginesLine] = shared;
const strip = line => line.replace(/^export /, '').replace(/: readonly \w+\[\]/, '');
const [identifier, REQUEST_MODES, ENGINE_IDS] = new Function(
  [identifierLine, modesLine, enginesLine].map(strip).join('\n') + '\nreturn [identifier, REQUEST_MODES, ENGINE_IDS];')();
assert.equal(ENGINE_IDS.length, 10);
assert.equal(REQUEST_MODES.length, 3);
const fits = (schema, value) => schema(value);
function eraseTypes(source) {
  return source.replace(/^export /gm, '')
    .replace(/v\.custom<(?:Record<string, unknown>|RequestMode|string\[\])>/g, 'v.custom')
    .replace(/ as (?:'execute' \| 'research' \| 'plan'|'cloud' \| 'datacenter'|'linear' \| 'jira'|McpPolicy \| null|string\[\]|RequestMode|McpServerInput|UiLanguage|EngineId|McpPolicy|string|boolean|number)/g, '')
    .replace(/ satisfies InputReaders<McpInputKind>/g, '');
}
const helpers = [idLine, engineLine, modeLine, objectLine].join('\n');
const body = mcpLines.slice(mcpLines.findIndex(line => line.startsWith('const MCP_URL_MAX'))).join('\n');
const readers = new Function('v', 'fits', 'identifier', 'ENGINE_IDS', 'REQUEST_MODES',
  eraseTypes(helpers + '\n' + body) + '\nreturn MCP_INPUTS;')(v, fits, identifier, ENGINE_IDS, REQUEST_MODES);
assert.equal(Object.keys(readers).length, 20);

const isString = x => typeof x === 'string';
// The wire carries only types and raw strings; every picklist is judged by the lanes.
const boolean = x => typeof x === 'boolean' ? Number(x) : 2;
const plainObject = x => x !== null && typeof x === 'object' && !Array.isArray(x);
const text = x => isString(x) && x !== '' ? Buffer.from(x, 'utf8').toString('hex') : '-';
const textField = x => [x === undefined ? 0 : isString(x) ? 1 : 2, text(x)];

function fields(kind, r) {
  switch (kind) {
    case 'set-claude-user-mcp':
    case 'set-codex-user-mcp': return [boolean(r.enabled)];
    case 'mcp-save': return [plainObject(r.server)];
    case 'set-session-mcp': return [text(r.sessionId), text(r.serverId), boolean(r.off)];
    case 'mcp-calls': {
      const integer = Number.isInteger(r.limit);
      // Clamp outside the allowed interval before crossing the i64 wire (a negative stays negative).
      return [text(r.id), r.limit === undefined ? 0 : typeof r.limit === 'number' ? 1 : 2, integer,
        integer ? Math.max(-1, Math.min(101, r.limit)) : 0];
    }
    case 'mcp-login-finish': return [text(r.id), text(r.url)];
    case 'mcp-oauth-port': return [r.change === undefined ? 0 : typeof r.change === 'boolean' ? 1 : 2];
    case 'mcp-delete':
    case 'mcp-get':
    case 'mcp-test':
    case 'mcp-login-cancel':
    case 'mcp-logout': return [text(r.id)];
    case 'mcp-mentionable': return [text(r.sessionId), text(r.engine), ...textField(r.mode), ...textField(r.projectId)];
    case 'mcp-login': return [text(r.id), ...textField(r.language)];
    case 'issue-source-save': return [text(r.source), text(r.jiraKind), isString(r.site), text(r.site), ...textField(r.email)];
    case 'issue-source-remove': return [text(r.source)];
    case 'mcp-set-enabled': return [text(r.id), boolean(r.enabled)];
    case 'mcp-set-policy': return [text(r.id), ...textField(r.defaultPolicy), ...textField(r.tool),
      r.policy === undefined ? 0 : r.policy === null ? 1 : isString(r.policy) ? 2 : 3, text(r.policy)];
    case 'mcp-import-scan': return textField(r.projectId);
    case 'mcp-import': {
      const keys = Array.isArray(r.keys) ? r.keys : [];
      const present = keys.filter(isString);
      return [Array.isArray(r.keys) && keys.every(isString), keys.length, present.length,
        ...present.map(text), ...textField(r.projectId)];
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
