import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { execFileSync } from 'node:child_process';
import { stripTypeScriptTypes } from 'node:module';

const [mode, lair, count, seed] = process.argv.slice(2);
const path = 'src/logic/google-client-json.ts';
const bytes = mode === 'copy' ? readFileSync(join(lair, path))
    : execFileSync('git', ['-C', lair, 'show', `fc7754176:${path}`]);
const sha = createHash('sha256').update(bytes).digest('hex');
if (sha !== 'fd52b5612687ca777d422b90522454b559c62f9c2829705d353ecad4ca44f929') {
    throw Error(`${path}: unexpected SHA-256 ${sha}`);
}
const cut = bytes.toString('utf8').split('\n').slice(8, 35).join('\n');
function load(ts) {
    const js = stripTypeScriptTypes(ts.replace(/^export /gm, ''));
    return Function(js + '\nreturn parseGoogleClientJson;')();
}
const oracle = load(cut);
const suffix = '.apps.googleusercontent.com';
const id = 'Keep-Case' + suffix;
const web = { client_id: id };
const withClient = client => JSON.stringify({ installed: client });
const withId = client_id => withClient({ client_id });
const padded = (length, astral = false) => {
    const n = length - suffix.length;
    return (astral ? '🙂'.repeat(n >> 1) + 'x'.repeat(n & 1) : 'x'.repeat(n)) + suffix;
};
const uriList = count => Array.from({ length: count }, (_, i) => `http://localhost:${43000 + i}/invented`);

const fixed = [
    ['malformed', '{"installed":'],
    ['empty-text', ''],
    ['null-root', 'null'],
    ['array-root', '[]'],
    ['scalar-root', '42'],
    ['string-root', '"installed"'],
    ['boolean-root', 'true'],
    ['service-account-before-token', '{"type":"service_account","refresh_token":null}'],
    ['token-null', '{"refresh_token":null}'],
    ['token-zero', '{"refresh_token":0}'],
    ['token-empty', '{"refresh_token":""}'],
    ['prefer-installed', JSON.stringify({ installed: {client_id: 'Installed' + suffix}, web })],
    ['invalid-installed-good-web', JSON.stringify({ installed: { client_id: false }, web })],
    ['nonrecord-installed-good-web', JSON.stringify({ installed: [{ client_id: id }], web })],
    ['neither-record', '{"installed":null,"web":1}'],
    ['empty-record', withClient({})],
    ['suffix-only', withId(suffix)],
    ['suffix-case', withId('x.APPS.GOOGLEUSERCONTENT.COM')],
    ['id-256', withId(padded(256))],
    ['id-257', withId(padded(257))],
    ['id-astral-256', withId(padded(256, true))],
    ['id-astral-257', withId(padded(257, true))],
    ['secret-512', withClient({ client_id: id, client_secret: 's'.repeat(512) })],
    ['secret-513', withClient({ client_id: id, client_secret: 's'.repeat(513) })],
    ['secret-astral-512', withClient({ client_id: id, client_secret: '🙂'.repeat(256) })],
    ['secret-astral-513', withClient({ client_id: id, client_secret: '🙂'.repeat(256) + 's' })],
    ['secret-empty', withClient({ client_id: id, client_secret: '' })],
    ['secret-number', withClient({ client_id: id, client_secret: 12 })],
    ['secret-control-preserved', withClient({ client_id: id, client_secret: ' \u0000\u0085\ufeff ' })],
    ['uri-31', withClient({ client_id: id, redirect_uris: uriList(31) })],
    ['uri-32', withClient({ client_id: id, redirect_uris: uriList(32) })],
    ['uri-33', withClient({ client_id: id, redirect_uris: uriList(33) })],
    ['uri-wrong-type-at-32', withClient({ client_id: id, redirect_uris: [...uriList(32), null] })],
    ['uri-duplicates-empty-whitespace', withClient({ client_id: id, redirect_uris: ['', ' one ', ' one '] })],
    ['uri-nonarray', withClient({ client_id: id, redirect_uris: { length: 0 } })],
    ['duplicate-client-wins', `{"installed":null,"installed":{"client_id":"${id}"}}`],
    ['duplicate-id-wins', `{"web":{"client_id":false,"client_id":"${id}"}}`],
    ['duplicate-id-last-invalid', `{"web":{"client_id":"${id}","client_id":false}}`],
    ['escaped-token-key', `{"refresh_\\u0074oken":null,"web":{"client_id":"${id}"}}`],
    ['prototype-is-data', `{"__proto__":{"refresh_token":null},"web":{"client_id":"${id}"}}`],
    ['lone-surrogates', withClient({ client_id: '\ud800' + id, client_secret: '\udc00', redirect_uris: ['\ud800', '\udfff', '🙂'] })],
    ['number-tags', `{"unused":[-0,1e999,-1e999,1.25,true,false,null],"web":{"client_id":"${id}"}}`],
    ...[0x0000, 0x001f, 0x0020, 0x007f, 0x0085, 0x009f, 0x00a0, 0x1680, 0x180e,
        0x2000, 0x200a, 0x200b, 0x2028, 0x2029, 0x202f, 0x205f, 0x3000, 0xfeff]
        .map(unit => [`id-unit-${unit.toString(16)}`, withId(String.fromCharCode(unit) + id)]),
];
let state = Number(seed) >>> 0;
function pick(n) {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return (state >>> 8) % n;
}
const sample = xs => xs[pick(xs.length)];
const types = [null, false, true, 0, 1.5, [], {}, ''];
const ids = [id, suffix, padded(256), padded(257), padded(256, true), false, null, {}, '',
    'mixed-case.Apps.googleusercontent.com', '\udfff' + id, '\u0081' + id,
    '\ufeff' + id, 'X#' + suffix, '⛄' + id];
