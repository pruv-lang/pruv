import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync, writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {join} from 'node:path';

const [source, wirePath, seed = '2026', randomCount = '2000'] = process.argv.slice(2);
const lines = readFileSync(join(source, 'src/remote/oidc.ts'), 'utf8').split(/\r?\n/);

// One SHA-256 per selected line from Lair 417befa1.
const sections = [
  [
    28,
    [
      "96ed76fb5e6fa21edd25a6d976cdca6daad9e99c5acaf19a45b2b15614f5f238",
      "706b46278d158ce1797d98587ba3d889a5cc07c24c733830758a88611989a1c3"
    ]
  ],
  [
    32,
    [
      "9e76914473f9882677e06c678adfd82bd95ae5854f16008d540624ca04f69f91",
      "899c10c518af69abad1c0acc24d466f24b3866049944980c627a485e5e29ffb5",
      "6e7381a948f97b9027bf1c1a8fb174d89481cc26009a95f2d51c998ff1978fad",
      "e7339b9d8296bff39febadbe9aae6cd4ecbe3671c7bfd706a20225d075dec230",
      "f90c3357145a6ce6caa5d59e97036706a13eb2796baee651080275b33f6a5b38",
      "8931c8617d3794aba8f4053f62989fec4a90f6df46dcec964b07883f3a4d0f23",
      "686d28850ac80903f57ac616c7a497a571fc78988acec7c048cb334a6feb8605",
      "df3982fd610173599241fca93c7c866683f58f541eced1c2098102145477164c",
      "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
      "76ab4ec0b3ba79da1ec247dc9e53fb422bc37c6537dcd0e3a8eadc7013ef81b0",
      "e7d69b4c7180d1dfd33d343d2bf8a489180f6bc4b8538dcf6b8f00fe7ede72a0",
      "d69f07e46acd7c1c2d35530b5bf00c63071749413c9ac05b25ae4662a002426a",
      "804803330d0bde37a4f47dec2f13b4caef2e373b2d43c2dac87c10afe2702750",
      "66a626dfa0c30cc4bcccfc0eef81883a60684476d935daca522dc5c144a3f7f3",
      "209ce5a5cda68b228f90ae5cc0b590622e52f659a543b9da052b685a8b49dbef",
      "9388b1712a9325bf8b27a575a63152cab29f56004be5f2116cd6c4d35c7fcbbc",
      "edc5d6bc31ef17ba0b06722e3685e4c45c25b5cc3db5e1afb98355aab220a93e",
      "8cd305c7d92dbe69d726d0ffaab1880772d1722d198e4321ab7683174d37e062",
      "d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2"
    ]
  ],
  [
    232,
    [
      "180ebcdbdd206281ceb2aa3ea6a176061ed79547511843896b0470bf2eeb20e4",
      "4e7ce88409b48aa493e750499aa3ecbcc60a7aafc9002ce91497be1381562089",
      "ace3e1ec12734881e6e41e8b74a6bab6187b3a1d7c7a66f69512067f6d0dcc00",
      "31992970eab4622c1127d11a83838583b4ee09d663be6105ac0022424a53c6bf",
      "e694868d0f69f5563405e61b0027f7c44920423822283c08103bcabc3b747881",
      "11fe1a7251a0ac8795d093ebcee49d1cb02d989c254f058eb65e3e2e0e3d68e3",
      "f2030c757a3d886f6f8bc284eccdec4b2a6166b34e18b77df511b2c15f03798f",
      "d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2"
    ]
  ],
  [
    245,
    [
      "c5fba86f7a2b77f7b3b17a15adfeb9c792d324ad58979a5e51330d4c047344cd",
      "20895d9c7d894b125574105b13c487e96b936ff3cb1d0eca151f064435f1d8a4",
      "bdddd43aedd2204b400eda071e1dc1788994bbc03ca79053be9f10b38626a6c5",
      "c7827043cd5a4260c448b3e4f56329acea494c5e27c335ead46492a3830ef80e",
      "3c6f2d07293213b4129f4aa9edfb9b87a9b5f4a4308f84ba7c89ebd771faa5d0",
      "9fec461a2e2e208075ff870bfd9bd5bcb8907f67486b761adfce1dd1d9186a84",
      "8574c47b80b9151f7c465a1bb89238d9c99e18a00db979506bf71e4dbc257bf5",
      "0f221f5679bb08d3bcb4097c25d1b81fd263fae80f87f99c5bf93272f875f17c",
      "216c392deb93a4f8da6416dfaf62368e2e1f5f31b7f7cdbede29732fea4073cc",
      "ace3e1ec12734881e6e41e8b74a6bab6187b3a1d7c7a66f69512067f6d0dcc00",
      "3218304b2754df125e3ba719e94870747537e144a43a774680e614f08dc49ab3",
      "d89279de4260b59cf53f5b2d3b8412e6f96280702155a8a435a30e1023077bd7",
      "501e5a689f2ee2964ca75ef7041e3d9c9ee052fa63cc56a0858ce50803b8589b",
      "7662d25ccec558d22db2e5785b31ef7da5254f0876ef7ebe622044d1da78c049",
      "458a47184092eb3612860707dba0f583e5123ff5669e16552990aef4b0aa8523",
      "d4330c660f7b46d4edef7256c29a96b056d647b6fd7aea21faa35f0a80777d7e",
      "722bc95be6ff6bf45e5017c71883eb6509353d0e8c5b6acd90d0cbb0a6b67573",
      "090f75923b0ea9ceddff19735ad9966fab2f81f22ec00e7340b0a86243311eb9",
      "12c1d305886cb067f562ce2551dc4aeb748697074b66fd7e3176c8f0b41d096d",
      "737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20",
      "034038966ea54a52cbf97dfe39236b09a318dab2a41df9ae91a3b14208272b71",
      "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
      "ad261ccb9838d893647cd544ab225f9df049583e9d75c0acb4061cc24e95e276",
      "67cdb440b4d361ba716b2c74cde0db850a288a1eaf273b74b57fbd07e5688a4f",
      "d40375a2e2aad472958a92ec90240cbb535427f17f2946fc5caeb782f64b3837",
      "b7499f6b83c5e918871f0abaf1a204d6b799f4221476ad16a13d42c7b62aefab",
      "b52b85841729fe6b1ae632a65833782d4419591c804f0812eb22696ab433aa6b",
      "a101295a0dfc3669ece0727c023914bca3343b60f5f299e5cd926b68d69d5ec9",
      "c5a64611d0f79aa01c9e27cae908f208f1610d80e8138bfcd1baf70f50006371",
      "a8dcc5b00262ad09685f669ee79033b0590f5e16e22ebb4584cdc53070c471b7",
      "0eaad9d3d2f52796f10dc763390e572022dd8bfca279568b9e782e73bc83d4a8",
      "70cb09b4340010f21548e7d4c7c75883942539f244850f1bf52e88dae1bc07ac",
      "cd0acd376a0cce58fe8067e4b28d49b9be467f5b103c5e65d83ee0177a49f69c",
      "3acd2c09a4f627739af6191b5e48c61d538eefcd6eafcd04dac06ee8b29c1bf6",
      "e53e7b379f7338b5df03bdc0bd4656b56d5060ddf0b032b4d645f65127284833",
      "db31debddd5d8726870a8ccbfc93d22501d4e103482824429ac81beb24458f21",
      "f9dd83aad2d5cc8c540c5c7a9e91f9b2c7550d1498c1fa269300e9d83ce7b73b",
      "d9ebf90aaf497678db4a4b171b4c2fbb25c94292d4ebee7aea8ced12596424dc",
      "82e937d109cc482f1ff4d8c3695034d0fe5127ee768a872b37caaddf6049e059",
      "737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20",
      "00be5d99f34752e1c93da23c09e93cf0d1f174fa53b1ad9306a9abe4402c96b8",
      "d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2"
    ]
  ]
];
for (const [start, hashes] of sections) {
    hashes.forEach((hash, offset) => {
        const line = start + offset;
        assert.equal(createHash('sha256').update(lines[line - 1]).digest('hex'), hash, 'oidc.ts:' + line);
    });
}
const slice = (first, last) => lines.slice(first - 1, last).join('\n');
const load = (code, names, facts = {}) =>
    new Function(...Object.keys(facts), stripTypeScriptTypes(code) + '\nreturn {' + names + '};')(...Object.values(facts));
