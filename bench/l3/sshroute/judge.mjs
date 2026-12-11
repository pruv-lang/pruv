// LMAP-TE oracle: Lair src/remote/ssh-route.ts at dc75b4738. The judged text is three line ranges, asserted by
// number and sha256: SshPlatform .. removeAuthorizedKeyLines, parseWindowsSshdService (a host function, the state
// wrapper's dependency) and SshNetworkKind .. classifySshFailure.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';
import { createHash } from 'node:crypto';

const RANGES = [
  [6, 347, '234fc56fcc2347707a59bbe335c30e8d778ce903a2c86aeab7713afb6013f60a'],
  [389, 404, '100d16c825bb2ceb32ef62a1351217323451f12317c09bfb6f6d61e6b1b0d1e6'],
  [406, 519, '7fe2891afb2bbf4a07922b3071eb0a14230c4fe8c8b3a4e8f12be6ca4a4978f7'],
];
const [directory, inputs] = process.argv.slice(2);
const lines = readFileSync(join(directory, 'src/remote/ssh-route.ts'), 'utf8').split('\n');
const cuts = RANGES.map(([first, last, sha]) => {
  const text = lines.slice(first - 1, last).join('\n');
  if (createHash('sha256').update(text).digest('hex') !== sha) {
    throw new Error('ssh-route.ts ' + first + '-' + last + ' differs from Lair dc75b4738');
  }
  return text;
});
const js = stripTypeScriptTypes(cuts.join('\n'));
const lair = await import('data:text/javascript;base64,' + Buffer.from(js +
  '\nexport { parsePort, quoteOptionPath, splitOutsideQuotes };').toString('base64'));

const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
const bit = flag => flag ? '1' : '0';
const maybe = text => text === null ? 'N' : '+' + hex(text);
const vector = strings => strings.map(hex).join(' ');
const list = strings => [strings.length, ...strings.map(hex)];
const code = value => value[0].toUpperCase() + value.slice(1);
const route = ({user, host, port}) => [hex(user), hex(host), port].join(' ');
const keyType = new Map([['ssh-ed25519','Ed25519'],['ecdsa-sha2-nistp256','Ecdsa'],['ssh-rsa','Rsa']]);
const text = value => typeof value === 'string' ? value : '';
const unitName = new Map([['ssh.socket','Socket'],['ssh.service','Service'],['sshd.service','Sshd']]);
const recordOf = value => value !== null && typeof value === 'object' && !Array.isArray(value) ? value : null;
const records = value => (Array.isArray(value) ? value : [value]).filter(
  item => item !== null && typeof item === 'object' && !Array.isArray(item));
// KD-1: the account-name pattern of ssh-route.ts line 23 with its Unicode classes narrowed to ASCII.
function edit(text, pattern, replacement, want) {
  const hits = text.match(pattern)?.length ?? 0;
  if (hits !== want) throw new Error(`spec edit ${pattern}: ${hits} hits, want ${want}`);
  return text.replace(pattern, replacement);
}
const kdLine = edit(edit(lines[22], /\\p\{L\}\\p\{N\}/g, 'A-Za-z0-9', 2), /\/u;/g, '/;', 1);
const kdUser = new RegExp(kdLine.slice(kdLine.indexOf('/') + 1, kdLine.lastIndexOf('/')));
const keyInput = (key, spec) => spec && typeof key === "string" ?
  key.replace(/[\u00a0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000\ufeff]/g, 'é') : key;
const asciiUser = user => kdUser.test(user) && !/[^\x00-\x7f]/.test(user);
const routeUser = value => value.slice(0, value.indexOf('@'));
const state = value => ({on:'On', off:'Off', missing:'Missing', unknown:'Unknown'})[value];
const optional = value => [bit(value !== null), hex(value ?? '')];

