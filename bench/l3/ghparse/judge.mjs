import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [lair, seed, randomCount] = process.argv.slice(2);
const excerpts = [
  [
    30,
    [
      "const reasonText = (text: string) => text.trim().split('\\n').filter(line => line.trim()).slice(0, 3).join(' ').slice(0, 300);"
    ]
  ],
  [
    33,
    [
      "const withI18n = (i18n: WireText | undefined): { reasonI18n?: WireText } => (i18n ? { reasonI18n: i18n } : {});"
    ]
  ],
  [
    143,
    [
      "export function classify(text: string): { kind: GhKind; reason: string; reasonI18n?: WireText } {",
      "  const said = reasonText(text);",
      "  const first = said || 'gh 가 실패했어.';",
      "  if (/unknown flag: --json|unknown flag/i.test(text)) return { kind: 'old', reason: first };",
      "  if (/API rate limit|secondary rate limit|abuse detection/i.test(text)) {",
      "    const at = /\\d{4}-\\d\\d-\\d\\dT[\\d:.]+(?:Z|[+-]\\d\\d:?\\d\\d)?/.exec(text)?.[0];",
      "    return { kind: 'rate-limit', reason: `GitHub 호출 한도에 걸렸어.${at ? ` ${at} 뒤에 다시 해 볼 수 있어.` : ' 잠시 뒤에 다시 해 줘.'}`,",
      "      reasonI18n: at ? wire('wireGithub.gh.rateLimitAt', { at }) : wire('wireGithub.gh.rateLimit') };",
      "  }",
      "  if (/HTTP 401|Bad credentials|gh auth login|not logged in|authentication required|requires authentication/i.test(text)) return { kind: 'logged-out', reason: first };",
      "  if (/HTTP 40[34]|Could not resolve to a Repository|Not Found|Resource not accessible/i.test(text)) return { kind: 'no-access', reason: first };",
      "  return { kind: 'other', reason: first, ...(said ? {} : { reasonI18n: wire('wireGithub.gh.failed') }) };",
      "}"
    ]
  ],
  [
    252,
    [
      "export const ENV_TOKEN = /^(?:GH_TOKEN|GITHUB_TOKEN|GH_ENTERPRISE_TOKEN|GITHUB_ENTERPRISE_TOKEN)$/;"
    ]
  ],
  [
    255,
    [
      "function hostLogin(auth: Extract<GhAuth, { kind: 'ok' }>, host: string): { login: string } | { problem: string; problemI18n: WireText } {",
      "  const entry = auth.hosts[host];",
      "  if (!entry) return { problem: `${host} 에 gh 로그인이 없어.`, problemI18n: wire('wireGithub.gh.noLogin', { host }) };",
      "  if (entry.state === 'success') return { login: entry.login };",
      "  if (ENV_TOKEN.test(entry.tokenSource)) return { problem: `환경 변수 토큰(${entry.tokenSource})이 저장된 로그인을 가리고 있어. 환경 변수 토큰이 유효한지 확인하거나 환경 변수를 지워 줘.`, problemI18n: wire('wireGithub.gh.envToken', { source: entry.tokenSource }) };",
      "  return { problem: `${host} 의 gh 로그인이 ${entry.state || '정상이 아닌 상태'}야.`, problemI18n: entry.state ? wire('wireGithub.gh.loginState', { host, state: entry.state }) : wire('wireGithub.gh.loginStateBad', { host }) };",
      "}"
    ]
  ],
  [
    269,
    [
      "export function parseRemoteUrl(raw: string): { host: string; owner: string; repo: string } | undefined {",
      "  const url = raw.trim();",
      "  let host: string | undefined;",
      "  let path: string | undefined;",
      "  let match = /^https?:\\/\\/(?:[^@/\\s]+@)?([^/:\\s]+(?::\\d+)?)\\/(.+)$/i.exec(url);",
      "  if (match) { host = match[1]; path = match[2]; }",
      "  else if ((match = /^ssh:\\/\\/(?:[^@/\\s]+@)?([^/:\\s]+)(?::\\d+)?\\/(.+)$/i.exec(url))) { host = match[1]; path = match[2]; }",
      "  else if ((match = /^(?:[^@/\\s]+@)?([^/:\\s]+):([^/:\\s][^:\\s]*)$/.exec(url)) && match[1].length > 1) { host = match[1]; path = match[2]; }",
      "  if (!host || path === undefined) return undefined;",
      "  const parts = path.replace(/\\/+$/, '').replace(/\\.git$/i, '').split('/');",
      "  if (parts.length !== 2 || !parts[0] || !parts[1]) return undefined;",
      "  return { host: host.toLowerCase(), owner: parts[0], repo: parts[1] };",
      "}"
    ]
  ],
  [
    335,
    [
      "function failureStatus(failure: GhFailure, host: string, repo: string): GithubStatus {",
      "  if (failure.kind === 'no-access') return { kind: 'no-access', repo: `${host}/${repo}`, reason: failure.reason, ...withI18n(failure.reasonI18n) };",
      "  if (failure.kind === 'logged-out') return { kind: 'logged-out', host, reason: failure.reason, ...withI18n(failure.reasonI18n) };",
      "  if (failure.kind === 'missing') return { kind: 'gh-missing', reason: 'gh 를 찾을 수 없어. GitHub CLI(gh)를 설치해 줘.', reasonI18n: wire('wireGithub.gh.notFoundInstall') };",
      "  return { kind: 'error', reason: failure.reason, ...withI18n(failure.reasonI18n) };",
      "}"
    ]
  ],
  [
    389,
    [
      "const COUNT_KEYS: GithubCheckBucket[] = ['pass', 'fail', 'pending', 'cancel', 'skip', 'unknown'];"
    ]
  ],
  [
    391,
    [
      "function checkBucket(kind: GithubCheck['kind'], status: string, conclusion: string, state: string): GithubCheckBucket {",
      "  if (kind === 'check-run') {",
      "    if (status.toUpperCase() !== 'COMPLETED') return 'pending';",
      "    switch (conclusion.toUpperCase()) {",
      "      case 'SUCCESS': return 'pass';",
      "      case 'FAILURE': case 'TIMED_OUT': case 'STARTUP_FAILURE': case 'ACTION_REQUIRED': return 'fail';",
      "      case 'CANCELLED': return 'cancel';",
      "      case 'SKIPPED': case 'NEUTRAL': return 'skip';",
      "      default: return 'unknown';",
      "    }",
      "  }",
      "  switch (state.toUpperCase()) {",
      "    case 'SUCCESS': return 'pass';",
      "    case 'FAILURE': case 'ERROR': return 'fail';",
      "    case 'PENDING': case 'EXPECTED': return 'pending';",
      "    default: return 'unknown';",
      "  }",
      "}"
    ]
  ],
  [
    411,
    [
      "export function summarizeChecks(checks: GithubCheck[] | undefined): { summary: GithubChecksSummary; counts: GithubChecksCounts } {",
      "  const counts: GithubChecksCounts = { pass: 0, fail: 0, pending: 0, cancel: 0, skip: 0, unknown: 0 };",
      "  if (!checks) return { summary: 'unknown', counts };",
      "  for (const check of checks) counts[check.bucket] += 1;",
      "  if (checks.length === 0) return { summary: 'none', counts };",
      "  const summary: GithubChecksSummary = counts.fail ? 'fail' : counts.pending ? 'pending' : counts.cancel ? 'cancel' : counts.unknown ? 'unknown' : counts.pass ? 'pass' : 'skip-only';",
      "  return { summary, counts };",
      "}"
    ]
  ],
  [
    420,
    [
      "const text = (value: unknown): string => typeof value === 'string' ? value : '';"
    ]
  ],
  [
    423,
    [
      "export function interpretCheck(raw: unknown, headOid: string, required: (name: string) => boolean | 'unknown'): GithubCheck | undefined {",
      "  if (raw === null || typeof raw !== 'object') return undefined;",
      "  const item = raw as Record<string, unknown>;",
      "  const type = text(item.__typename);",
      "  const kind: GithubCheck['kind'] | undefined = type === 'CheckRun' ? 'check-run' : type === 'StatusContext' ? 'status-context' : undefined;",
      "  if (!kind) return undefined;",
      "  const name = kind === 'check-run' ? text(item.name) : text(item.context);",
      "  const url = kind === 'check-run' ? text(item.detailsUrl) : text(item.targetUrl);",
      "  const status = text(item.status);",
      "  const conclusion = text(item.conclusion);",
      "  const state = text(item.state);",
      "  const actions = /^https:\\/\\/[^/]+\\/[^/]+\\/[^/]+\\/actions\\/runs\\/(\\d+)(?:\\/job\\/(\\d+))?/.exec(url);",
      "  const workflow = text(item.workflowName);",
      "  return {",
      "    kind, name,",
      "    ...(workflow ? { workflow } : {}),",
      "    ...(status ? { status } : {}), ...(conclusion ? { conclusion } : {}), ...(state ? { state } : {}),",
      "    ...(url ? { url } : {}),",
      "    ...(text(item.startedAt) ? { startedAt: text(item.startedAt) } : {}),",
      "    ...(text(item.completedAt) ? { completedAt: text(item.completedAt) } : {}),",
      "    ...(actions ? { runId: actions[1], ...(actions[2] ? { jobId: actions[2] } : {}) } : {}),",
      "    headOid,",
      "    required: required(name),",
      "    bucket: checkBucket(kind, status, conclusion, state),",
      "  };",
      "}"
    ]
  ]
];

