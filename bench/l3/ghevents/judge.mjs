// LMAP-QL output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case on stdout.
// run.py's lair copy holds lair.ts (the exact lines of src/backend/github-events.ts at Lair 5f14b25b, asserted by line
// range) and spec.ts, which is lair.ts with the port's two rules (README KD-1: lower() folds ASCII only, KD-2: the key
// tie-break of byTime compares bytes, where localeCompare uses ICU collation). Node strips the types and runs the lines
// as written. A time is `[text, ms or null]`: the judge asserts Date.parse(text) is ms (null: NaN), so the generator's
// ms values are what the host's Date.parse would give.
// Encodings (harness.rs prints the same): text is hex ('-' for empty); a list is `L` + items `;`-joined; an event
// `.`-joined kind code, repo, key, number, title, url, actor, at, base, head, oid, ready, label; a skip line
// `name.count.event`; matchEvents -> add|pending|seen|skipped|partial|latest|needPermission; needs -> three bits;
// repoParts -> host.owner.name or -; mergeSeen -> `L` + key.at items + `|` + overflow.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('lair.ts');
const spec = await load('spec.ts');

const hx = s => (s === undefined || s === '') ? '-' : Buffer.from(s, 'utf8').toString('hex');
const KINDS = ['pr-opened', 'checks-failed', 'issue-labeled'];
const VERDICTS = ['allow', 'deny', 'retry'];
const SKIPS = ['too-old', 'no-permission', 'too-many', 'partial'];

function time([s, ms]) {
  const got = Date.parse(s);
  if (ms === null ? !Number.isNaN(got) : got !== ms) throw new Error(`time ${JSON.stringify(s)} parses to ${got}, case says ${ms}`);
  return s;
}
const opt = (o, k, v) => v ? { ...o, [k]: v } : o;

function pr(p) {
  let o = { number: p.number, title: p.title, url: p.url, isDraft: p.draft, createdAt: time(p.created), updatedAt: time(p.updated) };
  o = opt(o, 'author', p.author);
  o = { ...o, baseRefName: p.base, headRefName: p.head, headOid: p.oid };
  o = opt(o, 'rollup', p.rollup);
  return opt(o, 'rollupOid', p.rollupOid);
}
function label(l) {
  return opt({ id: l.id, createdAt: time(l.created), label: l.label, actor: undefined, number: l.number, title: l.title, url: l.url }, 'actor', l.actor);
}
function event(e) {
  let o = { kind: KINDS[e.kind], repo: e.repo, key: e.key, number: e.number, title: e.title, url: e.url };
  o = opt(o, 'actor', e.actor);
  o = { ...o, at: time(e.at), baseBranch: e.base, headBranch: e.head };
  o = opt(o, 'headOid', e.oid);
  if (e.ready) o.ready = true;
  return opt(o, 'label', e.label);
}
const showEvent = e => [KINDS.indexOf(e.kind), hx(e.repo), hx(e.key), e.number, hx(e.title), hx(e.url), hx(e.actor), hx(e.at),
  hx(e.baseBranch), hx(e.headBranch), hx(e.headOid), e.ready === true ? 1 : 0, hx(e.label)].join('.');
const showEvents = l => 'L' + l.map(showEvent).join(';');
const showTexts = l => 'L' + l.map(hx).join(';');
const showSkip = s => `${s.skip}.${s.skip === 'too-many' ? s.count : '-'}.${s.event ? showEvent(s.event) : '-'}`;
const bits = n => `${+n.opened}${+n.updated}${+n.labels}`;

function judge(m, c) {
  switch (c.p) {
    case 'N': return bits(m.needsOf({ kind: 'github', event: KINDS[c.event], drafts: c.drafts }));
    case 'M': return bits(m.mergeNeeds(c.list.map(([o, u, l]) => ({ opened: !!o, updated: !!u, labels: !!l }))));
    case 'Q': return hx(m.pollQuery({ opened: !!c.n[0], updated: !!c.n[1], labels: !!c.n[2] }));
    case 'P': { const r = m.repoParts(c.repo); return r ? `${hx(r.host)}.${hx(r.owner)}.${hx(r.name)}` : '-'; }
    case 'W': return String(m.writesAllowed(c.s));
    case 'D': return hx(m.draftKey(c.repo, c.number));
    case 'S': {
      const stamp = new Date(c.now).toISOString();
      if (stamp !== c.stamp) throw new Error(`stamp ${stamp} != ${c.stamp}`);
      const r = m.mergeSeen(c.current.map(([k, at]) => [k, time(at)]), c.keys, c.now);
      return `L${r.seen.map(([k, at]) => `${hx(k)}.${hx(at)}`).join(';')}|${r.overflow}`;
    }
    case 'E': {
      const nowIso = new Date(c.now).toISOString();
      if (nowIso !== c.nowIso) throw new Error(`nowIso ${nowIso} != ${c.nowIso}`);
      const perms = new Map(c.perms.map(([l, v]) => [l, VERDICTS[v]]));
      const poll = { opened: c.poll.opened.map(pr), updated: c.poll.updated.map(pr), labels: c.poll.labels.map(label),
        issueCount: c.poll.issueCount, labelWindowFullAt: c.poll.windowFull.map(time) };
      if (c.poll.issueLast) poll.issueLastUpdated = time(c.poll.issueLast);
      const state = { seen: c.state.seen.map(k => [k, '2026-01-01T00:00:00.000Z']), pending: c.state.pending.map(event),
        armedAt: c.state.armed > 0 ? new Date(c.state.armed).toISOString() : 'x', primed: c.state.primed, partial: c.state.partial };
      if (c.state.latest) state.latest = event(c.state.latest);
      const repeat = { kind: 'github', event: KINDS[c.repeat.event], drafts: c.repeat.drafts, anyone: c.repeat.anyone,
        authors: c.repeat.authors, labels: c.repeat.labels };
      if (c.repeat.branch) repeat.branch = c.repeat.branch;
      const input = { repeat, repo: c.repo, state, poll, now: c.now, verdict: login => perms.get(login) };
      if (c.since !== null) input.since = c.since;
      const o = m.matchEvents(input);
      return [showEvents(o.add), showEvents(o.pending), showTexts(o.seen), 'L' + o.skipped.map(showSkip).join(';'), +o.partial,
        o.latest ? showEvent(o.latest) : '-', showTexts(o.needPermission)].join('|');
    }
    default: throw new Error(`bad case ${c.p}`);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const out = [];
for (const c of cases) out.push(`${judge(ts, c)}\t${judge(spec, c)}`);
process.stdout.write(out.join('\n') + '\n');