function evaluate(case_, spec) {
  const [kind, x, y, z, a, b, c, d, e, f] = case_;
  const connect = {user:x, host:y, identityFile:z, knownHostsFile:a, port:b, batchMode:c, passwordAuth:d};
  const invalidUser = user => spec && !asciiUser(user);
  switch (kind) {
    case 'user': return bit(!invalidUser(x) && lair.isValidSshUser(x));
    case 'device': return bit(lair.isValidDeviceId(x));
    case 'port': return lair.parsePort(x)?.toString() ?? 'N';
    case 'format': return maybe(invalidUser(x) ? null : lair.formatSshRoute({user:x,host:y,port:z}));
    case 'route': {
      const result = invalidUser(routeUser(x)) ? null : lair.parseSshRoute(x);
      return result === null ? 'N' : route(result);
    }
    case 'link': {
      const routes = spec ? x.filter(value => asciiUser(routeUser(value))) : x;
      const params = {getAll: () => routes, get: key => ({sp:y, tp:z, k:keyInput(a,spec)})[key] ?? null};
      const result = lair.parseSshLink(params);
      return [result.routes.map(route).join(';'), result.externalPort ?? 'N', result.tailscalePort ?? 'N',
        maybe(result.hostKey?.line ?? null)].join('|');
    }
    case 'pairs': {
      const routes = x.map(([user,host,port]) => ({user:invalidUser(user) ? '' : user,host,port}));
      const hostKey = y && typeof y === 'object' ? {...y, line:keyInput(y.line,spec)} : keyInput(y,spec);
      return vector(lair.buildSshLinkPairs({routes,hostKey,externalPort:z,tailscalePort:a}));
    }
    case 'quote': return maybe(lair.quoteOptionPath(x));
    case 'tunnel': {
      const result = lair.buildSshTunnelArgs({...connect, user:invalidUser(x) ? '' : x,
        localPort:e, remotePort:f, tailscalePort:case_[10]});
      if (result.ok) return 'Good|' + vector(result.args);
      return (result.code === 'invalid-input' ? 'Invalid' : 'Forbidden') + '|';
    }
    case 'command': {
      const result = lair.buildSshCommandArgs({...connect, user:invalidUser(x) ? '' : x}, e);
      return result.ok ? vector(result.args) : '';
    }
    case 'exit': return hex(lair.exitCommandFor(x ? 'win32' : 'posix'));
    case 'sanitize': return hex(lair.sanitizeDeviceName(x));
    case 'authorize': return maybe(lair.buildAuthorizedKeyLine({
      publicKey:keyInput(x,spec), deviceId:y, deviceName:z, permitPort:a, platform:b ? 'win32' : 'posix',
    }));
    case 'split': return vector(lair.splitOutsideQuotes(x));
    case 'keys': return lair.parseAuthorizedKeyLines(x).map(row =>
      [hex(row.id), hex(row.name), keyType.get(row.keyType), hex(row.fingerprintInput)].join(' ')).join(';');
    case 'removed': {
      const result = lair.removeAuthorizedKeyLines(x,y);
      return hex(result.text) + ' ' + result.removed;
    }
    case 'active': return state(lair.parseSystemctlIsActive(x));
    case 'units': return lair.parseSystemdSshUnits(x).map(name => unitName.get(name)).join(',');
    case 'launch': return state(lair.parseLaunchctlSshd(x));
    case 'failure': {
      const result = lair.classifySshFailure(x);
      return result === 'hostkey' ? 'HostKey' : code(result);
    }
    case 'firewall': {
      const result = lair.judgeWindowsSshFirewall(JSON.stringify(x));
      const verdict = result.firewall === 'ok' ? 'Good' : code(result.firewall);
      return verdict + ' ' + result.blockedProfiles.map(code).join(',');
    }
    default: throw new Error(kind);
  }
}

function packet([kind, x,y,z,a,...rest]) {
  switch (kind) {
    case 'user': case 'device': case 'port': case 'route': case 'quote': case 'sanitize':
    case 'split': case 'keys': case 'active': case 'units': case 'failure':
      return [kind,hex(x)];
    case 'format': return [kind,hex(x),hex(y),z];
    case 'link': return [kind,...list(x),...optional(y),...optional(z),...optional(a)];
    case 'pairs': return [kind,x.length,...x.map(([user,host,port]) => route({user,host,port})),...optional(typeof y === "object" ? y?.line ?? null : y),bit(z !== null),z ?? 0,bit(a !== null),a ?? 0];
    case 'tunnel': case 'command': {
      const [port,batch,password,...end] = rest;
      return [kind,...[x,y,z,a].map(hex),port,bit(batch),bit(password),
        ...(kind === 'tunnel' ? [end[0],end[1],bit(end[2] !== null),end[2] ?? 0] : [hex(end[0])])];
    }
    case 'exit': return [kind,bit(x)];
    case 'authorize': return [kind,hex(x),hex(y),hex(z),a,bit(rest[0])];
    case 'removed': return [kind,hex(x),hex(y)];
    case 'launch': return [kind,bit(x !== null),x ?? 0];
    case 'firewall': {
      const conns = records(x.profiles);
      const rule = recordOf(x.rule);
      const on = text(rule?.Enabled).toLowerCase() === 'true' && text(rule?.Action).toLowerCase() === 'allow';
      const read = Array.isArray(x.firewall) || recordOf(x.firewall) !== null;
      const profiles = read ? records(x.firewall) : [];
      return [kind,conns.length,...conns.flatMap(conn => [
        bit(conn.IPv4Connectivity === 'Internet' || conn.IPv6Connectivity === 'Internet'),hex(text(conn.NetworkCategory)),
      ]),bit(rule !== null),bit(on),hex(text(rule?.Profile)),bit(read),profiles.length,...profiles.flatMap(profile => [
        hex(text(profile.Name)),bit(profile.Enabled === false || text(profile.Enabled).toLowerCase() === 'false'),
      ]),bit(x.ruleError === true)];
    }
    default: throw new Error(kind);
  }
}
for (const row of JSON.parse(readFileSync(inputs, 'utf8'))) {
  console.log(JSON.stringify([evaluate(row,true),evaluate(row,false),packet(row).join(' ')]));
}
