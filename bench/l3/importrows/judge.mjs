import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [copy, seed = '1', random = '600'] = process.argv.slice(2);
assert(copy, 'usage: node judge.mjs LAIR_COPY [SEED] [RANDOM]');
const COMMIT = '15d7f777';
const SOURCES = [
  "src/desktop/browser/import/chromium-read.ts",
  "src/desktop/browser/import/firefox-read.ts"
];
const pinned = {
  "src/desktop/browser/import/chromium-read.ts": [
    [
      20,
      [
        "const EPOCH_GAP = 11644473600;",
        "const SAME_SITE: Record<number, ImportCookie['sameSite']> = { 0: 'no_restriction', 1: 'lax', 2: 'strict' };"
      ]
    ],
    [
      27,
      [
        "function num(v: Val | undefined): number {",
        "  return typeof v === 'number' ? v : typeof v === 'bigint' ? Number(v) : 0;",
        "}",
        "",
        "function text(v: Val | undefined): string {",
        "  return typeof v === 'string' ? v : '';",
        "}",
        "",
        "function bytes(v: Val | undefined): Uint8Array {",
        "  return v instanceof Uint8Array ? v : typeof v === 'string' ? Buffer.from(v, 'utf8') : new Uint8Array(0);",
        "}"
      ]
    ],
    [
      110,
      [
        "function cookieVersion(db: DatabaseSync): number {",
        "  try {",
        "    const row = db.prepare(\"SELECT value FROM meta WHERE key = 'version'\").get() as unknown as Row | undefined;",
        "    const v = row?.value;",
        "    return typeof v === 'string' ? Number.parseInt(v, 10) || 0 : num(v);",
        "  } catch { return 0; }",
        "}",
        "",
        "function toCookie(row: Row, value: string): ImportCookie {",
        "  const hostKey = text(row.host_key);",
        "  const host = hostKey.replace(/^\\.+/, '');",
        "  const path = text(row.path).startsWith('/') ? text(row.path) : `/${text(row.path)}`;",
        "  const secure = num(row.is_secure) === 1;",
        "  const https = secure || num(row.source_scheme) === 2;",
        "  const cookie: ImportCookie = {",
        "    url: `${https ? 'https' : 'http'}://${host}${path}`,",
        "    name: text(row.name), value, path, secure, httpOnly: num(row.is_httponly) === 1,",
        "    sameSite: SAME_SITE[num(row.samesite)] ?? 'unspecified',",
        "  };",
        "  if (hostKey.startsWith('.')) cookie.domain = hostKey;",
        "  const expires = num(row.expires_utc);",
        "  if (expires !== 0) cookie.expirationDate = expires / 1e6 - EPOCH_GAP;",
        "  return cookie;",
        "}"
      ]
    ]
  ],
  "src/desktop/browser/import/firefox-read.ts": [
    [
      9,
      [
        "const COOKIE_BATCH = 1000;",
        "const REQUIRED_COLUMNS = ['name', 'value', 'host', 'path', 'expiry', 'isSecure', 'isHttpOnly', 'sameSite', 'originAttributes'];"
      ]
    ],
    [
      58,
      [
        "const num = (v: unknown): number => (typeof v === 'bigint' ? Number(v) : typeof v === 'number' ? v : 0);",
        "",
        "function sameSiteOf(v: number): ImportCookie['sameSite'] {",
        "  return v === 0 ? 'no_restriction' : v === 1 ? 'lax' : v === 2 ? 'strict' : 'unspecified';",
        "}",
        "",
        "export const readFirefoxCookies: ReadFirefoxCookies = async (profile, ctx) => {",
        "  const db = await openDbCopy(join(profile.path, 'cookies.sqlite'), ctx.tempDir);",
        "  try {",
        "    const version = num((db.prepare('PRAGMA user_version').get() as Record<string, unknown> | undefined)?.user_version);",
        "    const cols = new Set((db.prepare('PRAGMA table_info(moz_cookies)').all() as { name: unknown }[]).map(c => String(c.name)));",
        "    if (!REQUIRED_COLUMNS.every(c => cols.has(c))) throw new ImportFailure('unsupported');",
        "    const optional = ['rawSameSite', 'schemeMap', 'isPartitionedAttributeSet'].filter(c => cols.has(c));",
        "    const stmt = db.prepare(`SELECT ${[...REQUIRED_COLUMNS, ...optional].join(', ')} FROM moz_cookies`);",
        "    stmt.setReadBigInts(true);",
        "",
        "    const now = Date.now() / 1000;",
        "    let batch: ImportCookie[] = [];",
        "    let container = 0;",
        "    let partitioned = 0;",
        "    for (const row of stmt.iterate() as Iterable<Record<string, unknown>>) {",
        "      const expiry = num(row.expiry);",
        "      const expirationDate = Math.floor(version >= 16 ? expiry / 1000 : expiry);",
        "      if (expirationDate <= now) continue;",
        "",
        "      const origin = typeof row.originAttributes === 'string' ? row.originAttributes : '';",
        "      const attrs = new URLSearchParams(origin.startsWith('^') ? origin.slice(1) : '');",
        "      if (attrs.has('userContextId')) { container++; continue; }",
        "      if (attrs.has('partitionKey') || num(row.isPartitionedAttributeSet) === 1) { partitioned++; continue; }",
        "      if (attrs.has('firstPartyDomain') || attrs.has('privateBrowsingId') || attrs.has('geckoViewUserContextId')) { container++; continue; }",
        "",
        "      let sameSite = sameSiteOf(num(row.sameSite));",
        "      if (cols.has('rawSameSite') && num(row.sameSite) === 1 && num(row.rawSameSite) === 0) sameSite = 'unspecified';",
        "",
        "      const schemeMap = cols.has('schemeMap') ? num(row.schemeMap) : 0;",
        "      const https = num(row.isSecure) === 1 || ((schemeMap & 2) !== 0 && (schemeMap & 1) === 0);",
        "      const host = String(row.host ?? '');",
        "      const path = typeof row.path === 'string' && row.path !== '' ? row.path : '/';",
        "      const cookie: ImportCookie = {",
        "        url: `${https ? 'https' : 'http'}://${host.replace(/^\\./, '')}/`,",
        "        name: String(row.name ?? ''), value: String(row.value ?? ''), path,",
        "        secure: num(row.isSecure) === 1, httpOnly: num(row.isHttpOnly) !== 0,",
        "        sameSite, expirationDate,",
        "      };",
        "      if (host.startsWith('.')) cookie.domain = host;",
        "      batch.push(cookie);",
        "      if (batch.length >= COOKIE_BATCH) { await ctx.sink.cookies(batch); batch = []; }",
        "    }",
        "    if (batch.length) await ctx.sink.cookies(batch);",
        "    if (container) ctx.sink.skip('cookies', 'container', container);",
        "    if (partitioned) ctx.sink.skip('cookies', 'partitioned', partitioned);",
        "  } finally {",
        "    db.close();",
        "  }",
        "};"
      ]
    ]
  ]
};