class OidcFailure extends Error {
    constructor(reason, message) { super(message); this.reason = reason; }
}
class WireError extends Error {}

const {checkUrl} = load(slice(29, 29) + '\n' + slice(32, 50), 'checkUrl',
    {WireError, wire: key => key});
const {decodeSegment} = load(slice(232, 239), 'decodeSegment',
    {OidcFailure, Buffer: {from: () => ({toString: () => '{}'})}});
const {clean, domain} = load(
    'function clean(email: unknown) { const claims = {email};\n' + slice(280, 280)
    + '\nreturn rawEmail !== null; }\nfunction domain(rawEmail: string) { const emailVerified = true;\n'
    + slice(282, 282) + '\nreturn domain; }', 'clean, domain');

const expected = {issuer: 'issuer', clientId: 'client', nonce: 'nonce', domains: [], jwksUri: '', allowHttp: false};
let header;
let claims;
let now;
const {verifyIdToken} = load(slice(28, 28) + '\n' + slice(245, 286).replace('export ', ''), 'verifyIdToken', {
    OidcFailure,
    decodeSegment: segment => segment === 'h' ? header : claims,
    Date: {now: () => now},
    pickKey: async () => ({}),
    createPublicKey: () => ({asymmetricKeyDetails: {modulusLength: 2048}}),
    verifySignature: () => true,
});
const messages = [
    ['token', 'ID 토큰 모양이 올바르지 않습니다.'],
    ['token', '지원하지 않는 서명 방식입니다.'],
    ['token', 'ID 토큰 머리글이 올바르지 않습니다.'],
    ['claims', '발급자가 맞지 않습니다.'],
    ['claims', '대상(aud)이 이 앱이 아닙니다.'],
    ['claims', '승인 대상(azp)이 맞지 않습니다.'],
    ['claims', 'ID 토큰이 만료됐습니다.'],
    ['claims', 'ID 토큰 발급 시각이 맞지 않습니다.'],
    ['claims', 'nonce 가 맞지 않습니다.'],
    ['claims', '계정 번호(sub)가 없습니다.'],
    ['domain', '허용된 이메일 도메인이 아닙니다.'],
];
async function verdict(token, facts) {
    try { await verifyIdToken(token, facts); return 0; }
    catch (error) {
        if (!(error instanceof OidcFailure)) throw error;
        const index = messages.findIndex(([reason, message]) => reason === error.reason && message === error.message);
        assert.notEqual(index, -1, error.message);
        return index + 1;
    }
}

