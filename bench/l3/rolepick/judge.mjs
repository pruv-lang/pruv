// LMAP-ACW output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case on stdout.
// run.py's lair copy holds rolepick.ts (Lair dc75b4738: src/shared/role-policy.ts lines 8-178, then
// src/logic/role-policy-core.ts lines 11-145, then line 466 of src/shared/contracts.ts, each range asserted by number
// and sha256) and spec.ts, the same lines with ASCII `toLowerCase()` (KD-2). Node strips the types and runs the lines.
// Case kinds and results (texts are hex UTF-8):
//   R role / O role / I engine      ROLE_IDS[role] S<hex>, OPTIONAL_ROLES.has 0|1, ENGINE_IDS[engine] S<hex>
//   A role / D role                 appUse / roleDefaultMode as a code
//   T model                         tierOf as a code
//   E level efforts                 pickEffort: N or S<hex>
//   S slot mode avoid models        fillSlot: N or <engine code>,<model hex>,<N|S<effort hex>>
//   P id models                     fillPreset: per role `<use>:` + `x` (targets null) or targets as above joined by `+`,
//                                   roles joined by `;`, then `|<frequency>,<reviewRounds>,<allowWrite>,<mainApplies>,<notes hex>`
//   G base layers                   mergeRoleSlots: the ids joined by `,`
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('rolepick.ts');
const spec = await load('spec.ts');

const unhex = h => Buffer.from(h, 'hex').toString('utf8');
const hx = s => Buffer.from(s, 'utf8').toString('hex');
const USES = ['delegate', 'main', 'off'];
const MODES = ['research', 'generate', 'write', 'check'];
const TIERS = ['cheap', 'mid', 'strong'];
const LEVELS = ['low', 'medium', 'high'];
const PRESETS = ['save', 'balanced', 'best', 'lair-dev'];
const FREQ = ['low', 'normal', 'high'];

function code(list, v) {
  const k = list.indexOf(v);
  if (k < 0) throw new Error('no code for ' + v);
  return k;
}

function models(m, list) {
  return list.map(x => ({
    engine: m.ENGINE_IDS[x.e], model: unhex(x.m), modes: MODES.filter((_, k) => (x.md >> k) & 1),
    ...(x.ef === null ? {} : { efforts: x.ef.map(unhex) }),
  }));
}

function target(m, t) {
  if (t === undefined) return 'N';
  return `${code(m.ENGINE_IDS, t.engine)},${hx(t.model)},${t.effort === undefined ? 'N' : 'S' + hx(t.effort)}`;
}

// a three-state field: 0 undefined (no key), 1 null, 2 value
const three = (state, v) => (state === 0 ? undefined : state === 1 ? null : v);

function one(m, c) {
  switch (c.p) {
    case 'R': return 'S' + hx(m.ROLE_IDS[c.r]);
    case 'O': return m.OPTIONAL_ROLES.has(m.ROLE_IDS[c.r]) ? '1' : '0';
    case 'I': return 'S' + hx(m.ENGINE_IDS[c.e]);
    case 'A': return String(code(USES, m.appUse(m.ROLE_IDS[c.r])));
    case 'D': return String(code(MODES, m.roleDefaultMode(m.ROLE_IDS[c.r])));
    case 'T': return String(code(TIERS, m.tierOf(unhex(c.t))));
    case 'E': {
      const e = m.pickEffort(c.l < 0 ? undefined : LEVELS[c.l], c.ef === null ? undefined : c.ef.map(unhex));
      return e === undefined ? 'N' : 'S' + hx(e);
    }
    case 'S': {
      const slot = { tier: TIERS[c.tier] };
      if (c.l >= 0) slot.effort = LEVELS[c.l];
      if (c.o) slot.otherEngine = true;
      if (c.xe >= 0) slot.example = { engine: m.ENGINE_IDS[c.xe], pattern: unhex(c.xp) };
      return target(m, m.fillSlot(slot, MODES[c.mode], models(m, c.ms), c.av < 0 ? undefined : m.ENGINE_IDS[c.av]));
    }
    case 'P': {
      const pol = m.fillPreset(PRESETS[c.id], models(m, c.ms), null);
      const roles = m.ROLE_IDS.map(role => {
        const r = pol.roles[role];
        return `${code(USES, r.use)}:` + (r.targets === null ? 'x' : r.targets.map(t => target(m, t)).join('+'));
      }).join(';');
      const u = pol.rules;
      return `${roles}|${code(FREQ, u.frequency)},${u.reviewRounds},${u.allowWrite ? 1 : 0},${u.mainApplies ? 1 : 0},${hx(u.notes)}`;
    }
    case 'G': {
      const layers = c.ly.map(x => {
        const layer = {};
        if (x.ts !== 0) layer.targets = three(x.ts, x.t);
        if (x.fs !== 0) layer.first = three(x.fs, x.f);
        if (x.ss !== 0) layer.second = three(x.ss, x.s);
        return layer;
      });
      return m.mergeRoleSlots(c.b, layers).join(',');
    }
  }
  throw new Error('bad case ' + c.p);
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const lines = cases.map(c => `${one(ts, c)}\t${one(spec, c)}`);
process.stdout.write(lines.join('\n') + '\n');