const secrets = [null, [], 42, false, 'x', '', '\u001f\udbff', 's'.repeat(512), 's'.repeat(513), '🙂'.repeat(256)];
function randomClient() {
    if (pick(4) === 0) return sample(types);
    const client = {};
    if (pick(6)) client.client_id = sample(ids);
    if (pick(3)) client.client_secret = sample(secrets);
    if (pick(3)) {
        if (pick(6) === 0) {
            client.redirect_uris = sample(types);
        } else {
            const uris = Array.from({ length: pick(36) },
                () => sample(['', ' x ', 'http://localhost:1234/invented', '\ud800']));
            if (pick(5) === 0) uris.push(sample(types));
            client.redirect_uris = uris;
        }
    }
    return client;
}
function random(i) {
    const root = {};
    if (pick(4)) root.installed = randomClient();
    if (pick(4)) root.web = randomClient();
    if (!pick(13)) root.type = sample(['service_account', 'authorized_user', null, false]);
    if (!pick(9)) root.refresh_token = sample(types);
    const raw = JSON.stringify(root);
    switch (pick(15)) {
        case 0: return [`seed-${i}`, raw + '!'];
        case 1: return [`seed-${i}`, JSON.stringify(sample(types))];
        default: return [`seed-${i}`, raw];
    }
}