const file = join(lair, 'src/backend/github.ts');
const pinned = readFileSync(file, 'utf8').split(/\r?\n/);
const source = excerpts.flatMap(([start, lines]) => lines.map((line, i) => {
  assert.equal(pinned[start + i - 1], line, file + ':' + (start + i));
  return line;
})).join('\n');
const oracle = new Function(stripTypeScriptTypes(source).replace(/^export /gm, '') +
  '\nfunction wire(key, args) { return { key, args }; }\n' +
  'return { classify, hostLogin, parseRemoteUrl, failureStatus, checkBucket, summarizeChecks, interpretCheck };')();

const failures = ['missing', 'old', 'no-access', 'logged-out', 'rate-limit', 'other'];
const statuses = ['no-access', 'logged-out', 'gh-missing', 'error'];
const buckets = ['pass', 'fail', 'pending', 'cancel', 'skip', 'unknown'];
const summaries = ['unknown', 'none', 'fail', 'pending', 'cancel', 'pass', 'skip-only'];
const loginKeys = ['noLogin', null, 'envToken', 'loginState', 'loginStateBad'];
const hex = s => Buffer.from(s).toString('hex') || '-';
const cases = [];
function add(label, args, expected) {
  cases.push({ label, input: [label, ...args].join(' '), expected: expected.map(String) });
}
function span(text, index, match) {
  const start = Buffer.byteLength(text.slice(0, index));
  return [start, start + Buffer.byteLength(match)];
}

