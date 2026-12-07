import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { basename, join } from 'node:path';
import { runInNewContext } from 'node:vm';

const read = path => JSON.parse(readFileSync(path, 'utf8'));
const bit = value => Number(Boolean(value));
const hex = value => 's' + Buffer.from(value ?? '', 'utf8').toString('hex');
const opt = value => value ?? '-';
const list = values => [values.length, ...values.map(hex)];
const codes = ["missing-binary","unsupported-platform","download-failed","digest-mismatch","binary-broken","login-running","login-timeout","login-cancelled","login-failed","login-needed","cert-invalid","no-zone","zone-unknown","name-invalid","name-taken","dns-conflict","permission","network","api-failed","create-failed","route-failed","token-invalid","token-storage-unavailable","token-locked","edge-down","door-off","public-unreachable","public-protected","delete-busy","delete-failed","dns-cleanup-failed","target-changed","busy","guest-mode","failed"];
const codeKey = index => {
  assert(/^\d+$/.test(index) && Number(index) < codes.length);
  return 'remote.cf.code.' + codes[Number(index)];
};

function packet([name, row]) {
  let fields;
  switch (name) {
    case 'code_of':
    case 'normalize_host':
    case 'public_host': fields = [hex(row.raw)]; break;
    case 'retry_kind': fields = [opt(row.blocked)]; break;
    case 'block_flags':
      fields = [opt(row.blocked), bit(row.login), bit(row.domain), bit(row.rename), row.code]; break;
    case 'route_saved':
      fields = [bit(row.enabled), bit(row.via == null || row.via === 'cloudflare'),
        hex(row.host), ...list(row.addresses)]; break;
    case 'step_defs': {
      const s = row.cf;
      const state = s ? [1, bit(s.found), opt(s.mode), bit(s.loggedIn), s.stage, s.run,
        s.connections, s.check, bit(s.tokenSaved)] : [0];
      fields = [...state, row.host == null ? '-' : hex(row.host), ...list(row.addresses),
        bit(row.doorOff), bit(row.enabled), bit(row.via == null || row.via === 'cloudflare'),
        row.branch, bit(row.waiting)];
      break;
    }
    case 'other_mode': fields = [opt(row.mode), row.branch]; break;
    case 'token_inputs_ready':
      fields = [opt(row.mode), bit(row.saved), bit(row.present), hex(row.raw)]; break;
    case 'checked_ok':
    case 'check_settled': fields = [opt(row.check)]; break;
    case 'create_fields_in_row':
      fields = [row.branch, bit(row.domain), bit(row.rename), opt(row.mode), row.stage]; break;
    case 'run_line': fields = [row.run, row.connections]; break;
    default: throw new Error('unknown operation ' + name);
  }
  return [name, ...fields].join('\t');
}

