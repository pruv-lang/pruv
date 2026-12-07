import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { basename, join } from 'node:path';
import { runInNewContext } from 'node:vm';

const read = path => JSON.parse(readFileSync(path, 'utf8'));
const bit = value => Number(Boolean(value));
const hex = value => 's' + Buffer.from(String(value ?? ''), 'utf8').toString('hex');
const opt = value => value == null ? '-' : hex(value);
const list = values => [values.length, ...values.map(hex)];
const t = (key, params = {}) => key + JSON.stringify(params);
const org = (suffix, params) => t('engines.org.' + suffix, params);
const detailText = value => value == null ? null : Array.isArray(value) ? value.join(', ') : String(value);
const deviceBits = device => [bit(device.revokedAt), bit(device.personId), bit(device.signIn)];
const names = ['actor', 'device', 'person', 'project'];
const detailFields = ['from', 'before', 'to', 'after', 'role', 'run', 'changed', 'reason', 'result'];
const asciiTrim = value => value.replace(/^[\t-\r ]+|[\t-\r ]+$/g, '');

function packet([name, r]) {
  let fields;
  switch (name) {
    case 'tail6':
    case 'limit_value': fields = [hex(r.raw)]; break;
    case 'limit_text': fields = [r.value ?? '-']; break;
    case 'provider_key': fields = [bit(r.oidc), hex(r.oidc?.issuer), hex(r.oidc?.revision)]; break;
    case 'provider_dirty': {
      const { status, form, formFor } = r;
      const saved = status?.oidc;
      const key = saved ? saved.issuer + ':' + saved.revision : 'none';
      fields = [bit(saved), hex(saved?.issuer), hex(saved?.revision), hex(saved?.label),
        ...list(saved?.domains ?? []), ...['issuer', 'clientId', 'secret', 'label', 'domains'].map(k => hex(form[k])),
        bit(status && key === formFor)];
      break;
    }
    case 'non_sign_in_devices': fields = [r.devices.length, ...r.devices.flatMap(deviceBits)]; break;
    case 'actor_text': fields = [r.actor.kind, hex(r.actor.kind === 'owner-device' ? r.actor.deviceId : r.actor.personId),
      bit(r.actor.via === 'web'), ...names.map(k => opt(r.names[k]))]; break;
    case 'action_line': fields = [hex(r.category), hex(r.action),
      ...['person', 'device', 'project'].map(k => opt(r.names[k])),
      ...['personId', 'deviceId', 'projectId'].map(k => opt(r.target?.[k])),
      ...detailFields.map(k => opt(detailText(r.detail?.[k])))]; break;
    case 'detail_line': {
      const items = Array.isArray(r.value) ? r.value : [r.value];
      fields = [hex(r.key), ...list(items.map(String))];
      break;
    }
    default: throw new Error('unknown operation ' + name);
  }
  return [name, ...fields].join('\t');
}

function loadOracle(pinPath, directory) {
  const chunks = [];
  for (const [path, ranges] of Object.entries(read(pinPath))) {
    const fullPath = join(directory, path);
    const actual = readFileSync(existsSync(fullPath) ? fullPath : join(directory, basename(path)), 'utf8').split(/\r?\n/);
    for (const [range, expected] of Object.entries(ranges)) {
      const [start, end] = range.split(':').map(Number);
      const lines = actual.slice(start - 1, end);
      assert.equal(lines.length, expected.length, path + ':' + range);
      lines.forEach((line, i) => assert.equal(line, expected[i], path + ':' + (start + i)));
      chunks.push(lines.join('\n'));
    }
  }
  const script = [
    'let status;',
    ...chunks,
    'function setup(r) { status = r.status; Object.assign(form, r.form); formFor = r.formFor; }',
    '({ setup, tail6, limitValue, limitText, providerKey, providerDirty, nonSignInParticipantDevices,',
    '   actorText, actionText, auditDetailLine })',
  ].join('\n');
  return runInNewContext(stripTypeScriptTypes(script), { t });
}

function oracle(api, [name, r]) {
  switch (name) {
    case 'tail6': return api.tail6(r.raw);
    case 'limit_value': {
      const value = api.limitValue(r.raw);
      return value === null ? ['unset'] : Number.isNaN(value) ? ['bad'] : ['number', String(value)];
    }
    case 'limit_text': return api.limitText(r.value == null ? null : Number(r.value));
    case 'provider_key': return api.providerKey(r);
    case 'provider_dirty': api.setup(r); return api.providerDirty();
    case 'non_sign_in_devices': return api.nonSignInParticipantDevices(r);
    case 'actor_text': return api.actorText(r);
    case 'action_line': return api.actionText(r);
    case 'detail_line': return api.auditDetailLine(r.key, r.value);
    default: throw new Error('unknown operation ' + name);
  }
}