function classify(text) {
  const r = oracle.classify(text);
  const match = r.reasonI18n?.args?.at;
  add('classify', [hex(text)], [failures.indexOf(r.kind), ...(match ? span(text, text.indexOf(match), match) : [0, 0])]);
}
function remote(text) {
  const r = oracle.parseRemoteUrl(text);
  if (!r) {
    add('remote', [hex(text)], [0, 0, 0, 0, 0, 0]);
    return;
  }
  // The start of the path is fixed by the two captured components and the removed suffix.
  const end = text.trimEnd().length;
  const path = text.slice(0, end).replace(/\/+$/, '').replace(/\.git$/i, '');
  const repo = path.length - r.repo.length;
  const owner = repo - 1 - r.owner.length;
  const urlStart = text.length - text.trimStart().length;
  const url = text.trim();
  const forms = [
    /^https?:\/\/(?:[^@/\s]+@)?([^/:\s]+(?::\d+)?)\/(.+)$/di,
    /^ssh:\/\/(?:[^@/\s]+@)?([^/:\s]+)(?::\d+)?\/(.+)$/di,
    /^(?:[^@/\s]+@)?([^/:\s]+):([^/:\s][^:\s]*)$/d,
  ];
  const m = forms.map(re => re.exec(url)).find(Boolean);
  assert.equal(m[1].toLowerCase(), r.host);
  assert.equal(text.slice(owner, repo - 1), r.owner);
  assert.equal(text.slice(repo, path.length), r.repo);
  add('remote', [hex(text)], [...span(text, urlStart + m.indices[1][0], m[1]),
    ...span(text, owner, r.owner), ...span(text, repo, r.repo)]);
}
function login(present, state, source) {
  const auth = { hosts: present ? { example: { state, tokenSource: source, login: 'bot' } } : {} };
  const r = oracle.hostLogin(auth, 'example');
  add('login', [+present, hex(state), hex(source)], [loginKeys.indexOf(r.problemI18n?.key.split('.').at(-1) ?? null)]);
}
function bucket(kind, status, conclusion, state, asciiSpec) {
  const args = [kind === 1 ? 'check-run' : 'status-context', status, conclusion, state];
  const original = oracle.checkBucket(...args);
  const expected = asciiSpec ?? original;
  if (asciiSpec) assert.notEqual(original, asciiSpec);
  add('bucket', [kind, ...args.slice(1).map(hex)], [buckets.indexOf(expected)]);
}
function summary(values, known) {
  const r = oracle.summarizeChecks(known ? values.map(bucket => ({ bucket })) : undefined);
  add('summary', [+known, ...values.map(v => buckets.indexOf(v))],
    [summaries.indexOf(r.summary), ...buckets.map(key => r.counts[key])]);
}

