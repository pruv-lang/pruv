// LMAP-UC output judge. Usage: node judge.mjs <lair copy dir> <cases.json>  ->  one `<lair answer>` line per case.
// run.py's lair copy holds blocks_ts.ts = a stub preamble standing in for the imports of Lair 5144fa1c7 src/server/service-unit.ts (lines 1-7)
// followed by the file's lines 8 to the end exactly as they are. The stubs read the case's "world" (systemctl / loginctl answers, the unit file,
// the install, the management socket) from globalThis.__w, so the real parseExecStart, servicePathValue, renderUnit, readUnitFile,
// readServiceStatus, describeSetupSteps, cmdService (install, status, uninstall, --print) run unchanged.
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';
import { readFileSync } from 'node:fs';

const [lair, casesPath] = process.argv.slice(2);
const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const hx = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const list = a => (a.length ? a.map(hx).join(',') : '_');
const m = await import(pathToFileURL(join(lair, 'blocks_ts.ts')).href);

let out = [];
process.env.PATH = '/a:/usr/bin:rel:/b';
const realLog = console.log, realWrite = process.stdout.write.bind(process.stdout);
const world = c => {
  const w = { calls: [], logs: [], writes: [], tick: 0, polls: [], mainIx: 0, respIx: 0, liveDone: false, ...c.world };
  globalThis.__w = w;
  console.log = (...a) => { w.logs.push(a.join(' ')); };
  process.stdout.write = t => { w.writes.push(String(t)); return true; };
  process.exitCode = undefined;
  return w;
};
const done = () => { console.log = realLog; process.stdout.write = realWrite; };

async function runCase(c) {
  switch (c.k) {
    case 'E': { const r = m.parseExecStart(c.value); return r === null ? 'N' : 'O' + list(r); }
    case 'V': { try { return hx(m.serializeEnvironment(c.name, c.value)); } catch { return 'X'; } }
    case 'P': return hx(m.servicePathValue(c.path));
    case 'R': { try { return hx(m.renderUnit({ execWords: c.words, dataDir: c.dir, pathValue: c.path })); } catch { return 'X'; } }
    case 'U': {
      world({ world: { file: c.text } });
      const r = m.readUnitFile('/u/lair-host.service');
      return ['U', r.exists ? 1 : 0, r.dataDir === null ? '-' : hx(r.dataDir), r.execStart === null ? 0 : 1, list(r.execStart ?? [])].join(':');
    }
    case 'S': {
      const w = world(c);
      const s = await m.readServiceStatus();
      const warn = s.lingerWarning === undefined ? '-' : hx(s.lingerWarning.split(' — ')[1]);
      return ['S', s.linger, s.nRestarts === null ? '-' : s.nRestarts, hx(s.enabled), hx(s.active), warn].join(':');
    }
    case 'D': {
      world(c);
      const rows = await m.describeSetupSteps(c.dir);
      return rows.map(r => `${r.step}.${r.state}.${why(r)}`).join(',');
    }
    case 'I': {
      const w = world(c);
      try { await m.cmdService(new Map(c.flags), 'install'); } catch (e) { return installKind(String(e.message)); }
      const log = JSON.parse(w.logs.join('\n'));
      const stopped = w.calls.some(x => x.startsWith('systemctl --user stop '));
      const poll = !log.started ? '-' : log.confirmed ? 'c' + log.confirmed.pid : 't';
      return ['Go', log.replaced ? 1 : 0, stopped ? 1 : 0, poll].join(':');
    }
    case 'N': {
      const w = world(c);
      try { await m.cmdService(new Map(), 'uninstall'); } catch (e) { return /이 기계에서는/.test(e.message) ? 'NoSystemd' : /끄지 못했어/.test(e.message) ? 'DisableFailed' : /daemon-reload/.test(e.message) ? 'ReloadFailed' : 'ERR ' + e.message; }
      return JSON.parse(w.logs.join('\n')).removed ? 'Removed' : 'NoUnit';
    }
    case 'C': {
      const w = world(c);
      const flags = new Map(c.print ? [['print', true], ['data-dir', '/data/x']] : []);
      try { await m.cmdService(flags, c.sub ?? undefined); } catch (e) {
        return /사용법/.test(e.message) ? 'Usage' : /root로/.test(e.message) ? 'Install' : /이 기계에서는/.test(e.message) ? 'Uninstall' : 'ERR ' + e.message;
      }
      return w.writes.length ? 'Print' : 'Status';
    }
  }
  throw new Error('kind ' + c.k);
}

function why(r) {
  const t = r.text;
  const table = [['저장소에서 돌리는', 'Repo'], ['꾸러미에서 바로', 'Package'], ['current(', 'OtherCurrent'], ['설치 자리 ', 'Installed'],
    ['사용자 systemd 를 쓸 수 없어', 'NoSystemd'], ['서비스가 없어', 'NoUnit'], ['다른 데이터 폴더', 'OtherFolder'], ['켜져 있지 않아', 'NotEnabled'],
    ['다시 시작', 'Running'], ['상시 실행 준비 안 됨', 'LingerOff'], ['확인하지 못했어', 'LingerUnknown'], ['이어져', 'LingerOn']];
  const hit = table.find(([k]) => t.includes(k));
  return hit ? hit[1] : 'ERR:' + t;
}

function installKind(msg) {
  const table = [['root로', 'Root'], ['lair install 로 설치한', 'NotInstalled'], ['이 기계에서는', 'NoSystemd'], ['서비스 밖에서', 'LiveOutside'],
    ['이미 있는 서비스가', 'OtherUnit'], ['--no-start 는 같이', 'NoStartWhileActive'], ['옛 서비스를 멈추지', 'StopFailed'], ['제어문자', 'Render'],
    ['daemon-reload 에 실패', 'ReloadFailed'], ['서비스를 켜지 못했어', 'EnableFailed']];
  const hit = table.find(([k]) => msg.includes(k));
  return hit ? hit[1] : 'ERR ' + msg;
}

for (const c of cases) {
  let a;
  try { a = await runCase(c); } finally { done(); }
  out.push(a);
}
process.stdout.write(out.join('\n') + '\n');
