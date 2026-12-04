// LMAP-AG output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one canonical line per case.
// run.py's lair copy holds targets.ts: the exact lines 6-138 of src/backend/migrate/rule-targets.ts at 657ef63e (asserted
// line by line) with the two type-only imports (lines 3-4) replaced by string aliases. No known differences: `\w` without
// the `u` flag is ASCII, so the byte loops of the port are exact.
// Canonical lines: T / L: files `rel:role:action:<line hex or ->` joined by `,`, then `/` and the note codes joined by `,`
// (L has no notes part); B / C: rel code (0 = undefined); N: linkLineOf hex; K: 0 / 1.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'targets.ts')).href);

const ENGINES = ['claude', 'codex', 'grok', 'opencode', 'qwen'];
const RELS = ['AGENTS.md', 'AGENTS.override.md', 'CLAUDE.md', '.claude/CLAUDE.md', 'QWEN.md'];
const ROLES = ['body', 'link'];
const ACTIONS = ['create', 'append', 'link-create', 'link-append', 'replace-link', 'strip'];
const NOTES = ['hidden-chars', 'at-reference', 'codex-limit', 'condition-lost', 'same-body', 'source-kept', 'overlap',
  'already-reads', 'link-unknown'];
const ABOVE = [undefined, 'agents', 'claude'];
const OPT = [undefined, false, true];
const hex = s => Buffer.from(s, 'utf8').toString('hex');
const unhex = h => Buffer.from(h, 'hex').toString('utf8');
const code = (list, v) => { const i = list.indexOf(v); if (i < 0) throw new Error(`unknown ${v}`); return i + 1; };
const relCode = v => (v === undefined ? 0 : code(RELS, v));

// digits: [agents, override, claude, claudeNested, qwen (0 absent / 1 false / 2 true), claudeLocal (same), opencodeAbove]
function facts(digits) {
  const f = [...digits].map(Number);
  const has = { agents: !!f[0], override: !!f[1], claude: !!f[2], claudeNested: !!f[3] };
  if (f[4]) has.qwen = OPT[f[4]];
  if (f[5]) has.claudeLocal = OPT[f[5]];
  if (f[6]) has.opencodeAbove = ABOVE[f[6]];
  return has;
}

const file = t => [relCode(t.rel), code(ROLES, t.role), code(ACTIONS, t.action), t.line === undefined ? '-' : hex(t.line)].join(':');

function line(c) {
  switch (c.p) {
    case 'T': {
      const r = m.targetsFor({ engines: c.e.map(i => ENGINES[i - 1]), has: facts(c.f), claudeAbove: !!c.x[0], linked: !!c.x[1],
        claudeChanged: !!c.x[2] });
      return r.files.map(file).join(',') + '/' + r.notes.map(n => code(NOTES, n)).join(',');
    }
    case 'L': return file(m.linkTargetOf(facts(c.f)));
    case 'B': return String(relCode(m.bridgeSourceOf(facts(c.f))));
    case 'C': return String(relCode(m.claudeFileOf(facts(c.f))));
    case 'N': return hex(m.linkLineOf(RELS[c.r - 1]));
    case 'K': return m.hasAgentsLink(unhex(c.a), unhex(c.b)) ? '1' : '0';
  }
  throw new Error(`bad case ${c.p}`);
}

const out = [];
for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) out.push(line(c));
process.stdout.write(out.join('\n') + '\n');