const checked = SOURCES.map(source => {
    const lines = readFileSync(join(copy, source), 'utf8').split(/\r?\n/);
    for (const [start, expected] of pinned[source]) {
        expected.forEach((line, i) => assert.equal(lines[start - 1 + i], line,
            `${COMMIT} ${source}:${start + i}`));
    }
    return (start, end = start) => {
        for (let line = start; line <= end; line++) {
            assert(pinned[source].some(([at, block]) => line >= at && line < at + block.length));
        }
        return lines.slice(start - 1, end).join('\n');
    };
});

const [chromium, firefox] = checked;
const compile = (source, ...args) => new Function(`return ${stripTypeScriptTypes(
    `(function(${args.join(',')}) {\n${source}\n})`)};`)();
const makeChromium = compile(
    [chromium(20, 21), chromium(27, 37), chromium(110, 133),
        'return { EPOCH_GAP, num, text, bytes, cookieVersion, toCookie };'].join('\n'));
const c = makeChromium();
const makeFirefox = compile(
    [firefox(9, 10), firefox(58, 63),
        firefox(64, 112).replace(/^export /, ''), 'return readFirefoxCookies;'].join('\n'),
    'openDbCopy', 'Date', 'join');
const fxExpiry = compile(
    [firefox(58), firefox(79, 80), 'return expirationDate;'].join('\n'), 'row', 'version');

