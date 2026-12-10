// LMAP-FC output judge (re-pinned by LMAP-AAS). Usage: node judge.mjs <lair copy dir> <cases.json> -> one line per case on stdout.
// run.py's lair copy holds lair.ts: a stub prelude (wire, WireError, assertEngineOn, which build texts or read the
// settings table and are not ported) then the exact source lines at dc75b4738 (src/shared/contracts.ts 466-467,
// src/logic/engines.ts 7-9, src/backend/requests/session-model.ts 37-137), asserted by line number and sha256.
// Node strips the types and runs the lines as written. The deps object (keepEffort, explicitEffort,
// assertPickable, accountEngine, assertEngineLogin, the two model lists, assistantMode, the writes) answers from the case.
// Encodings (harness.rs prints the same; texts hex UTF-8, `-` the empty text, `~` no value):
//   T -> 0 ok, 2 temporaryAcp, 3 temporaryGrok
//   K -> keepSpeed / explicitSpeed over the engine list: `R` refused, else the speed hex or `~`
//   M -> `R<code>` (1 engine off .. 7 effort refused), `N` no change, or `C <model> <effort> <speed> <engine> <mode>
//        <account>`; then, when the effort dep ran, ` |<k|x>:<account>` (keepEffort / explicitEffort and its account)
//   E -> `R`, `N`, or `C <effort>`
//   S -> `R`, `N`, or `C <speed>`
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);

const hex = s => s === '' ? '-' : Buffer.from(s, 'utf8').toString('hex');
const opt = s => s === undefined || s === null ? '~' : hex(s);
const unhex = h => Buffer.from(h, 'hex').toString('utf8');
const id = k => k < 0 ? undefined : m.ENGINE_IDS[k];
// an optional text: null = undefined (no field), 'NULL' = null, else hex
const val = v => v == null ? undefined : v === 'NULL' ? null : unhex(v);

const REFUSALS = { 'wireWork.request.temporaryAcp': 2, 'wireWork.request.temporaryGrok': 3, 'pickable': 4,
  'wireEngine.account.notFound': 5, 'login': 6, 'effort': 7, 'engineOff': 1 };

// a model list: null = undefined; models [id hex, speeds (null = no field) of speed id hex]
const list = l => l === null ? undefined : l.map(([mid, sp]) => sp === null ? { id: unhex(mid) } : { id: unhex(mid), speeds: sp.map(s => ({ id: unhex(s) })) });

function session(c) {
  const s = { id: 's1', model: unhex(c.sm), mode: 'orig', turns: [] };
  if (c.se >= 0) s.engine = id(c.se);
  const acct = val(c.sa); if (acct !== undefined) s.account = acct;
  const eff = val(c.sf); if (eff !== undefined) s.effort = eff;   // null kept: Session.effort is string | null
  const sp = val(c.ss); if (sp !== undefined) s.speed = sp;
  if (c.tmp) s.temporary = true;
  if (c.runAs) s.runAs = 'u';
  if (c.asst) s.settingsAssistant = true;
  return s;
}

function deps(c, log) {
  const answer = () => {
    if (c.ek === 2) throw new m.WireError({ key: 'effort' });
    return c.ek === 0 ? null : unhex(c.ev);
  };
  return {
    accountModels: () => list(c.al),
    engineModels: () => list(c.el),
    engineOf: s => s.engine,
    engineEnabled: () => ({ [id(c.re)]: !!c.on }),
    keepEffort: (_e, _m, _f, account) => { log.push(`k:${opt(account)}`); return answer(); },
    explicitEffort: (_e, _m, _f, account) => { log.push(`x:${opt(account)}`); return answer(); },
    assertPickable: () => { if (!c.pick) throw new m.WireError({ key: 'pickable' }); },
    accountEngine: () => id(c.ae),
    assertEngineLogin: () => { if (!c.login) throw new m.WireError({ key: 'login' }); },
    assistantMode: e => `mode-${e}`,
    invalidatePlanning() {}, cancelRecoveryIn() {}, save() {}, saveHead() {}, forgetRecovery() {},
    changed: () => log.push('changed'),
    snapshot: () => null,
  };
}

function refusal(err) {
  const r = REFUSALS[err?.w?.key];
  if (r === undefined) throw err;
  return r;
}

function one(c) {
  switch (c.p) {
    case 'T': {
      try { m.assertTemporaryEngine({ temporary: !!c.tmp }, id(c.e)); return '0'; } catch (e) { return String(refusal(e)); }
    }
    case 'K': {
      const f = c.x ? m.explicitSpeed : m.keepSpeed;
      try { return opt(f(deps(c, []), 'codex', unhex(c.rm), val(c.sp), undefined)); }
      catch (e) { if (e?.w?.key !== 'wireWork.request.speedUnsupported') throw e; return 'R'; }
    }
    case 'M': {
      const log = [], s = session(c);
      const req = { kind: 'set-session-model', model: unhex(c.rm) };
      if (c.re >= 0) req.engine = id(c.re);
      if (c.ra !== null) req.account = val(c.ra);
      if (c.rf !== null) req.effort = val(c.rf);
      let out;
      try { m.setSessionModel(deps(c, log), s, req); } catch (e) { out = `R${refusal(e)}`; }
      if (out === undefined) {
        out = !log.includes('changed') ? 'N'
          : `C ${hex(s.model)} ${opt(s.effort)} ${opt(s.speed)} ${s.engine ?? '~'} ${s.mode} ${opt(s.account)}`;
      }
      const dep = log.filter(x => x !== 'changed');
      return dep.length ? `${out} |${dep.join(',')}` : out;
    }
    case 'E': {
      const log = [], s = session(c);
      try { m.setSessionEffort(deps(c, log), s, { kind: 'set-session-effort', effort: val(c.rf) }); }
      catch (e) { if (e?.w?.key !== 'wireRequests.service.effortUnsupported') throw e; return 'R'; }
      return log.includes('changed') ? `C ${opt(s.effort)}` : 'N';
    }
    case 'S': {
      const log = [], s = session(c);
      try { m.setSessionSpeed(deps(c, log), s, { kind: 'set-session-speed', speed: val(c.rs) }); }
      catch (e) { if (e?.w?.key !== 'wireWork.request.speedUnsupported') throw e; return 'R'; }
      return log.includes('changed') ? `C ${opt(s.speed)}` : 'N';
    }
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
for (const c of cases) process.stdout.write(`${one(c)}\n`);