const counts = new Map();
const rows = [];
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
function add(path, fields, result) {
    counts.set(path, (counts.get(path) ?? 0) + 1);
    rows.push([path, ...fields, result].map(value => typeof value === 'boolean' ? Number(value) : value).join(' '));
}
const base = {iss: 'issuer', aud: 'client', exp: 1000, iat: 1000, nonce: 'nonce',
    sub: 'subject', email: 'user@EXAMPLE.TEST', email_verified: true};

async function tokenCase(length, dots, alg, kid) {
    const prefix = dots === 2 ? 'h.c.' : '.'.repeat(dots);
    const token = prefix.padEnd(length, 's');
    header = {alg, kid};
    claims = base;
    now = 1000000;
    add('token', [token.length, dots, alg === 'RS256' ? 1 : alg === 'ES256' ? 2 : 0,
        kid === undefined ? 0 : typeof kid === 'string' ? 1 : 2, typeof kid === 'string' ? kid.length : 0],
        await verdict(token, expected));
}

function alphabetCase(segment) {
    let ok = true;
    try { decodeSegment(segment); }
    catch (error) {
        assert(error instanceof OidcFailure && error.reason === 'token');
        ok = false;
    }
    add('alphabet', [hex(segment)], ok);
}

function cleanCase(email) {
    assert(email.length <= 254);
    add('clean', [hex(email)], clean(email));
}