function expected(api, [name, r], actual) {
  switch (r.kd) {
    case undefined: return actual;
    case 'utf16': {
      assert.equal(name, 'tail6');
      return [...r.raw].slice(-6).join('');
    }
    case 'trim':
      if (name === 'provider_dirty') {
        const form = { ...r.form };
        for (const key of ['issuer', 'clientId', 'label', 'domains']) form[key] = asciiTrim(form[key]) ? 'x' : '';
        return oracle(api, [name, { ...r, form }]);
      }
      assert.equal(name, 'action_line');
      return org('act.personRemove', { person: org('name.person', { name: asciiTrim(r.names.person) }) });
    case 'number': {
      assert.equal(name, 'limit_value');
      return asciiTrim(r.raw) === '' ? ['number', '0'] : ['bad'];
    }
    case 'boolean-text': {
      assert.equal(name, 'detail_line');
      const one = item => item === 'true' ? true : item === 'false' ? false : item;
      return api.auditDetailLine(r.key, Array.isArray(r.value) ? r.value.map(one) : one(r.value));
    }
    default: throw new Error('unknown KD ' + r.kd);
  }
}

function unhex(token) {
  assert(/^s(?:[0-9a-f]{2})*$/.test(token), token);
  return Buffer.from(token.slice(1), 'hex').toString('utf8');
}

// Parse the Debug subset emitted by the benchmark's enums, records and Vecs.
// Rust's strings use \0 and \u{...} as well as the shared JSON escapes.
function debug(token) {
  const source = unhex(token);
  const parts = source.match(/"(?:\\.|[^"\\])*"|[-]?\d+|[A-Za-z_][A-Za-z_0-9]*|[\[\](){},:]|\s+|./gs)
    .filter(part => !/^\s+$/.test(part));
  let i = 0;
  function eat(want) { assert.equal(parts[i++], want, source); }
  function sequence(end, item) {
    const out = [];
    while (parts[i] !== end) {
      out.push(item());
      if (parts[i] !== end) eat(',');
    }
    eat(end);
    return out;
  }
  function value() {
    const part = parts[i++];
    assert(part !== undefined, source);
    if (part.startsWith('"')) return JSON.parse(part.replace(
      /\\(?:\\|0|u\{([0-9a-f]+)\})/g,
      (escaped, code) => {
        if (escaped === '\\\\') return escaped;
        if (code === undefined) return '\\u0000';
        return JSON.stringify(String.fromCodePoint(parseInt(code, 16))).slice(1, -1);
      },
    ));
    if (/^-?\d+$/.test(part)) return BigInt(part);
    if (part === 'true' || part === 'false') return part === 'true';
    if (part === '[') return sequence(']', value);
    assert(/^[A-Za-z_][A-Za-z_0-9]*$/.test(part), source);
    if (parts[i] === '(') {
      i++;
      return { kind: part, args: sequence(')', value) };
    }
    if (parts[i] === '{') {
      i++;
      return Object.fromEntries(sequence('}', () => {
        const field = parts[i++];
        eat(':');
        return [field, value()];
      }));
    }
    return { kind: part, args: [] };
  }
  const result = value();
  assert.equal(i, parts.length, source);
  return result;
}

const labelKeys = {
  PersonName: ['name.person', 'name'],
  PersonAnon: ['name.personAnon'],
  DeviceId: ['name.deviceId', 'id'],
  DeviceAnon: ['name.device'],
  ProjectId: ['name.projectId', 'id'],
  ProjectAnon: ['name.project'],
  Editor: ['role.editor'],
  Viewer: ['role.viewer'],
  Yes: ['audit.yes'],
  No: ['audit.no'],
};

function label({ kind, text }) {
  if (kind.kind === 'Raw') return text;
  const mapping = labelKeys[kind.kind];
  assert(mapping, kind.kind);
  const [key, field] = mapping;
  assert.equal(typeof text, 'string');
  if (!field) assert.equal(text, '');
  return org(key, field ? { [field]: text } : undefined);
}

