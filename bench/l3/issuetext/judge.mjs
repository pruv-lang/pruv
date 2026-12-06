import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const [source, seed, count] = process.argv.slice(2);
const pinned = {
  "10": "const BODY_CHARS = 10_000;",
  "11": "const COMMENT_CHARS = 2_000;",
  "13": "export const ISSUE_SEARCH_CHARS = 200;",
  "16": "const LINEAR_KEY = /^[A-Za-z][A-Za-z0-9]*-\\d+$/;",
  "17": "const JIRA_KEY = /^[A-Za-z][A-Za-z0-9_]*-\\d+$/;",
  "25": "const str = (value: unknown, max = 500): string => typeof value === 'string' ? value.slice(0, max).replace(/[\\u0000-\\u001f\\u007f\\u0085\\u2028\\u2029]+/g, ' ') : '';",
  "27": "const cutText = (value: unknown, max: number): { body: string; truncated: boolean } => {",
  "28": "  const body = typeof value === 'string' ? value.replace(/\\r\\n/g, '\\n') : '';",
  "29": "  return { body: body.slice(0, max), truncated: body.length > max };",
  "30": "};",
  "40": "    const item: LinearSourceConfig = { at: linear.at.slice(0, 40) };",
  "41": "    if (typeof linear.viewer === 'string') item.viewer = linear.viewer.slice(0, 200);",
  "42": "    if (typeof linear.org === 'string') item.org = linear.org.slice(0, 200);",
  "43": "    if (typeof linear.tokenStamp === 'string' && /^[a-f\\d]{16}$/.test(linear.tokenStamp)) item.tokenStamp = linear.tokenStamp;",
  "49": "    const item: JiraSourceConfig = { kind: jira.kind, site, at: jira.at.slice(0, 40) };",
  "50": "    if (typeof jira.email === 'string' && jira.email) item.email = jira.email.slice(0, 320);",
  "51": "    if (typeof jira.apiBase === 'string' && /^https:\\/\\/api\\.atlassian\\.com\\/ex\\/jira\\/[A-Za-z0-9-]{8,64}$/.test(jira.apiBase)) item.apiBase = jira.apiBase;",
  "52": "    if (typeof jira.viewer === 'string') item.viewer = jira.viewer.slice(0, 200);",
  "53": "    if (typeof jira.tokenStamp === 'string' && /^[a-f\\d]{16}$/.test(jira.tokenStamp)) item.tokenStamp = jira.tokenStamp;",
  "71": "export const validJiraEmail = (value: unknown): value is string => typeof value === 'string' && value.length <= 320 && /^[^\\s@]+@[^\\s@]+$/.test(value);",
  "120": "function statusError(status: number): WireError {",
  "121": "  if (status === 401) return fail(wire('wireWork.issue.http401'));",
  "122": "  if (status === 403) return fail(wire('wireWork.issue.http403'));",
  "123": "  if (status === 404) return fail(wire('wireWork.issue.http404'));",
  "124": "  if (status === 429) return fail(wire('wireWork.issue.http429'));",
  "125": "  return fail(wire('wireWork.issue.httpOther', { status }));",
  "126": "}",
  "135": "    const type = str(obj(obj(errors[0])?.extensions)?.type, 80).toLowerCase();",
  "136": "    if (reply.status === 401 || type.includes('authentication')) throw fail(wire('wireWork.issue.http401'));",
  "137": "    if (reply.status === 403 || type.includes('forbidden')) throw fail(wire('wireWork.issue.http403'));",
  "138": "    if (reply.status === 429 || type.includes('ratelimit')) throw fail(wire('wireWork.issue.http429'));",
  "139": "    throw reply.status >= 400 && reply.status !== 400 ? statusError(reply.status) : fail(wire('wireWork.issue.shape'));",
  "174": "  const query = search.trim().slice(0, ISSUE_SEARCH_CHARS).trim();",
  "238": "  const cloudId = str(obj(tenant.json)?.cloudId, 80);",
  "239": "  if (tenant.status !== 200 || !/^[A-Za-z0-9-]{8,64}$/.test(cloudId)) throw fail(wire('wireWork.issue.http401'));",
  "257": "const jiraQuote = (value: string): string => value.replace(/[\\u0000-\\u001f\\u007f]/g, ' ').replace(/\\\\/g, '\\\\\\\\').replace(/\"/g, '\\\\\"');",
  "261": "  const query = search.trim().slice(0, ISSUE_SEARCH_CHARS).trim();",
  "262": "  const open = 'statusCategory != Done ORDER BY updated DESC';",
  "263": "  const jql = !query ? `assignee = currentUser() AND ${open}` : JIRA_KEY.test(query) ? `key = \"${jiraQuote(query.toUpperCase())}\"` : `text ~ \"${jiraQuote(query)}\" AND ${open}`;"
};
const lines = readFileSync(source, 'utf8').split(/\r?\n/);
for (const [number, expected] of Object.entries(pinned)) {
  assert.equal(lines[number - 1], expected, `Lair issue-sources.ts:${number}`);
}
const line = n => lines[n - 1];
const block = (start, end) => lines.slice(start - 1, end).join('\n');
const regex = n => line(n).match(/\.test\(/) ?
  line(n).match(/&& (\/.*\/)\.test\(/)[1] : line(n).split(' = ')[1].slice(0, -1);

const oracle = new Function([
  line(13).replace('export ', ''), block(16, 17),
  line(25).replace(': unknown', '').replace('): string', ')'),
  block(27, 30).replace(': unknown', '').replace(': number', '')
    .replace(': { body: string; truncated: boolean }', ''),
  line(71).replace('export ', '').replace(': unknown', '').replace(': value is string', ''),
  line(257).replace(': string', '').replace('): string', ')'),
  `const codes = {http401: 1, http403: 2, http404: 3, http429: 4, httpOther: 5, shape: 6};
   const wire = key => codes[key.split('.').at(-1)];
   const fail = code => code;`,
  block(120, 126).replace(': number', '').replace(': WireError', ''),
  `function linear(reply, type) {
     const direct = statusError;
     const statusErrorForBranch = status => 10 + direct(status);
     try { ${block(136, 139).replace('statusError(', 'statusErrorForBranch(')} }
     catch (code) { return code; }
   }`,
  `function tenant(tenant, cloudId) {
     try { ${line(239)} } catch (code) { assertHttp401(code); return false; }
     return true;
   }
   function tenantRaw(status, raw) {
     const tenantReply = {status, json: {cloudId: raw}};
     const obj = value => value;
     ${line(238).replace('tenant.json', 'tenantReply.json')}
     return tenant(tenantReply, cloudId);
   }
   function assertHttp401(code) { if (code !== 1) throw Error('Unexpected tenant error'); }`,
  `return {
    clean_str: str, cut_text: (s, max) => cutText(s, max).body,
    cut_truncated: (s, max) => cutText(s, max).truncated,
    linear_key_ok: s => LINEAR_KEY.test(s), jira_key_ok: s => JIRA_KEY.test(s),
    token_stamp_ok: s => ${regex(43)}.test(s), api_base_ok: s => ${regex(51)}.test(s),
    email_ok: validJiraEmail, status_code: statusError,
    linear_error_code: (status, type) => linear({status}, type),
    jira_quote: jiraQuote,
    search_query: search => { ${line(174)} return query; },
    jql: search => { ${block(261, 263)} return jql; },
    cloud_id_ok: cloudId => tenant({status: 200}, cloudId),
    tenant_ok: (status, valid) => tenant({status}, valid ? 'abcd-123' : ''),
    tenant_clean: tenantRaw,
    slice_units: (s, max) => s.slice(0, max),
  };`
].join('\n'))();

for (const [index, max] of [[40, 40], [41, 200], [42, 200], [49, 40], [50, 320], [52, 200]]) {
  assert.ok(line(index).includes(`.slice(0, ${max})`));
}
assert.equal(regex(43), regex(53));

const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
const encode = value => typeof value === 'string' ? hex(value) :
  typeof value === 'boolean' ? Number(value) : value;

// A UTF-16 slice may retain a high surrogate. Assert that removing it produces
// the same result as slicing one unit earlier, then render that portable result.
function emit(op, args, kind = 'boundary', wireArgs = args) {
  const result = oracle[op](...args);
  let expected = result;
  if (typeof result === 'string' && /[\ud800-\udbff]/u.test(result)) {
    kind = 'first-surrogate';
    expected = result.replace(/[\ud800-\udbff]/u, '');
    if (op === 'jql' || op === 'search_query') {
      const trimmed = args[0].trim();
      assert.match(trimmed[199], /[\ud800-\udbff]/u);
      const portableQuery = oracle.search_query(trimmed.slice(0, 199));
      if (op === 'jql' && oracle.jira_key_ok(portableQuery)) {
        // The retained surrogate prevented the key match in JS.
        assert.ok(result.startsWith('text ~ "'));
        expected = oracle.jql(portableQuery);
        assert.ok(expected.startsWith('key = "'));
      } else {
        assert.equal(expected, oracle[op](trimmed.slice(0, 199)));
      }
    } else {
      assert.equal(expected, oracle[op](args[0], args[1] - 1));
    }
  }
  console.log([kind, encode(expected), [op, ...wireArgs.map(encode)].join(' ')].join('\t'));
}

for (const raw of [null, 42, {}, []]) {
  for (const op of ['clean_str', 'cut_text', 'cut_truncated']) emit(op, [raw, 10], 'boundary', ['', 10]);
  emit('tenant_clean', [200, raw], 'boundary', [200, '']);
}

const spaces = [...'\t\n\v\f\r \u00a0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200a\u2028\u2029\u202f\u205f\u3000\ufeff'];
const controls = Array.from({length: 32}, (_, i) => String.fromCharCode(i)).join('') + '\x7f\u0085\u2028\u2029';
for (const max of [0, 1, 2, 3, 40, 60, 80, 100, 200, 320, 500, 2000, 10000]) {
  for (const scalar of ['a', 'é', '한', '😀']) {
    for (const size of [max - 1, max, max + 1].filter(n => n >= 0)) {
      const s = 'x'.repeat(size) + scalar;
      for (const op of ['clean_str', 'cut_text', 'cut_truncated', 'slice_units']) emit(op, [s, max]);
    }
  }
}
for (const s of ['', '\r\n', '\r\r\n', '\r\n\r\n', 'x\r', controls, 'a\t\nb', 'a\u0085b',
  'a\u2028\u2029b', '\t\nz', 'é\r\n😀x']) {
  for (const max of [0, 1, 2, 3, 4, 500]) {
    for (const op of ['clean_str', 'cut_text', 'cut_truncated']) emit(op, [s, max]);
  }
}
for (const s of ['', 'A-1', 'A-', '-1', 'AB-12', 'a_b-1', 'A-1\n', 'A-1\r', 'A-1\u2028',
  'A-١', 'Å-1', 'A--1', 'A-B-1', 'a012-000', 'A' + '4'.repeat(500) + '-0']) {
  for (const op of ['linear_key_ok', 'jira_key_ok']) emit(op, [s]);
}
for (const s of ['', '0123456789abcdef', '0123456789abcde', '0123456789abcdef0', 'A123456789abcdef',
  '0123456789abcdeg', '0123456789abcdef\n']) emit('token_stamp_ok', [s]);
for (const s of ['', '@b', 'a@', 'a@b@c', 'a@b', 'a@\u0085b', 'a@\0b', 'a@😀',
  ...spaces.map(c => 'a' + c + '@b'), ...[319, 320, 321].flatMap(n =>
    ['a'.repeat(n - 2) + '@b', 'a'.repeat(n - 4) + '@b😀'])]) emit('email_ok', [s]);
for (const s of ['', 'abcdefg', 'Abcd-123', 'a'.repeat(64), 'a'.repeat(65), 'abcd_123', 'abcdé123',
  'Abcd-123\n', 'Abcd-123\0', 'a'.repeat(64) + '\t'.repeat(20)]) {
  emit('cloud_id_ok', [s]);
  emit('api_base_ok', ['https://api.atlassian.com/ex/jira/' + s]);
  for (const status of [199, 200, 201, 401]) emit('tenant_clean', [status, s]);
}
for (const s of ['http://api.atlassian.com/ex/jira/Abcd-123', 'https://apiXatlassian.com/ex/jira/Abcd-123',
  'https://api.atlassian.com/ex/jira//Abcd-123', 'Abcd-123']) emit('api_base_ok', [s]);
for (const status of [-1, 0, 100, 199, 200, 201, 399, 400, 401, 402, 403, 404, 428, 429, 430, 499, 500, 599, 600]) {
  emit('status_code', [status]);
  for (const valid of [false, true]) emit('tenant_ok', [status, valid]);
  for (const keyword of ['', 'authentication', 'forbidden', 'ratelimit', 'authentication forbidden',
    'forbidden ratelimit', 'authenticatio', 'rateLimit']) {
    for (const type of [keyword, 'X' + keyword, keyword + 'X']) emit('linear_error_code', [status, type]);
  }
}

// Each replacement class alone and in adjacent pairs proves the single-pass
// rule at class boundaries against the pinned three-replace implementation.
const quoteClasses = [...controls, '\\', '"', ' ', 'a', 'é', '😀'];
emit('jira_quote', ['']);
for (const a of quoteClasses) {
  emit('jira_quote', [a]);
  for (const b of quoteClasses) {
    const singlePass = [...(a + b)].map(c => c < ' ' || c === '\x7f' ? ' ' :
      c === '\\' || c === '"' ? '\\' + c : c).join('');
    assert.equal(oracle.jira_quote(a + b), singlePass);
    emit('jira_quote', [a + b]);
  }
}
for (const s of ['', spaces.join(''), 'a_1-98', ' a-1 ', 'MiXeD "q" \\ \0', 'Z'.repeat(199) + '😀', 'a-'.padEnd(199, '1') + '😀',
  'a'.repeat(199) + ' x', 'a'.repeat(198) + '😀x', ...spaces.map(c => c + 'a-1' + c)]) {
  for (const op of ['search_query', 'jql']) emit(op, [s]);
}

let state = Number(seed) >>> 0;
function pick(limit) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % limit;
}
const ops = Object.keys(oracle);
const alphabet = [...'abcdABC019-_"\\@\r\né한😀', ...spaces, ...controls];
for (let i = 0; i < Number(count); i++) {
  const op = ops[i % ops.length];
  let s = Array.from({length: pick(90)}, () => alphabet[pick(alphabet.length)]).join('');
  const status = 100 + pick(500);
  let args = [s];
  switch (op) {
    case 'clean_str': case 'cut_text': case 'cut_truncated': case 'slice_units':
      args.push(pick(s.length + 2)); break;
    case 'status_code': args = [status]; break;
    case 'tenant_ok': args = [pick(2) ? status : 200, !!pick(2)]; break;
    case 'tenant_clean': args = [pick(2) ? status : 200, pick(2) ? s : 'Abcd-123']; break;
    case 'linear_error_code': args = [status, s + ['', 'authentication', 'forbidden', 'ratelimit'][pick(4)]]; break;
    case 'linear_key_ok': case 'jira_key_ok':
      if (pick(2)) args = ['AB' + (pick(2) ? '_' : '') + '-' + pick(1000)]; break;
    case 'email_ok': if (pick(2)) args = ['name' + pick(1000) + '@example.test']; break;
    case 'token_stamp_ok': if (pick(2)) args = [pick(2 ** 20).toString(16).padStart(16, '0')]; break;
    case 'cloud_id_ok': case 'api_base_ok':
      if (pick(2)) args = [(op === 'api_base_ok' ? 'https://api.atlassian.com/ex/jira/' : '') + 'abcd-' + pick(100000)]; break;
    case 'search_query': case 'jql':
      if (pick(2)) args = ['\u3000' + 'a'.repeat(175 + pick(35)) + s + '\u00a0']; break;
  }
  emit(op, args, 'random');
}

for (const [op, size, args] of [
  ['clean_str', 'L', [('abcé한😀\0\t\u0085\u2028 xyz').repeat(550), 9000]],
  ['cut_text', 'L', [('bodyé한😀\r\n\r\r\nxyz\r').repeat(550), 10000]],
  ['jira_quote', 'L', [('abc"\\"\t\\é한😀').repeat(550)]],
  ['status_code', 'tiny', [429]],
]) console.log(['smoke', op + ' ' + size, [op, ...args.map(encode)].join(' ')].join('\t'));
