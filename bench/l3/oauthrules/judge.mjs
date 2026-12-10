import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join as joinPath } from 'node:path';

const [lair, seed, count, runner, lane] = process.argv.slice(2);

// The judged ranges of src/backend/mcp-oauth.ts at LAIR_COMMIT: [first, last, sha256 of the lines joined by '\n'].
const LAIR_COMMIT = 'dc75b4738';
const RANGES = [
  [38, 43, '00462a13189d7cb597691d434b10c6ca696817b9c90b0962acb22d94229f42f1'],
  [45, 47, 'f9088f72733b8c82223c116c33b7bdd780370fbd5d9f0da93b5b96753615f8b5'],
  [49, 51, '69575ad175dc410a010dca0c5d318281d3957fa86c814447f5c892221fb8f940'],
  [53, 58, '4bcc707e9f5ebfe341a415691eddecb56abf3f28618519b8bf34a90ef3d27d38'],
  [60, 63, '86289cfa710c696175ea4e2e1bd5cd55d37c749e61ef244a315e1a566d4b0fae'],
  [66, 73, '321d8c053c5254f8307e25051fbbff0e1534c59ade72e49a3ffb96944f01b702'],
  [76, 80, '7c844006a7825d297217f7a8b60aaa84730e0872b5f75abb52362731eb6047c4'],
  [124, 126, 'd9daca3afe281da4692c1c7ceb240ab0229f82064c369a86326e1ac4b205c074'],
  [128, 131, 'a474d96e3382a53b09bd5c2894dbc338fbc866c57ae755f91a001752b0d0a853'],
  [133, 135, 'f76a7d520d1237912dc201d99e48fb50d716fd1dc9e8c2eccedc19529b5feb32'],
  [137, 137, '41676f9f67df580b2d655a5cd90ecb62dc67a4c436ef5fe0e19b7cbde0b0155f'],
  [139, 153, 'c868e411d6d4e44d98cb7237df1d22f1ca9644375db920a175b66c0baf33f381'],
  [155, 189, 'b6795817d74443847571c0fcdd982eae421cc693a71453ec885f32e7334eccf2'],
  [191, 225, '1f2a0a9f7f95fa35cda7e24d963028e62399038c72860168cbf7cd540c53d8b8'],
  [254, 269, '7a54acae6ed848775cada1dc7545d8e580836bf8c3cdfd00e8e4f923c05be2f9'],
];

const sourceLines = readFileSync(joinPath(lair, 'src/backend/mcp-oauth.ts'), 'utf8').split('\n');
const pieces = new Map(RANGES.map(([first, last, digest]) => {
  const text = sourceLines.slice(first - 1, last).join('\n');
  assert.equal(createHash('sha256').update(text).digest('hex'), digest, `mcp-oauth.ts ${first}-${last} at ${LAIR_COMMIT}`);
  return [first, text];
}));
const strip = text => stripTypeScriptTypes(text, { mode: 'strip' });

// Host facts are fakes: McpOAuthError / wire (a key), and send, which serves canned replies and logs the URL order.
class McpOAuthError extends Error { constructor(code, message, i18n) { super(message); this.code = code; this.i18n = i18n; } }
const wire = key => key;
let routes = new Map();
let sendLog = [];
async function send(url) {
  sendLog.push(url);
  const route = routes.get(url) ?? { status: 404, headers: {}, body: '' };
  return { status: route.status, headers: new Headers(route.headers), body: typeof route.body === 'string' ? route.body : JSON.stringify(route.body) };
}
const order = [38, 45, 49, 53, 60, 66, 76, 124, 128, 133, 137, 139, 155, 191, 254];
const code = order.map(first => pieces.get(first)).join('\n').replace(/^export /gm, '');
const lair_ = new Function('McpOAuthError', 'wire', 'send', 'URL', 'Headers',
  strip(code) + '\nreturn { canonicalResource, isLoopbackHttp, checkSecure, checkEndpoint, challengeParam, protectedResource, authServerMeta, discoverOAuth, authorizeUrl, parse, stringList, text, AUTHORIZE_RESERVED, LOOPBACK_HOSTS };')(McpOAuthError, wire, send, URL, Headers);
const L = lair_;
const signal = new AbortController().signal;