const text = x => typeof x === 'string' ? x : '';
const checkFields = ['__typename', 'name', 'context', 'detailsUrl', 'targetUrl', 'status', 'conclusion', 'state'];
function interpret(raw) {
  const object = raw !== null && typeof raw === 'object';
  const fields = checkFields.map(key => text(object ? raw[key] : undefined));
  const r = oracle.interpretCheck(raw, 'oid', () => 'unknown');
  let expected = [0];
  if (r) {
    const url = r.url ?? '';
    const ids = /^https:\/\/[^/]+\/[^/]+\/[^/]+\/actions\/runs\/(\d+)(?:\/job\/(\d+))?/d.exec(url);
    assert.equal(ids?.[1], r.runId);
    assert.equal(ids?.[2], r.jobId);
    const run = ids?.indices[1][0] ?? 0;
    const job = ids?.indices[2]?.[0] ?? 0;
    expected = [r.kind === 'check-run' ? 1 : 2, hex(r.name), hex(url),
      hex(r.status ?? ''), hex(r.conclusion ?? ''), hex(r.state ?? ''), buckets.indexOf(r.bucket),
      ...(r.runId ? span(url, run, r.runId) : [0, 0]), ...(r.jobId ? span(url, job, r.jobId) : [0, 0])];
  }
  add('interpret', [+object, ...fields.map(hex)], expected);
}

const messages = ['unknown flag', 'API rate limit', 'secondary rate limit', 'abuse detection', 'HTTP 401',
  'bad credentials', 'gh auth login', 'not logged in', 'authentication required', 'requires authentication',
  'HTTP 403', 'HTTP 404', 'Could not resolve to a Repository', 'Not Found', 'Resource not accessible'];
const times = ['2025-01-02T.', '2025-01-02T::Z', '2025-01-02T09:03:04.500+0900',
  '2025-01-02T09:03:04-09:00', '2025-01-02T01+01:2Z', '2025-01-02T1z',
  '2025-01-02T', '2025-01-02t99Z', '12345-99-99T000Z'];
classify('');
classify('http 401');
for (const sample of ['', ...times]) {
  const r = oracle.classify('API rate limit ' + sample);
  const match = r.reasonI18n?.args?.at;
  add('iso', [hex(sample)], match ? span(sample, sample.indexOf(match), match) : [0, 0]);
}
for (const a of messages) for (const b of messages) classify(a.toUpperCase() + '\n' + b);
for (const t of times) classify('한글🐈 Abuse detection: ' + t);
classify('rate limited / API RATE LIMIT 2025-01-02T1Z then 2026-01-02T2Z');

const remotes = ['', ' ', 'a:b/c', 'ab:b/c', 'ab:c/d', 'é:b/c', '🐈:b/c', 'https://X/o/R',
  ' HTTP://u:p@HOST:0042/o/R.GiT/// ', 'ssh://u:p@HOST:0042/o/R.git', 'Git@HOST:o/R',
  'https://@/a/b', 'https://a@/a/b', 'https://u@foo@Bar:1/o/r', 'https://[::1]/o/r',
  'https://x//o/r', 'https://x/o/r/extra', 'https://x/o/.git', 'https://x/o/r.git.git',
  'https://x/o/r.git?query#fragment', 'https://x/o/a b', 'https://x/o/a\nb', 'https://x/o/a\u2028b',
  'https://x/o/a\u2029b', 'https://x/o/a\u0085b', 'host:o/a b', 'host:o/a:b', 'host:/a/b',
  'ssh://x:bad/o/r', 'https://x:/o/r', 'ftp://host/o/r', 'host:O/레포🐈.git//',
  'https://İΣ.EXAMPLE/소유/저장소', 'https://x/o/\0r'];