function domainCase(email, domains) {
    const value = domain(email);
    add('domain', [hex(email), hex(domains.join('\n'))], value !== '' && domains.includes(value));
}

function urlCase(url, allow) {
    const parsed = new URL(url);
    let code = 0;
    try { checkUrl(url, 'issuer', allow); }
    catch (error) {
        assert(error instanceof WireError);
        const codes = {'wireDoor.oidc.urlCredentials': 12, 'wireDoor.oidc.urlHttps': 13};
        assert(Object.hasOwn(codes, error.message));
        code = codes[error.message];
    }
    add('url', [parsed.protocol === 'https:' ? 1 : parsed.protocol === 'http:' ? 2 : 0,
        hex(parsed.hostname), Boolean(parsed.username || parsed.password), allow], code);
}

async function claimsCase(patch, domains = ['example.test'], ms = 1000000, specCode) {
    header = {alg: 'RS256'};
    claims = {...base, ...patch};
    now = ms;
    const code = await verdict('h.c.s', {...expected, domains});
    const aud = Array.isArray(claims.aud) ? claims.aud : [claims.aud];
    const time = value => Number.isInteger(value) && Math.abs(value) <= 8e12 ? [1, value] : [0, 0];
    const sub = typeof claims.sub === 'string';
    const email = typeof claims.email === 'string';
    add('claims', [claims.iss === expected.issuer, aud.length, aud.includes(expected.clientId),
        claims.azp !== undefined, claims.azp === expected.clientId, ...time(claims.exp), ...time(claims.iat),
        now, claims.nonce === expected.nonce, sub, sub ? claims.sub.length : 0, email, email ? claims.email.length : 0,
        hex(email ? claims.email : ''), claims.email_verified === true, domains.length !== 0,
        hex(domains.join('\n'))], specCode ?? code);
    return code;
}

for (const size of [16383, 16384, 16385]) await tokenCase(size, 2, 'RS256', undefined);
for (const size of [199, 200, 201]) await tokenCase(12, 2, 'ES256', 'é'.repeat(size));
await tokenCase(12, 2, 'RS256', '😀'.repeat(100));
await tokenCase(12, 2, 'RS256', '😀'.repeat(100) + 'x');
for (const size of [0, 1, 3]) await tokenCase(10, size, 'RS256', undefined);
for (const value of ['', 'AZaz09_-', 'a=', '+', 'é', 'a\n', 'a\r', '😀']) alphabetCase(value);
const whitespace = [0, 31, 32, 127, 0xa0, 0x1680, ...Array.from({length: 11}, (_, i) => 0x2000 + i),
    0x2028, 0x2029, 0x202f, 0x205f, 0x3000, 0xfeff];
for (const cp of [...whitespace, 0x85, 0x180e, 0x200b, 0x1f600]) cleanCase('a' + String.fromCodePoint(cp) + 'b');
cleanCase('');
for (const text of ['', '@', 'example.test', 'x@y@EXAMPLE.TEST', 'x@', '😀@EXAMPLE.TEST'])
    for (const list of [[], [''], ['example.test'], ['other', 'example.test'], ['EXAMPLE.TEST']]) domainCase(text, list);