function loadOracle(pinPath, directory, spec) {
  const anchors = read(pinPath);
  const chunks = Object.entries(anchors).map(([path, ranges]) => {
    const fullPath = join(directory, path);
    const actual = readFileSync(existsSync(fullPath) ? fullPath : join(directory, basename(path)), 'utf8').split(/\r?\n/);
    return Object.entries(ranges).map(([range, hashes]) => {
      const [start, end] = range.split(':').map(Number);
      const lines = actual.slice(start - 1, end);
      assert.deepEqual(lines.map(line => createHash('sha256').update(line).digest('hex')),
        hashes, path + ':' + range);
      if (spec && path.endsWith('remote-cloudflare.ts') && range === '368:371') {
        return 'function normalizeHost(value) {' +
          'const host = value.trim().replace(/[A-Z]/g, c => c.toLowerCase())' +
          ".replace(/^https?:\\/\\//, '').split(/[/?#]/, 1)[0];" +
          "return isPublicHostname(host) ? host : ''; }";
      }
      return lines.join('\n').replace(/^export /gm, '');
    }).join('\n');
  });
  const script = [
    chunks[0], chunks[1],
    'let blockedCode, forceLogin, domainNeeded, renameNeeded, cf, branch, loginWaiting;',
    'let draft, current, token;',
    'const cur = () => current;',
    'const tokenValue = () => token;',
    'function setup(row) {',
    '  blockedCode = row.blocked; forceLogin = row.login; domainNeeded = row.domain; renameNeeded = row.rename;',
    '  cf = row.cf ? status(row.cf, row.host) : null; branch = row.branch; loginWaiting = row.waiting;',
    '  current = row.mode == null ? null : {mode: row.mode, tokenSaved: row.saved};',
    '  token = row.present ? "present" : ""; draft = {host: row.raw};',
    '}',
    'const flags = () => [blockedCode, forceLogin, domainNeeded, renameNeeded];',
    '({ setup, flags, cloudflareCodeText, cloudflareRetryLabel, blockCode, routeSaved, savedOtherMode,',
    '   cloudflareStepDefs, normalizeHost, isPublicHostname, tokenInputsReady, checkedOk, checkSettled,',
    '   createFieldsInRow, runText })',
  ].join('\n');
  let readyCount;
  const api = runInNewContext(stripTypeScriptTypes(script), {
    t(key, args) {
      if (args) readyCount = String(args.n);
      return key;
    },
    status(s, hostname) {
      return { ...s, hostname, binary: { found: s.found },
        run: { state: s.run, connections: Number(s.connections) }, publicCheck: s.check };
    },
  });
  const tail = key => key.split('.').at(-1);
  const remote = r => ({
    state: r.doorOff ? 'off' : 'on',
    settings: { addresses: r.addresses, cloudflare: { enabled: r.enabled, via: r.via } },
  });
  return function expected([name, r]) {
    api.setup(name === 'create_fields_in_row' ? { ...r, cf: { mode: r.mode, stage: r.stage } } : r);
    switch (name) {
      case 'code_of': return api.cloudflareCodeText(r.raw);
      case 'retry_kind': return api.cloudflareRetryLabel() ?? 'plain';
      case 'block_flags': {
        api.blockCode({ block: () => false }, 'stub', r.code);
        const [code, ...flags] = api.flags();
        return [api.cloudflareCodeText(code), ...flags.map(bit)].join('|');
      }
      case 'route_saved': return String(bit(api.routeSaved(remote(r), r.host)));
      case 'step_defs':
        return Array.from(api.cloudflareStepDefs(remote(r)), s => s.id + ':' + bit(s.done)).join(',');
      case 'other_mode':
        api.setup({ ...r, cf: { mode: r.mode } });
        return opt(api.savedOtherMode());
      case 'normalize_host': return hex(api.normalizeHost(r.raw));
      case 'public_host': return String(bit(api.isPublicHostname(r.raw)));
      case 'token_inputs_ready': return String(bit(api.tokenInputsReady()));
      case 'checked_ok': return String(bit(api.checkedOk(r.check == null ? null : { publicCheck: r.check })));
      case 'check_settled': return String(bit(api.checkSettled({ publicCheck: r.check })));
      case 'create_fields_in_row': return String(bit(api.createFieldsInRow()));
      case 'run_line': {
        const result = tail(api.runText({ run: { state: r.run, connections: Number(r.connections) } }));
        return result === 'ready' ? [result, readyCount, r.connections].join('|') : result;
      }
      default: throw new Error('unknown operation ' + name);
    }
  };
}

function decode(name, wire) {
  if (name === 'code_of') return codeKey(wire);
  if (name === 'block_flags') {
    const [index, ...flags] = wire.split('|');
    return [codeKey(index), ...flags].join('|');
  }
  if (name === 'run_line' && wire.startsWith('ready|')) {
    const exact = BigInt(wire.split('|')[1]);
    return ['ready', String(Number(exact)), String(exact)].join('|');
  }
  return wire;
}

const [command, ...args] = process.argv.slice(2);
if (command === 'pack') {
  process.stdout.write(read(args[0]).map(packet).join('\n') + '\n');
} else if (command === 'oracle') {
  const [pin, source, inputs] = args;
  const lair = loadOracle(pin, source, false);
  const spec = loadOracle(pin, source, true);
  const records = read(inputs).map(row => {
    const actual = lair(row);
    const wanted = spec(row);
    assert(actual === wanted || row[1].kd, JSON.stringify([row, actual, wanted]));
    return { packet: packet(row), expected: wanted, kd: actual !== wanted };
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
    const { packet, expected } = records[i];
    const name = packet.split('\t', 1)[0];
    const outputs = line.split('\t');
    assert.equal(outputs.length, 2);
    for (const [j, lane] of ['hand', 'pruv'].entries()) {
      const actual = decode(name, outputs[j]);
      if (actual === expected) continue;
      result[lane]++;
      if (result.examples.length < 5) result.examples.push({ lane, i, packet, expected, actual });
    }
  });
  console.log(JSON.stringify(result));
} else {
  throw new Error('expected pack, oracle or compare');
}