const site = value => ['no_restriction', 'lax', 'strict', 'unspecified'].indexOf(value);
const cases = [];
const hex = value => Buffer.from(value, 'utf8').toString('hex') || '-';
function add(op, args, expected) {
    assert.notEqual(expected, undefined);
    cases.push({
        input: [op, ...args.map(v => typeof v === 'string' ? hex(v) :
            typeof v === 'boolean' ? Number(v) : v)].join(' '),
        expected: typeof expected === 'number' ? String(expected) :
            typeof expected === 'boolean' ? String(Number(expected)) : hex(expected),
    });
}

function version(isText, text, number, throws = false) {
    const db = { prepare() {
        if (throws) throw Error('unavailable');
        return { get: () => ({ value: isText ? text : number }) };
    } };
    add('cookie_version', [isText, text, number], c.cookieVersion(db));
}

function chromiumRow(host, path, secure, scheme, expiry, sameSite) {
    const row = c.toCookie({ host_key: host, path, is_secure: +secure, source_scheme: scheme,
        expires_utc: expiry, samesite: sameSite }, '');
    add('chromium_cookie_url', [c.text(host), c.text(path), secure, scheme], row.url);
    add('chromium_has_domain', [c.text(host)], Object.hasOwn(row, 'domain'));
    add('chromium_expiry', [expiry], Math.floor(row.expirationDate ?? 0));
    add('same_site_code', [sameSite], site(row.sameSite));
}

const required = ['name', 'value', 'host', 'path', 'expiry', 'isSecure', 'isHttpOnly', 'sameSite', 'originAttributes'];
async function firefoxRow(row, version, now) {
    const cookies = [];
    const skips = [];
    const keys = [...required, ...Object.keys(row)];
    const db = {
        prepare(sql) {
            if (sql === 'PRAGMA user_version') return { get: () => ({ user_version: version }) };
            if (sql === 'PRAGMA table_info(moz_cookies)') return { all: () => keys.map(name => ({ name })) };
            assert.match(sql, /^SELECT /);
            return { iterate: () => [row], setReadBigInts() {} };
        },
        close() {},
    };
    await makeFirefox(async () => db, { now: () => now }, join)({ path: '' }, {
        sink: {
            cookies: batch => cookies.push(...batch),
            skip: (_part, reason, count) => skips.push([reason, count]),
        },
    });
    return [cookies[0], skips[0]?.[0]];
}
async function firefoxCase(row, version, now) {
    const origin = typeof row.originAttributes === 'string' ? row.originAttributes : '';
    const args = [row.expiry, version, now, origin, row.isPartitionedAttributeSet ?? 0];
    const [cookie, skip] = await firefoxRow(row, version, now);
    add('firefox_expiry', [row.expiry, version], fxExpiry(row, version));
    add('firefox_row_code', args, cookie ? 0 : skip === 'container' ? 2 : skip === 'partitioned' ? 3 : 1);

    // A live row allows the same original block to reach its field decisions.
    const fieldRow = { ...row, expiry: 1, originAttributes: '', isPartitionedAttributeSet: 0 };
    // The actual string "/" and the default "/" have the same output. Use a non-default sentinel for that input.
    if (fieldRow.path === '/') fieldRow.path = '/sentinel';
    const [fields] = await firefoxRow(fieldRow, 15, 0);
    const host = String(row.host ?? '');
    add('firefox_url', [host, row.isSecure === 1, row.schemeMap ?? 0], fields.url);
    add('firefox_has_domain', [host], Object.hasOwn(fields, 'domain'));
    add('firefox_path_default', [typeof row.path === 'string', c.text(row.path)], fields.path === '/');
    add('firefox_same_site', [Object.hasOwn(row, 'rawSameSite'), row.sameSite, row.rawSameSite ?? 0], site(fields.sameSite));
}