const urls = ['https://example.test', 'https://user@example.test', 'https://:pw@example.test', 'http://localhost',
    'http://127.1', 'http://[::1]', 'http://example.test', 'ftp://localhost', 'http://user@localhost', 'file:///tmp'];
for (const url of urls) for (const allow of [false, true]) urlCase(url, allow);

const patches = [{}, {iss: 'other'}, {aud: []}, {aud: ['client']}, {aud: ['client', 'other']},
    {aud: ['client', 'other'], azp: 'client'}, {azp: null}, {azp: 'client'},
    ...[699, 700, 701, '1000', NaN].map(exp => ({exp})),
    ...[1299, 1300, 1301, '1000', NaN].map(iat => ({iat})),
    {nonce: null}, {sub: 1}, ...[0, 255, 256].map(n => ({sub: 'x'.repeat(n)})),
    {sub: '😀'.repeat(127) + 'x'}, {sub: '😀'.repeat(128)},
    {email: 'u\x01@example.test'}, {email: 'u\u2003@example.test'}, {email: 'x@y@EXAMPLE.TEST'},
    {email: 'x@'}, {email: 'example.test'}, {email: 4}, {email_verified: 'true'}, {email_verified: false},
    ...[253, 254, 255].map(n => ({email: 'x'.repeat(n - 13) + '@example.test'})),
    {iss: 'other', exp: 0, sub: ''}, {aud: [], azp: 'other', iat: 99999}];
for (const patch of patches) {
    await claimsCase(patch);
    await claimsCase(patch, []);
}
await claimsCase({}, ['example.test'], 1000001);
assert.equal(await claimsCase({exp: 700.5}, [], 1000000, 7), 0);
assert.equal(await claimsCase({iat: 1299.5}, [], 1000000, 8), 0);
assert.equal(await claimsCase({exp: Infinity}, [], 1000000, 7), 0);
assert.equal(await claimsCase({iat: -Infinity}, [], 1000000, 8), 0);
assert.equal(domain('u@K.example'), 'k.example');
assert.equal(domain('u@Ä.example'), 'ä.example');
assert.throws(() => checkUrl('not a URL', 'issuer', true), {message: 'wireDoor.oidc.urlInvalid'});

let state = Number(seed) >>> 0;
function draw(n) {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return Math.floor(state / 2 ** 32 * n);
}
const pick = items => items[draw(items.length)];
const chars = [...'Az09_-=+ /@é😀'];
for (let i = 0; i < Number(randomCount); i++) {
    await tokenCase(pick([24, 16384, 16385, 30 + draw(1000)]), pick([2, 2, 2, 1, 3]),
        pick(['RS256', 'ES256', 'other']), pick([undefined, 42, 'x'.repeat(195 + draw(11))]));
    alphabetCase(Array.from({length: draw(24)}, () => pick(chars.slice(0, draw(2) ? 7 : chars.length))).join(''));
    cleanCase('x'.repeat(draw(32)) + String.fromCodePoint(pick([...whitespace, 65, 0x85, 0x2010, 0x1f600])));
    const target = 'd' + draw(1000) + '.test';
    const domains = Array.from({length: draw(12)}, () => 'd' + draw(1000) + '.test');
    if (draw(2)) domains.splice(draw(domains.length + 1), 0, target);
    domainCase(pick(['user@', 'a@b@', '', '😀@']) + target.toUpperCase(), domains);
    urlCase(pick(urls).replace('example.test', 'd' + draw(1000) + '.test'), Boolean(draw(2)));
    await claimsCase(pick(patches), pick([[], ['example.test'], ['other.test']]), 1000000 + draw(3) - 1);
}
writeFileSync(wirePath, rows.join('\n') + '\n');
console.log('Node ' + rows.length + ' cases (' + [...counts].map(([path, count]) => path + ' ' + count).join(', ')
    + '); 4 KD time comparisons, 3 host-only assertions');