// The compare chains of the port and the hand hold exactly Lair's reserved names and loopback hosts.
const rootText = readFileSync(new URL('./root.pruv', import.meta.url), 'utf8');
const handText = readFileSync(new URL('./hand/oauthrules.rs', import.meta.url), 'utf8');
for (const [fn, set, pruvAtom, handAtom] of [
  ['authorize_reserved', L.AUTHORIZE_RESERVED, /string_eq\(name, "([^"]*)"\)/g, /name == "([^"]*)"/g],
  ['is_loopback_http', L.LOOPBACK_HOSTS, /string_eq\(host, "([^"]*)"\)/g, /host == "([^"]*)"/g]]) {
  for (const [text, open, atom] of [[rootText, '\\n\\{', pruvAtom], [handText, '\\{', handAtom]]) {
    const body = text.match(new RegExp('fn ' + fn + '\\([^{]*?' + open + '([\\s\\S]*?)\\n\\}'))[1];
    assert.deepEqual([...body.matchAll(atom)].map(m => m[1]).sort(), [...set].sort(), fn);
  }
}

const cases = [];
function add(label, input, expected, decode = x => x) { cases.push({ label, input, expected, decode }); }
const hex = text => text === '' ? '-' : Buffer.from(text).toString('hex');
const unhex = text => text === '-' ? '' : Buffer.from(text, 'hex').toString();
const row = (...values) => values.join('\t');
const bool = x => x === 'true';
const flag = x => x ? 1 : 0;
const enc = value => new URLSearchParams([['x', value]]).toString().slice(2);
const encName = name => new URLSearchParams([[name, '']]).toString().slice(0, -1);
const bytes = text => Buffer.from(text);

// canonicalResource, isLoopbackHttp, checkSecure, checkEndpoint over URLs
const urls = ['https://example.com', 'https://example.com/', 'https://example.com//', 'https://example.com/mcp', 'https://example.com/mcp/', 'https://example.com/mcp///',
  'https://example.com/a//b///', 'https://example.com/mcp?x=1', 'https://example.com/mcp/?x=1&y=2', 'https://example.com/mcp#frag', 'https://example.com/mcp/#frag',
  'https://example.com:8443/mcp/', 'HTTPS://EXAMPLE.COM/MCP/', 'http://localhost/mcp/', 'http://localhost:3000/x//', 'http://127.0.0.1:9/', 'http://[::1]:80/mcp',
  'http://[::1]:8080/mcp/', 'http://LOCALHOST/mcp', 'http://localhost.example.com/', 'http://127.0.0.2/', 'http://0.0.0.0/', 'https://localhost/mcp', 'https://127.0.0.1/',
  'http://example.com/mcp', 'http://example.com:80/', 'ftp://example.com/x', 'file:///tmp/x', 'https://user:pw@example.com/mcp/', 'https://example.com/%E2%9C%93/', 'https://예제.한국/경로/',
  'https://example.com/mcp?q=%20a&b=', 'https://example.com/?', 'https://example.com/mcp/?#', 'not a url', '', 'localhost:3000', '//example.com', '/', 'https://', 'http://localhost:abc/'];
for (const [i, url] of urls.entries()) {
  const parsed = L.parse(url);
  let expected;
  try { expected = L.canonicalResource(url); } catch { expected = undefined; }
  if (parsed) {
    assert.ok(expected !== undefined);
    add('canonical/' + i, row('P', hex(parsed.protocol), hex(parsed.host), hex(parsed.pathname), hex(parsed.search)), expected, unhex);
  } else {
    assert.equal(expected, undefined);
  }
  add('loopback/' + i, row('L', flag(parsed?.protocol === 'http:'), hex(parsed?.hostname ?? '')), L.isLoopbackHttp(url), bool);
}
// canonical resource of every pathname shape
for (const path of ['/', '', '//', '///', '/a', '/a/', '/a//', '/a//b', '/a//b//', '/é/', '/a b/', '/.', '/..', '/a/../', '/%2F/']) {
  const url = 'https://h.example' + path + '?k=v';
  const parsed = new URL(url);
  add('canonical/path ' + JSON.stringify(path), row('P', hex(parsed.protocol), hex(parsed.host), hex(parsed.pathname), hex(parsed.search)), L.canonicalResource(url), unhex);
}
const mcps = ['https://m.example/mcp', 'http://localhost:3000/mcp', 'http://127.0.0.1:3000/mcp', 'http://[::1]:3000/mcp', 'http://example.com/mcp', 'not a url', 'https://m.example'];
const targets = [...urls, 'http://localhost:9999/auth', 'http://localhost:3000/.well-known/x', 'http://127.0.0.1:3000/x', 'http://[::1]:9/x', 'https://auth.example/authorize'];
let pairCount = 0;
for (const mcp of mcps) {
  for (const target of targets) {
    const parsed = L.parse(target);
    const base = L.parse(mcp);
    let verdict = 'Allowed';
    try { L.checkSecure(mcp, target); } catch (error) { assert.equal(error.code, 'insecure'); verdict = 'Insecure'; }
    add('secure/' + pairCount++, row('S', flag(parsed), flag(parsed?.protocol === 'https:'), flag(L.isLoopbackHttp(mcp)), flag(L.isLoopbackHttp(target)),
      flag(base && parsed && base.hostname === parsed.hostname)), verdict);
  }
}
for (const [i, target] of targets.entries()) {
  const parsed = L.parse(target);
  let verdict = 'Allowed';
  try { L.checkEndpoint(target); } catch (error) { assert.equal(error.code, 'insecure'); verdict = 'Insecure'; }
  add('endpoint/' + i, row('E', flag(parsed), flag(parsed?.protocol === 'https:'), flag(L.isLoopbackHttp(target))), verdict);
}

// challengeParam (ASCII whitespace; KD: JS \s also holds U+00A0 etc., LMAPCF-G1)
const headers = ['', 'Bearer', 'Bearer resource_metadata="https://x/.well-known/oauth-protected-resource"', 'Bearer resource_metadata=https://x/p, scope="a b"',
  'Bearer realm="r", resource_metadata="https://x/m", scope="read write"', 'Bearer scope=read', 'Bearer scope="read write", resource_metadata=u',
  'Bearer SCOPE="a"', 'Bearer Resource_Metadata="u"', 'resource_metadata=u', 'scope=x', ',scope=x', ' scope = x', 'Bearer scope\t=\t"x y"', 'Bearer scope\n=\nx',
  'Bearer scope="', 'Bearer scope=""', 'Bearer scope="" , scope=b', 'Bearer scope=, scope=b', 'Bearer scope= ,scope=b', 'Bearer scope="a" scope="b"',
  'Bearer xscope="a"', 'Bearer x-scope="a"', 'Bearer scope_x="a"', 'Bearer scope="a', 'Bearer scope="a"b', 'Bearer scope=a"b', 'Bearer scope=a,b', 'Bearer scope=a b',
  'Bearer scope=', 'Bearer scope', 'Bearer scope==x', 'Bearer scope=="x"', 'scope="unterminated, scope=ok', 'scope="open scope=ok', 'Bearer error="invalid_token", scope="s"',
  'Bearer realm=scope, scope=x', 'Bearer realm="scope=x"', 'Bearer scope=é한', 'Bearer scope="한 글"', 'Bearer  ,  ,scope=x', 'scope=x,scope=y', 'a,scope=1',
  'scope=', 'scope="x"', 'sc', 'scope=1', 'scope="1"', ' scope=1', 'Bearer\tscope=1', 'Bearer\rscope=1', 'Bearer\u000bscope=1', 'Bearer\fscope=1',
  'Bearer resource_metadata="a", resource_metadata="b"', 'Bearer resource_metadata=a,scope=b', 'Bearer resource_metadata="", resource_metadata="b"'];
function challengeCase(label, header, name) {
  add(label, row('H', hex(header), hex(name)), L.challengeParam(header, name), field => {
    if (field === 'none') return undefined;
    const [start, end] = field.split(',');
    return bytes(header).subarray(Number(start), Number(end)).toString();
  });
}
for (const [i, header] of headers.entries()) {
  for (const name of ['scope', 'resource_metadata']) challengeCase('challenge/' + name + '/' + i, header, name);
}

// well-known URL order of protectedResource and authServerMeta (real functions, a send that answers 404 everywhere)
async function protectedOrder(mcp, hinted) {
  routes = new Map(); sendLog = [];
  await L.protectedResource(mcp, L.canonicalResource(mcp), hinted, signal);
  return [...sendLog];
}
async function metaOrder(mcp, issuer) {
  routes = new Map(); sendLog = [];
  try { await L.authServerMeta(mcp, issuer, signal); assert.fail('answered'); } catch (error) { assert.equal(error.code, 'no-metadata'); }
  return [...sendLog];
}
const unlist = field => field.split(',').map(unhex);
function protectedCase(label, url, hint, log) {
  add(label, row('U', hex(url.origin), hex(url.pathname), hint === undefined ? '~' : hex(hint)), log, unlist);
}
function metaUrlCase(label, url, log) { add(label, row('V', hex(url.origin), hex(url.pathname)), log, unlist); }
const resources = ['https://m.example', 'https://m.example/', 'https://m.example/mcp', 'https://m.example/mcp/', 'https://m.example/a/b//', 'https://m.example:8443/x?y=1',
  'http://localhost:3000/mcp', 'http://127.0.0.1:8080/', 'http://[::1]:1/p/', 'https://m.example//'];
const hints = [undefined, 'https://m.example/.well-known/oauth-protected-resource/mcp', 'https://other.example/pr'];
for (const [i, resource] of resources.entries()) {
  for (const hint of hints) {
    if (hint === 'https://other.example/pr' && !resource.startsWith('http')) continue;
    const log = await protectedOrder(resource, hint);
    const canon = new URL(L.canonicalResource(resource));
    protectedCase('protected/' + i + '/' + (hint ?? 'none'), canon, hint, log);
  }
}
const issuers = ['https://auth.example', 'https://auth.example/', 'https://auth.example//', 'https://auth.example/tenant', 'https://auth.example/tenant/', 'https://auth.example/a/b///',
  'https://auth.example:8443/t?x=1', 'http://localhost:9000', 'http://localhost:9000/realm/', 'http://[::1]:9000/', 'http://127.0.0.1:9000/r'];
for (const [i, issuer] of issuers.entries()) {
  const mcp = issuer.startsWith('http://') ? 'http://' + new URL(issuer).host + '/mcp' : 'https://m.example/mcp';
  metaUrlCase('meta-url/' + i, new URL(issuer), await metaOrder(mcp, issuer));
}

// issuer compare (line 167)
const issuerPairs = [['https://a', 'https://a'], ['https://a/', 'https://a'], ['https://a', 'https://a/'], ['https://a//', 'https://a/'], ['https://a/x', 'https://a/x/'],
  ['https://a/x', 'https://a/y'], ['https://a', 'https://b'], ['', ''], ['/', ''], ['', '/'], ['//', '/'], ['a', 'A'], ['https://a/x/', 'https://a/x//'], ['https://a/x/y', 'https://a/x/'],
  ['x', 'xy'], ['xy', 'x'], ['/x', 'x'], ['한/', '한'], ['한', '글'], ['https://a#', 'https://a'], ['a//b', 'a/b'], ['a/b//', 'a/b/']];
for (const [i, [a, b]] of issuerPairs.entries()) {
  add('issuer/' + i, row('I', hex(a), hex(b)), a.replace(/\/+$/, '') === b.replace(/\/+$/, ''), bool);
  add('issuer-swap/' + i, row('I', hex(b), hex(a)), b.replace(/\/+$/, '') === a.replace(/\/+$/, ''), bool);
}

// the metadata verdict ladder through the real authServerMeta
const MCP = 'https://m.example/mcp';
const ISSUER = 'https://auth.example';
const goodBody = () => ({ issuer: ISSUER, code_challenge_methods_supported: ['S256'], authorization_endpoint: 'https://auth.example/authorize', token_endpoint: 'https://auth.example/token' });
const verdictOf = { 'issuer-mismatch': 'IssuerMismatch', 'no-pkce': 'NoPkce', 'no-metadata': 'NoMetadata', insecure: 'Insecure' };
async function metaVerdict(label, body, mcp = MCP, issuer = ISSUER) {
  routes = new Map([[new URL(issuer).origin + '/.well-known/oauth-authorization-server' + (new URL(issuer).pathname === '/' ? '' : new URL(issuer).pathname.replace(/\/+$/, '')), { status: 200, headers: {}, body }]]);
  sendLog = [];
  let verdict = 'Ok';
  try { await L.authServerMeta(mcp, issuer, signal); } catch (error) { verdict = verdictOf[error.code]; assert.ok(verdict, error.code); }
  const got = L.text(body?.issuer);
  const secure = target => { try { L.checkSecure(mcp, target); return true; } catch { return false; } };
  const methods = L.stringList(body?.code_challenge_methods_supported);
  const authorization = L.text(body?.authorization_endpoint);
  const token = L.text(body?.token_endpoint);
  const registration = L.text(body?.registration_endpoint);
  const revocation = L.text(body?.revocation_endpoint);
  const issuerOk = !!got && got.replace(/\/+$/, '') === issuer.replace(/\/+$/, '');
  add('meta/' + label, row('M', flag(issuerOk), flag(methods?.includes('S256')), flag(authorization), flag(token), flag(authorization && secure(authorization)), flag(token && secure(token)),
    flag(registration), flag(registration && secure(registration)), flag(revocation), flag(revocation && secure(revocation))), verdict);
}
const variants = [
  ['good', {}], ['issuer-slash', { issuer: ISSUER + '/' }], ['issuer-other', { issuer: 'https://evil.example' }], ['issuer-missing', { issuer: undefined }], ['issuer-empty', { issuer: '' }],
  ['issuer-number', { issuer: 5 }], ['no-methods', { code_challenge_methods_supported: undefined }], ['plain-only', { code_challenge_methods_supported: ['plain'] }],
  ['methods-string', { code_challenge_methods_supported: 'S256' }], ['methods-lower', { code_challenge_methods_supported: ['s256'] }], ['methods-mixed', { code_challenge_methods_supported: [1, '', 'plain', 'S256'] }],
  ['no-auth', { authorization_endpoint: undefined }], ['no-token', { token_endpoint: undefined }], ['empty-auth', { authorization_endpoint: '' }], ['auth-number', { authorization_endpoint: 4 }],
  ['http-auth', { authorization_endpoint: 'http://auth.example/authorize' }], ['http-token', { token_endpoint: 'http://auth.example/token' }],
  ['bad-auth', { authorization_endpoint: 'not a url' }], ['bad-token', { token_endpoint: '::' }],
  ['reg-https', { registration_endpoint: 'https://auth.example/register' }], ['reg-http', { registration_endpoint: 'http://auth.example/register' }], ['reg-empty', { registration_endpoint: '' }],
  ['reg-bad', { registration_endpoint: 'nope' }], ['rev-https', { revocation_endpoint: 'https://auth.example/revoke' }], ['rev-http', { revocation_endpoint: 'http://auth.example/revoke' }],
  ['rev-bad', { revocation_endpoint: 'nope' }], ['both-bad', { registration_endpoint: 'http://x/r', revocation_endpoint: 'http://x/v' }],
  ['reg-ok-rev-bad', { registration_endpoint: 'https://auth.example/register', revocation_endpoint: 'http://x/v' }],
  ['mismatch-and-nopkce', { issuer: 'https://evil.example', code_challenge_methods_supported: undefined }], ['nopkce-and-noauth', { code_challenge_methods_supported: [], authorization_endpoint: undefined }],
  ['noauth-and-http', { authorization_endpoint: undefined, token_endpoint: 'http://auth.example/t' }], ['issparam', { authorization_response_iss_parameter_supported: true }],
  ['scopes', { scopes_supported: ['a', 'b'] }]];
for (const [label, patch] of variants) await metaVerdict(label, { ...goodBody(), ...patch });
for (const body of [[], 'text', 5, null]) {
  // a non-object reply is skipped like a 404, so the whole call ends as no-metadata
  routes = new Map([['https://auth.example/.well-known/oauth-authorization-server', { status: 200, headers: {}, body: JSON.stringify(body) }]]);
  try { await L.authServerMeta(MCP, ISSUER, signal); assert.fail('answered'); } catch (error) { assert.equal(error.code, 'no-metadata'); }
}
// loopback issuer: the same host passes, another host or a non-loopback http target does not
const LOCAL = 'http://localhost:9000';
for (const [label, patch] of [['local-good', {}], ['local-other-host', { token_endpoint: 'http://127.0.0.1:9000/token' }], ['local-https', { token_endpoint: 'https://elsewhere.example/token' }],
  ['local-public-http', { authorization_endpoint: 'http://example.com/a' }]])
  await metaVerdict(label, { issuer: LOCAL, code_challenge_methods_supported: ['S256'], authorization_endpoint: 'http://localhost:9000/a', token_endpoint: 'http://localhost:9000/t', ...patch }, 'http://localhost:3000/mcp', LOCAL);

// the discovery ladder (resource mismatch, issuer source, scope source) through the real discoverOAuth
const DMCP = 'https://m.example/mcp';
const authMeta = { issuer: ISSUER, code_challenge_methods_supported: ['S256'], authorization_endpoint: 'https://auth.example/authorize', token_endpoint: 'https://auth.example/token' };
async function discoverCase(label, { challenge, body, hint, hintedUrl }) {
  routes = new Map();
  routes.set(DMCP, { status: challenge === undefined ? 200 : 401, headers: challenge === undefined ? {} : { 'www-authenticate': challenge }, body: '' });
  const hinted = challenge === undefined ? undefined : L.challengeParam(challenge, 'resource_metadata');
  const prUrl = hinted ?? 'https://m.example/.well-known/oauth-protected-resource/mcp';
  if (body !== undefined) routes.set(prUrl, { status: 200, headers: {}, body });
  routes.set('https://auth.example/.well-known/oauth-authorization-server', { status: 200, headers: {}, body: authMeta });
  sendLog = [];
  let verdict = 'Ok'; let result;
  try { result = await L.discoverOAuth(DMCP, { authServerHint: hint, signal }); } catch (error) {
    if (error.code !== 'no-metadata') console.error(label, error);
    assert.equal(error.code, 'no-metadata');
    verdict = error.i18n === 'wireWork.mcp.oauth.resourceMismatch' ? 'ResourceDiffers' : 'NoIssuer';
    assert.ok(verdict === 'ResourceDiffers' || error.i18n === 'wireWork.mcp.oauth.noMetadata');
  }
  const resource = L.canonicalResource(DMCP);
  const object = body !== undefined && typeof body === 'object' && body !== null && !Array.isArray(body) ? body : undefined;
  const declared = L.text(object?.resource);
  const same = (() => { try { return declared !== undefined && L.canonicalResource(declared) === resource; } catch { return false; } })();
  const hasServer = !!L.stringList(object?.authorization_servers)?.[0];
  const challengeScope = challenge === undefined ? undefined : L.challengeParam(challenge, 'scope');
  const words = challengeScope ? challengeScope.split(/\s+/).filter(Boolean).length : 0;
  add('discover/' + label, row('D', flag(declared), flag(same), flag(hasServer), flag(hint)), verdict);
  add('scope-words/' + label, row('W', hex(challengeScope ?? '')), words, Number);
  if (verdict === 'Ok') {
    const source = words > 0 ? 'Challenge' : object ? 'Declared' : 'Absent';
    const expectedScopes = source === 'Challenge' ? challengeScope.split(/\s+/).filter(Boolean) : source === 'Declared' ? L.stringList(object.scopes_supported) ?? [] : [];
    assert.deepEqual(result.scopes, expectedScopes, label);
    add('scope-source/' + label, row('O', words, flag(object)), source);
  }
}
const prBodies = [undefined, { authorization_servers: [ISSUER] }, { resource: DMCP, authorization_servers: [ISSUER] }, { resource: DMCP + '/', authorization_servers: [ISSUER] },
  { resource: 'https://m.example/other', authorization_servers: [ISSUER] }, { resource: 'nope', authorization_servers: [ISSUER] }, { resource: '', authorization_servers: [ISSUER] },
  { resource: 7, authorization_servers: [ISSUER] }, { resource: DMCP + '#f', authorization_servers: [ISSUER], scopes_supported: ['x', 'y'] }, { authorization_servers: [] },
  { authorization_servers: ['', ISSUER] }, { authorization_servers: 'x' }, {}, { scopes_supported: ['p'] }, { authorization_servers: [ISSUER], scopes_supported: [] },
  { authorization_servers: [ISSUER], scopes_supported: ['a', '', 3, 'b'] }, [], 'text'];
const challenges = [undefined, 'Bearer', 'Bearer scope="s1 s2"', 'Bearer scope="  "', 'Bearer scope=""', 'Bearer scope=one', 'Bearer scope="a\tb  c"',
  'Bearer resource_metadata="https://m.example/pr", scope="z"', 'Bearer resource_metadata=https://m.example/pr'];
for (const [ci, challenge] of challenges.entries()) {
  for (const [bi, body] of prBodies.entries()) {
    for (const hint of [undefined, ISSUER]) {
      if (typeof body === 'string' || Array.isArray(body)) { if (ci || hint) continue; }
      await discoverCase(ci + '/' + bi + '/' + (hint ? 'hint' : 'nohint'), { challenge, body, hint });
    }
  }
}

// reserved names (line 42)
const names = [...L.AUTHORIZE_RESERVED, 'Response_Type', 'STATE', 'states', 'stat', 'scopes', 'resources', 'audience', 'prompt', 'access_type', 'login_hint', '', ' state', 'state ', 'client-id', 'code_challenge_methods', 'redirect', 'uri'];
for (const [i, name] of names.entries()) add('reserved/' + i, row('R', hex(name)), L.AUTHORIZE_RESERVED.has(name), bool);

// URLSearchParams.set on an encoded list
const sp = pairs => new URLSearchParams(pairs).toString();
const setPair = (query, name, value) => { const p = new URLSearchParams(query); p.set(name, value); return p.toString(); };
const baseLists = [[], [['a', '1']], [['a', '1'], ['b', '2']], [['a', '1'], ['a', '2']], [['a', '1'], ['b', '2'], ['a', '3']], [['a', '']], [['', 'x']], [['a b', 'c d']],
  [['k', '한글'], ['k2', 'é&=+%']], [['state', 'old'], ['x', 'y'], ['state', 'older'], ['z', '1']], [['scope', 'keep']], [['aa', '1'], ['a', '2'], ['aaa', '3']], [['a', '1'], ['', ''], ['b', '2']]];
const setNames = ['a', 'b', 'c', '', 'aa', 'a b', 'state', '한', 'x=y', 'a&b', 'k', 'z'];
const setValues = ['', 'v', 'a b', '한글 😀', 'x&y=z', '100%', '+', '~*-._'];
let setCount = 0;
for (const pairs of baseLists) {
  for (const name of setNames) {
    const value = setValues[setCount % setValues.length];
    const query = sp(pairs);
    add('set/' + setCount++ + '/' + query.slice(0, 20), row('T', hex(query), hex(encName(name)), hex(enc(value))), setPair(query, name, value), unhex);
  }
}

// authorizeUrl: the whole query over the real function
function authorizeCase(label, { endpoint, scopes = [], extra, clientId = 'cid', redirectUri = 'http://127.0.0.1:5000/cb', challenge = 'ch-1_x', state = 'st', resource = 'https://m.example/mcp' }, repeats) {
  const p = { meta: { authorizationEndpoint: endpoint }, clientId, redirectUri, challenge, state, scopes, resource, ...(extra ? { extraParams: extra } : {}) };
  let expected = new URL(L.authorizeUrl(p)).search.slice(1);
  let list = extra ? Object.entries(extra) : [];
  if (repeats) {
    // spec simulation of lines 266-268 for a repeated extra name (a Record cannot repeat a key)
    const q = new URLSearchParams(expected);
    for (const [name, value] of repeats) if (!L.AUTHORIZE_RESERVED.has(name)) q.set(name, value);
    expected = q.toString();
    list = [...list, ...repeats];
  }
  const baseQuery = new URL(endpoint).search.slice(1);
  const extraList = list.map(([name, value]) => hex(encName(name)) + ':' + hex(enc(value))).join(',') || '-';
  add('authorize/' + label, row('Q', hex(baseQuery), hex(enc(clientId)), hex(enc(redirectUri)), hex(enc(challenge)), hex(enc(state)), scopes.length ? hex(enc(scopes.join(' '))) : '~', hex(enc(resource)), extraList),
    expected, unhex);
}
const endpoints = ['https://auth.example/authorize', 'https://auth.example/authorize?', 'https://auth.example/authorize?audience=x', 'https://auth.example/authorize?client_id=old&x=1',
  'https://auth.example/authorize?' + sp([['scope', 'keep'], ['a', 'b c']]), 'https://auth.example/authorize?' + sp([['state', '1'], ['resource', '2'], ['state', '3']]),
  'https://auth.example/authorize?' + sp([['response_type', 'token'], ['redirect_uri', 'x'], ['code_challenge_method', 'plain'], ['code_challenge', 'c']])];
const scopeLists = [[], ['read'], ['read', 'write'], ['a b', 'c'], [''], ['한글', '😀']];
const extras = [undefined, {}, { access_type: 'offline' }, { access_type: 'offline', prompt: 'consent' }, { scope: 'evil', state: 'evil', resource: 'evil', client_id: 'evil', redirect_uri: 'evil', response_type: 'evil', code_challenge: 'evil', code_challenge_method: 'evil' },
  { access_type: 'offline', state: 'evil', login_hint: 'a b@x.y' }, { x: '1', client_idx: '2', Scope: 'case' }, { audience: '한글', 'a&b': 'c=d' }, { prompt: '' }];
let authCount = 0;
for (const endpoint of endpoints) {
  for (const scopes of scopeLists) {
    const extra = extras[authCount % extras.length];
    authorizeCase(String(authCount++), { endpoint, scopes, extra });
  }
}
for (const extra of extras) authorizeCase('extras/' + authCount++, { endpoint: endpoints[2], scopes: ['s'], extra });
authorizeCase('repeat-1', { endpoint: endpoints[0], extra: { a: '1' } }, [['a', '2']]);
authorizeCase('repeat-2', { endpoint: endpoints[0] }, [['a', '1'], ['b', '2'], ['a', '3'], ['b', '4'], ['a', '5']]);
authorizeCase('repeat-existing', { endpoint: endpoints[2] }, [['audience', 'y'], ['audience', 'z']]);
authorizeCase('repeat-reserved', { endpoint: endpoints[0] }, [['state', 'x'], ['a', '1'], ['state', 'y'], ['a', '2']]);
authorizeCase('unicode', { endpoint: endpoints[0], scopes: ['한'], clientId: 'cé 한', redirectUri: 'http://[::1]:9/cb?x=1&y=2', state: 'a+b/c=', resource: 'https://m.example/a b?x=1#h', extra: { '한': '😀' } });
authorizeCase('empty-values', { endpoint: endpoints[0], clientId: '', redirectUri: '', challenge: '', state: '', resource: '' });

// random mixes
let state = Number(seed) >>> 0 || 1;
const next = () => { state ^= state << 13; state >>>= 0; state ^= state >>> 17; state ^= state << 5; state >>>= 0; return state; };
const pick = list => list[next() % list.length];
const headerBits = ['Bearer ', 'scope', 'Scope=', 'resource_metadata', '=', '"', ',', ' ', '\t', 'x', 'a b', 'https://m.example/p', ', ', '=""', 'sc', 'é', '한'];
const tokens = ['a', 'b', 'state', 'x', 'k', 'scope', 'audience', 'a b', '한', '', 'q=1', 'z&'];
for (let i = 0; i < Number(count); i++) {
  let header = '';
  for (let n = 1 + next() % 10; n > 0; n--) header += pick(headerBits);
  const name = pick(['scope', 'resource_metadata']);
  challengeCase('random challenge', header, name);
  const pairs = Array.from({ length: next() % 5 }, () => [pick(tokens), pick(tokens)]);
  const query = sp(pairs);
  const setName = pick(tokens); const setValue = pick(tokens);
  add('random set', row('T', hex(query), hex(encName(setName)), hex(enc(setValue))), setPair(query, setName, setValue), unhex);
  const extra = Object.fromEntries(Array.from({ length: next() % 4 }, () => [pick([...tokens, 'client_id', 'resource']), pick(tokens)]));
  authorizeCase('random/' + i, { endpoint: 'https://auth.example/authorize' + (next() % 2 ? '?' + query : ''), scopes: Array.from({ length: next() % 3 }, () => pick(tokens)), extra, state: pick(tokens), clientId: pick(tokens) },
    next() % 3 === 0 ? Array.from({ length: 1 + next() % 3 }, () => [pick(tokens.slice(0, 7)), pick(tokens)]) : undefined);
  const mcp = pick(mcps); const target = pick(targets);
  const parsed = L.parse(target); const base = L.parse(mcp);
  let verdict = 'Allowed';
  try { L.checkSecure(mcp, target); } catch { verdict = 'Insecure'; }
  add('random secure', row('S', flag(parsed), flag(parsed?.protocol === 'https:'), flag(L.isLoopbackHttp(mcp)), flag(L.isLoopbackHttp(target)), flag(base && parsed && base.hostname === parsed.hostname)), verdict);
}

// fixed boundary cases (counted apart from the rest)
const fixedStart = cases.length;
authorizeCase('fixed/no-extras', { endpoint: endpoints[0], extra: {} });
authorizeCase('fixed/one-extra', { endpoint: endpoints[0], extra: { prompt: 'consent' } });
authorizeCase('fixed/same-name', { endpoint: endpoints[0] }, [['prompt', 'a'], ['prompt', 'b']]);
authorizeCase('fixed/order', { endpoint: endpoints[0] }, [['b', '2'], ['a', '1']]);
authorizeCase('fixed/reserved-state', { endpoint: endpoints[0], extra: { state: 'evil' } });
authorizeCase('fixed/scope-none', { endpoint: endpoints[4], scopes: [] });
authorizeCase('fixed/scope-empty-word', { endpoint: endpoints[4], scopes: [''] });
authorizeCase('fixed/scope-some', { endpoint: endpoints[4], scopes: ['r'] });
for (const [label, header] of [['offset-0', 'scope=a'], ['after-comma', 'x=1,scope=a'], ['inside-name', 'Bearer xscope=a'], ['empty-quoted', 'Bearer scope=""'], ['unterminated', 'Bearer scope="a']])
  challengeCase('fixed/challenge/' + label, header, 'scope');
for (const resource of ['https://m.example/', 'https://m.example/a/']) {
  for (const hint of [undefined, 'https://m.example/pr']) {
    routes = new Map(); sendLog = [];
    await L.protectedResource(resource, resource, hint, signal);
    protectedCase('fixed/protected/' + resource + '/' + (hint ?? 'none'), new URL(resource), hint, [...sendLog]);
  }
}
for (const issuer of ['https://auth.example/', 'https://auth.example/a', 'https://auth.example/a//'])
  metaUrlCase('fixed/meta-url/' + issuer, new URL(issuer), await metaOrder('https://m.example/mcp', issuer));
const fixedCount = cases.length - fixedStart;

if (!runner) {
  console.log(cases.length + ' fixtures (' + fixedCount + ' fixed boundary cases) from the pinned Lair ranges');
} else {
  assert.ok(lane === 'hand' || lane === 'pruv');
  const run = spawnSync(runner, ['cases', lane], { input: cases.map(c => c.input).join('\n') + '\n', encoding: 'utf8', maxBuffer: 512 * 1024 * 1024 });
  if (run.error) throw run.error;
  if (run.status !== 0) throw Error(run.stderr || 'runner failed');
  const lines = run.stdout.trimEnd().split('\n');
  assert.equal(lines.length, cases.length);
  let differences = 0;
  for (const [i, fixture] of cases.entries()) {
    try {
      assert.deepStrictEqual(fixture.decode(lines[i]), fixture.expected);
    } catch (e) {
      if (differences++ < 12) console.error(i, fixture.label, lines[i].slice(0, 80), e.message.slice(0, 350));
    }
  }
  console.log(lane + ': ' + cases.length + ' fixtures, ' + differences + ' unexplained differences');
  process.exitCode = differences ? 1 : 0;
}
