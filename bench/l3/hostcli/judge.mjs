// LMAP-UF output judge. Usage: node judge.mjs <lair copy dir> <cases.json>  ->  one `<lair answer>` line per case.
// run.py's lair copy holds blocks_ts.ts = a stub preamble (fs, fs/promises, resolveWebBindings, effectiveWebOrigins, webOriginIdOf,
// readServerConfig, peekRemoteSettings, inspectRecordsBackup read the case's "world" from globalThis.__w), then the exact Lair 18e452470
// lines: channelOrigin and tunnelOfAddress (src/remote/shared.ts), ENGINE_LABELS (src/shared/contracts.ts), and the src/server/cli.ts
// pieces (parseArgs .. judgeBackupAfterLoss) unchanged. The answers use the same text forms as harness.rs.
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';
import { readFileSync } from 'node:fs';

const [lair, casesPath] = process.argv.slice(2);
const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const hx = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const list = a => (a.length ? a.map(hx).join(',') : '_');
const ox = s => (s === undefined || s === null ? '-' : hx(s));
const viaOf = v => (v === undefined || v === null ? 'n' : v === 'cloudflare' ? 'c' : v === 'proxy' ? 'p' : 'ERR' + v);
const m = await import(pathToFileURL(join(lair, 'blocks_ts.ts')).href);

const ITEM = '접속 경로는 https://이름 또는 https://이름:포트 모양이어야 해. 경로·쿼리·IP·http 는 쓸 수 없어: ';
function addrErr(msg) {
  if (msg === '--address=https://주소 가 필요해.') return 'U';
  if (msg.startsWith(ITEM)) return 'B' + hx(msg.slice(ITEM.length));
  if (msg === '접속 경로는 8개까지만 저장해.') return 'M';
  return 'ERR ' + msg;
}
function viaErr(msg) {
  if (msg.startsWith('테일스케일이 아닌 주소에는 --via=')) return 'EM';
  if (msg.startsWith('--via 는 cloudflare 또는 proxy 여야 해.')) return 'EB';
  if (msg === '--via 는 테일스케일이 아닌 주소에만 써.') return 'EX';
  return 'ERR ' + msg;
}
function planErr(msg) {
  if (msg.startsWith('사용법:')) return 'EU';
  if (msg.startsWith('주소 목록이나 웹 출처')) return 'EK';
  if (msg.startsWith('접속 경로는 8개')) return 'EM';
  if (msg.startsWith('저장된 통로 종류는')) return 'EV';
  return 'ERR ' + msg;
}
const REASON = { '마지막 명시적 웹 출처를 지워 주소 목록의 출처가 웹 접속에 쓰이게 돼(가려져 있던 주소가 새 번호를 받고 열려)': 'L', '삭제로 유효 출처 계산이 바뀌어': 'R' };
const CLEANUP = { '출처·번호 기록이 없음': 'N', '출처가 지금 유효하지 않음': 'V', '출처 번호가 달라짐': 'I' };

async function runCase(c) {
  globalThis.__w = c.world ?? {};
  switch (c.k) {
    case 'A': {
      const { positional, flags } = m.parseArgs(c.argv);
      const ft = [...flags].map(([k, v]) => `${hx(k)}=${v === true ? 'T' : hx(v)}`).join(',') || '_';
      let req;
      try { req = hx(m.requireFlag(flags, c.name)); } catch (e) { req = e.message === `--${c.name}=값 이 필요해.` ? '-' : 'ERR ' + e.message; }
      let addr, via = '-';
      try {
        const out = m.parseAddressFlag(flags);
        addr = 'F' + list(out);
        try { via = viaOf(m.checkVia(flags.get('via'), out)); } catch (e) { via = viaErr(e.message); }
      } catch (e) { addr = addrErr(e.message); }
      return `pos=${list(positional)};flags=${ft};req=${req};addr=${addr};via=${via}`;
    }
    case 'P': {
      const cur = c.current;
      let plan;
      try { plan = m.planAddresses(cur, c.op, c.given, c.via ?? undefined, c.init); } catch (e) { return planErr(e.message); }
      let out = `F;a=${list(plan.addresses)};ra=${list(plan.removedAddresses)};rb=${list(plan.removedBindings)};v=${viaOf(plan.cloudflare.via)};e=${plan.cloudflare.enabled ? 1 : 0};ch=${plan.changed ? 1 : 0};no=${ox(plan.notice)}`;
      if (c.op === 'remove') {
        const op = plan.newlyOpened.length ? plan.newlyOpened.map(x => `${hx(x.origin)}/${REASON[x.reason] ?? 'ERR'}`).join(',') : '_';
        const st = plan.newlyOpened.length ? hx(m.newlyOpenedStop(plan).error) : '-';
        const kept = globalThis.__w.kept ?? [];
        const copy = structuredClone(cur);
        m.dropBindingsTransform(plan.dropBindings)(copy);
        const dr = copy.web?.bindings ? list(copy.web.bindings.map(x => x.channelOrigin)) : 'none';
        out += `;op=${op};st=${st};kb=${list(kept.map(x => x.channelOrigin))};dr=${dr}`;
      }
      return out;
    }
    case 'C': {
      const r = m.readConfiguredAddresses('/data');
      return `v=${viaOf(r.via)};u=${list(r.webUrls)}`;
    }
    case 'R': {
      const r = m.offlineCleanupView('/data');
      if (r.unknown) return 'ERR ' + r.unknown;
      return r.pending.length ? r.pending.map(p => `${hx(p.deviceId)}/${hx(p.name)}/${CLEANUP[p.reason] ?? 'ERR'}`).join(',') : '_';
    }
    case 'H': return m.isHostNotRunning({ ok: false, error: c.error }) ? '1' : '0';
    case 'S': {
      process.env.USER = c.user;
      const rows = m.describeEngineSteps(c.engines);
      return rows.map(r => `${hx(r.engine)}/${r.ready ? 1 : 0}/${hx(r.state)}/${hx(r.line)}`).join(',');
    }
    case 'B': {
      const r = await m.judgeBackupAfterLoss(c.folder === '' ? undefined : c.folder);
      return r.kind === 'done' ? `done/-/${hx(r.path)}` : `${r.kind}/${ox(r.error)}/${ox(r.detail)}`;
    }
    case 'D': {
      const settings = c.shape === 'n' ? {} : c.shape === 'w' ? { web: { x: 1 } } : { web: { x: 1, bindings: c.binds.map(o => ({ channelOrigin: o, tunnel: 'tailscale' })) } };
      m.dropBindingsTransform(c.origins)(settings);
      if (!settings.web) return 'none';
      return settings.web.bindings ? list(settings.web.bindings.map(x => x.channelOrigin)) : 'w';
    }
  }
  throw new Error('kind ' + c.k);
}

const out = [];
for (const c of cases) out.push(await runCase(c));
process.stdout.write(out.join('\n') + '\n');