// Encode raw UTF-16 units, including unpaired surrogates. The host sees a tagged tree.
function string(value) {
    let out = 's';
    for (let i = 0; i < value.length; i++) out += value.charCodeAt(i).toString(16).padStart(4, '0');
    return out;
}
function tree(value, probes) {
    if (value === null) return 'n';
    switch (typeof value) {
        case 'boolean': return value ? 'b1' : 'b0';
        case 'number': {
            const double = Buffer.alloc(8);
            double.writeDoubleBE(value);
            return 'd' + double.toString('hex');
        }
        case 'string': {
            const encoded = string(value);
            // Probe all string values equally, regardless of field name or selected kind.
            const validId = value.length > 0 && value.length <= 256
                && !/[\s\u0000-\u001f\u007f-\u009f]/.test(value) && value.endsWith(suffix);
            probes.push([encoded, `${+validId} ${+(value.length > 0 && value.length <= 512)}`]);
            return encoded;
        }
        case 'object': {
            if (Array.isArray(value)) return ['a' + value.length, ...value.map(x => tree(x, probes))].join(' ');
            const entries = Object.entries(value);
            return ['o' + entries.length, ...entries.flatMap(([k, v]) => [string(k), tree(v, probes)])].join(' ');
        }
        default: throw Error('non-JSON type');
    }
}
function encodeResult(result) {
    if (!result.ok) return 'err ' + result.error;
    const secret = Object.hasOwn(result, 'secret') ? string(result.secret) : '-';
    return ['ok', result.kind, string(result.clientId), secret,
        result.redirectUris.length, ...result.redirectUris.map(string)].join(' ');
}
function decoded(raw, probes) {
    let value;
    try { value = JSON.parse(raw); } catch { return 'failed'; }
    return tree(value, probes);
}

const mutants = [
    ['favor-web', 'prefer-installed', "isRecord(root.installed) ? 'installed' : isRecord(root.web) ? 'web'",
        "isRecord(root.web) ? 'web' : isRecord(root.installed) ? 'installed'"],
    ['fallback-after-invalid-installed', 'invalid-installed-good-web',
        "const kind = isRecord(root.installed) ?",
        "const kind = isRecord(root.installed) && !(isRecord(root.web) && (typeof root.installed.client_id !== 'string' || root.installed.client_id.length < 1 || root.installed.client_id.length > MAX_CLIENT_ID || BAD_CHARACTERS.test(root.installed.client_id) || !root.installed.client_id.endsWith(CLIENT_ID_SUFFIX))) ?"],
    ['token-truthiness', 'token-null', "'refresh_token' in root", 'root.refresh_token'],
    ['array-is-record', 'array-root', ' && !Array.isArray(value)', ''],
    ['count-utf8-bytes', 'id-astral-256', 'clientId.length > MAX_CLIENT_ID', 'Buffer.byteLength(clientId) > MAX_CLIENT_ID'],
    ['lowercase-suffix', 'suffix-case', 'clientId.endsWith(CLIENT_ID_SUFFIX)', 'clientId.toLowerCase().endsWith(CLIENT_ID_SUFFIX)'],
    ['reject-suffix-alone', 'suffix-only', 'clientId.length < 1', 'clientId.length <= CLIENT_ID_SUFFIX.length'],
    ['emit-empty-secret', 'secret-empty', '...(secret ? { secret } : {})', '...(secret !== undefined ? { secret } : {})'],
    ['trim-uri', 'uri-duplicates-empty-whitespace', '(uris as string[]).slice(0, MAX_REDIRECT_URIS)',
        '(uris as string[]).slice(0, MAX_REDIRECT_URIS).map(x => x.trim())'],
    ['truncate-before-type-check', 'uri-wrong-type-at-32', 'uris.every(item =>',
        'uris.slice(0, MAX_REDIRECT_URIS).every(item =>'],
];
const kills = mutants.map(([name, label, before, after]) => {
    if (cut.split(before).length !== 2) throw Error(`non-unique mutation: ${name}`);
    const [, raw] = fixed.find(case_ => case_[0] === label);
    if (encodeResult(load(cut.replace(before, after))(raw)) === encodeResult(oracle(raw))) {
        throw Error(`surviving mutant: ${name}`);
    }
    return [name, label];
});
const cases = [...fixed, ...Array.from({ length: Number(count) }, (_, i) => random(i))].map(([label, raw]) => {
    const probes = [];
    const input = decoded(raw, probes);
    return { label, input, expected: encodeResult(oracle(raw)), probes };
});
console.log(JSON.stringify({ cases, kills, fixed: fixed.length }));