const actorKeys = {
  Window: 'window', DeviceId: 'device', ParticipantId: 'participant',
  App: 'app', UnknownBrowser: 'unknownBrowser', UnknownDevice: 'unknownDevice',
};
const actionFields = {
  "RemoteEnable": [],
  "RemoteDisable": [],
  "DeviceRegister": [
    "device"
  ],
  "DeviceRevoke": [
    "device"
  ],
  "DeviceRevokeAll": [],
  "DeviceRename": [
    "device"
  ],
  "DevicePermission": [
    "device"
  ],
  "DeviceExpire": [
    "device"
  ],
  "InviteDevice": [
    "person"
  ],
  "InviteProject": [
    "project"
  ],
  "InviteRevoke": [],
  "InviteUse": [],
  "RoleChange": [
    "person",
    "project",
    "from",
    "to"
  ],
  "RoleChangeShort": [
    "person",
    "project"
  ],
  "RunOn": [
    "person",
    "project"
  ],
  "RunOff": [
    "person",
    "project"
  ],
  "RunChanged": [
    "person",
    "project"
  ],
  "PersonRemoveProject": [
    "person",
    "project"
  ],
  "PersonRemove": [
    "person"
  ],
  "IdentityBind": [
    "person"
  ],
  "IdentityClear": [
    "person"
  ],
  "PolicyChangeWith": [
    "changed"
  ],
  "PolicyChange": [],
  "OidcConfigure": [],
  "OidcUpdate": [],
  "OidcRemove": [],
  "SigninOk": [
    "person"
  ],
  "SigninFailWith": [
    "reason"
  ],
  "SigninFail": [],
  "RunStart": [
    "person",
    "project"
  ],
  "RunEndWith": [
    "person",
    "project",
    "result"
  ],
  "RunEnd": [
    "person",
    "project"
  ],
  "ShareCreate": [],
  "ShareRevoke": [],
  "ShareExpire": [],
  "ShareRemove": [],
  "Fallback": [
    "text"
  ]
};

function decode(name, wire) {
  switch (name) {
    case 'tail6':
    case 'limit_text':
    case 'provider_key': return unhex(wire);
    case 'provider_dirty': assert(/^[01]$/.test(wire)); return wire === '1';
    case 'non_sign_in_devices': assert(/^\d+$/.test(wire)); return Number(wire);
    case 'limit_value': {
      const { kind, args } = debug(wire);
      if (kind === 'Unset') return ['unset'];
      if (kind === 'Bad') return ['bad'];
      assert.equal(kind, 'Value');
      return ['number', String(args[0])];
    }
    case 'actor_text': {
      const { kind, args } = debug(wire);
      if (kind === 'Name') return args[0];
      assert(Object.hasOwn(actorKeys, kind), kind);
      return org('actor.' + actorKeys[kind], args.length ? { id: args[0] } : undefined);
    }
    case 'action_line': {
      const { kind, args } = debug(wire);
      if (kind === 'Fallback') return args[0];
      assert(Object.hasOwn(actionFields, kind), kind);
      const fields = actionFields[kind];
      assert.equal(args.length, fields.length);
      const params = Object.fromEntries(fields.map((field, i) => {
        if (field === 'changed' || field === 'reason') return [field, args[i]];
        if (field === 'result') {
          const result = args[i].kind.kind;
          assert(['Completed', 'Failed', 'Stopped', 'Unknown'].includes(result), result);
          return [field, org('result.' + result.toLowerCase())];
        }
        return [field, label(args[i])];
      }));
      return org('act.' + kind[0].toLowerCase() + kind.slice(1), params);
    }
    case 'detail_line': {
      const parts = debug(wire);
      assert(Array.isArray(parts) && parts.length > 0);
      const [head, ...items] = parts;
      if (head.kind.kind === 'Whole') { assert.equal(items.length, 0); return head.text; }
      assert(['KeyKnown', 'KeyUnknown'].includes(head.kind.kind), head.kind.kind);
      const name = head.kind.kind === 'KeyKnown' ? org('audit.key.' + head.text) : head.text;
      return name + ': ' + items.map(label).join(', ');
    }
    default: throw new Error('unknown operation ' + name);
  }
}

const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const [command, ...args] = process.argv.slice(2);
if (command === 'pack') {
  console.log(read(args[0]).map(packet).join('\n'));
} else if (command === 'oracle') {
  const api = loadOracle(args[0], args[1]);
  const records = read(args[2]).map(row => {
    const actual = oracle(api, row);
    const want = expected(api, row, actual);
    return { packet: packet(row), expected: want, actual, kd: !same(want, actual) };
  });
  console.log(JSON.stringify(records));
} else if (command === 'compare') {
  const records = read(args[0]);
  const child = spawnSync(args[1], ['cases'], {
    input: records.map(r => r.packet).join('\n') + '\n', encoding: 'utf8', maxBuffer: 64 * 1024 * 1024,
  });
  if (child.error) throw child.error;
  assert.equal(child.status, 0, child.stderr);
  const rows = child.stdout.trimEnd().split('\n');
  assert.equal(rows.length, records.length);
  const result = { hand: 0, pruv: 0, kd: records.filter(r => r.kd).length, examples: [] };
  rows.forEach((line, i) => {
    const { packet, expected, actual: lair } = records[i];
    const name = packet.split('\t', 1)[0];
    const outputs = line.split('\t');
    assert.equal(outputs.length, 2);
    for (const [j, lane] of ['hand', 'pruv'].entries()) {
      const actual = decode(name, outputs[j]);
      if (same(actual, expected)) continue;
      result[lane]++;
      if (result.examples.length < 5) result.examples.push({ lane, i, name, expected, lair, actual });
    }
  });
  console.log(JSON.stringify(result));
} else {
  throw new Error('expected pack, oracle or compare');
}