for (const value of remotes) remote(value);
for (const ws of '\t\n\v\f\r \u00a0\u1680\u2000\u200a\u2028\u2029\u202f\u205f\u3000\ufeff') {
  remote(ws + 'host:o/r' + ws);
  remote('https://host' + ws + '/o/r');
}

for (const present of [false, true]) {
  for (const state of ['', 'success', 'Success', 'error']) {
    for (const source of ['', 'GH_TOKEN', 'GITHUB_TOKEN', 'GH_ENTERPRISE_TOKEN', 'GITHUB_ENTERPRISE_TOKEN', 'gh_token', 'GH_TOKEN\n']) {
      login(present, state, source);
    }
  }
}
for (const kind of [...failures, 'invalid']) {
  add('failure', [failures.indexOf(kind)], [statuses.indexOf(oracle.failureStatus({ kind }, 'h', 'o/r').kind)]);
}
const conclusions = ['', 'success', 'FAILURE', 'timed_out', 'startup_failure', 'action_required',
  'cancelled', 'skipped', 'neutral', 'stale'];
const states = ['', 'sUcCeSs', 'failure', 'error', 'pending', 'expected', 'cancelled'];
for (const kind of [1, 2]) {
  for (const status of ['', 'cOmPlEtEd', 'queued']) {
    for (const c of conclusions) for (const s of states) bucket(kind, status, c, s);
  }
}
bucket(1, 'COMPLETED', 'ſuccess', '', 'unknown');
bucket(2, '', '', 'Faılure', 'unknown');
for (let mask = 0; mask < 64; mask++) {
  const values = buckets.filter((_, i) => mask & (1 << i));
  summary(values, true);
  summary(values, false);
}

const urls = ['', 'https://x/o/r/actions/runs/001/job/002?x', 'https://x/o/r/actions/runs/1/job/',
  'https://x/o/r/actions/runs/2stuff', 'https://a/b/c/actions/runs/1', 'https://actions/runs/x/actions/runs/1', 'https://x/o/r/actions/runs/3/job/a',
  'https://🐈/한/r/actions/runs/81/job/2', 'https://x//r/actions/runs/2',
  'HTTPS://x/o/r/actions/runs/2', 'https://x/o/r/actions/runs/'];
for (const raw of [null, 7, 'CheckRun', [], {}, { __typename: 42 }, { __typename: 'checkrun' }]) interpret(raw);
for (const url of urls) {
  interpret({ __typename: 'CheckRun', name: 'build', context: 'ignored', detailsUrl: url,
    targetUrl: 'ignored', status: 'COMPLETED', conclusion: 'FAILURE', state: 12 });
  interpret({ __typename: 'StatusContext', name: 'ignored', context: 'deploy', detailsUrl: 'ignored',
    targetUrl: url, status: true, conclusion: null, state: 'SUCCESS' });
}

let state = Number(seed) >>> 0;
const roll = n => {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return Math.floor(state * n / 2 ** 32);
};
const pick = list => list[roll(list.length)];
for (let i = 0; i < Number(randomCount); i++) {
  classify(Array.from({ length: roll(8) }, () => pick([...messages, ...times, '🐈', 'noise', '\0'])).join(pick([' ', '', '\n'])));
  remote(pick(['', 'http://', 'https://', 'ssh://']) + pick(['', 'user@', '@', 'u:p@']) +
    pick(['host', 'é', 'x', '🐈', 'h ost', 'İ']) + pick([':', '/', ':22/', ':x/']) +
    pick(['', 'o', 'o:/a', '🐈', 'a b']) + '/' + pick(['r', 'r/.git', '.git', 'r.git///', 'r/x', '/']));
  const c = pick(conclusions);
  const s = pick(states);
  bucket(pick([1, 2]), pick(['', 'COMPLETED', 'queued']), c, s);
  summary(Array.from({ length: roll(80) }, () => pick(buckets)), roll(4) !== 0);
  interpret({ __typename: pick(['CheckRun', 'StatusContext', 'Other']), name: 'CI', context: 'CI old',
    detailsUrl: pick(urls), targetUrl: pick(urls), status: 'COMPLETED', conclusion: c, state: s });
}
process.stdout.write(JSON.stringify(cases));