add('epoch_gap', [], c.EPOCH_GAP);
for (const kind of [0, 1, 2, -1]) {
    add('num_of', [kind, 79], c.num(kind === 0 ? 79 : kind === 1 ? 79n : '79'));
}
for (const value of ['', '+', '.', ' +104z', '\t\r\n-42.5', '0x10', '00016', 'é9', '9007199254740991']) {
    version(true, value, 19);
}
version(false, '99', 24);
version(false, '', 0, true);
for (const host of ['', '.', '...예🙂|\n', 'example.org', null]) {
    for (const path of ['', '/길', 'a|b\n', null]) {
        chromiumRow(host, path, path === '/길', 1, 0, -1);
        chromiumRow(host, path, false, 2, 11644473601999900n, 2);
    }
}
for (const expiry of [-1000001, -1, 1, 999999, 1000000, 1000001]) chromiumRow('h', '/', false, 0, expiry, 0);

const origins = ['', 'userContextId=4', '^userContextId', '^?userContextId=4', '^??userContextId=4',
    '^user%43ontextId=x', '^%75serContextId=x', '^user+ContextId=x', '^user%20ContextId=x',
    '^user%43ontextId%00=x', '^user%2543ontextId=x', '^user%4ZontextId=x', '^userContextId%=x',
    '^%FFuserContextId=x', '^partition%4bey=x', '^%70artitionKey=x', '^x=userContextId',
    '^=userContextId&&partitionKey=x=y', '^x=%26userContextId=x', '^x=é&&privateBrowsingId=0',
    '^firstPartyDomain=', '^geckoViewUserContextId', '^partitionKey=x&firstPartyDomain=y',
    '^partitionKey=x&userContextId=y', '^firstPartyDomain=x&firstPartyDomain=y'];
const base = { expiry: 9, host: '..예🙂', path: '/', isSecure: 0, schemeMap: 2, sameSite: 1, rawSameSite: 0 };
for (const originAttributes of origins) {
    for (const flag of [0, 1, 2]) {
        await firefoxCase({ ...base, originAttributes, isPartitionedAttributeSet: flag }, 15, 8999);
    }
}
for (const versionNumber of [15, 16, 17]) {
    for (const [expiry, now] of [[9000, 9000], [9000, 8999], [8999, 9000], [-1, -1000], [-1, -1], [0, -1], [0, 0]]) {
        await firefoxCase({ ...base, expiry, originAttributes: '^userContextId=1' }, versionNumber, now);
    }
}

let state = Number(BigInt.asUintN(32, BigInt(seed)));
function rand(n) {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return (state >>> 8) % n;
}
const pick = values => values[rand(values.length)];
for (let i = 0; i < Number(random); i++) {
    const host = pick(['', '.', '..a', 'x', '...한|🙂', null, 3]);
    const path = pick(['', 'path', '/a', '/한\n🙂', null, 99]);
    const sameSite = rand(7) - 2;
    const secure = rand(2);
    chromiumRow(host, path, !!secure, rand(4), rand(8000000) - 4000000, sameSite);
    version(!!rand(2), pick([' +', ' -', '\t', '']) + rand(100000) + pick(['', 'xyz', '🙂']), rand(1000));
    const row = { expiry: rand(20000) - 10000, originAttributes: pick(origins),
        isPartitionedAttributeSet: rand(3), sameSite, host, path, isSecure: secure };
    if (rand(2)) row.rawSameSite = rand(3);
    if (rand(2)) row.schemeMap = rand(10) - 3;
    await firefoxCase(row, 15 + rand(3), rand(25000) - 12500);
}
console.error(`Lair ${COMMIT}: exact source lines asserted; seed ${seed}`);
console.log(JSON.stringify(cases));
