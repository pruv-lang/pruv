/**
 * 처음 한 번 암호 세션(docs/notes/b810-remote-routes-in-app-2026-11-11.md 논쟁 5·7): node-pty 로 ssh 를 띄워 암호 묻는 줄에 사람이 넣은 암호를 한 번 써 넣고,
 * 그 세션으로 임시 터널(-L)을 열며 등록이 끝난 뒤 공개키 줄을 받는 쪽에 넣는다. 암호는 이 파일의 지역 변수로만 있고 로그·상태·오류·반환값에 싣지 않는다.
 */
import type { IPty } from 'node-pty';
import {
  buildSshCommandArgs, buildSshTunnelArgs, classifySshFailure, parseAuthorizedKeyLines, windowsAdminAclScript,
  type SshConnectInput, type SshFailureCode, type SshPlatform,
} from '../../remote/ssh-route';
import { canConnectLocal } from './tunnels';

export type FirstLoginCode = 'done' | SshFailureCode | 'cancelled' | 'invalid' | 'forbidden-remote-port' | 'unavailable';

export interface FirstLoginInput {
  sshPath: string;
  user: string;
  host: string;
  port: number;
  identityFile: string;
  knownHostsFile: string;
  localPort: number;
  /** 링크의 외부 수신 포트(터널의 원격 쪽) */
  remotePort: number;
  tailscalePort: number | null;
  /** 받는 쪽 OS 계정 암호. 사람이 화면에 넣은 값이며 이 함수 안에서만 쓴다. */
  password: string;
  loadPty: () => typeof import('node-pty');
  timeoutMs?: number;
  signal?: AbortSignal;
}

export interface FirstLoginSession {
  localPort: number;
  /** 같은 접속 정보·같은 암호로 ssh 를 한 번 더 띄워 고정 원격 명령을 돌리고 줄을 표준 입력으로 보낸다. 'done' 이 성공. */
  installKey(publicKeyLine: string, platform: SshPlatform): Promise<FirstLoginCode>;
  /** 이 세션의 pty 를 모두 죽이고 끝날 때까지(최대 3초) 기다린다. 앱 종료 정리에서도 부른다(input.signal 취소가 이 함수를 부른다). */
  close(): Promise<void>;
}

export type OpenFirstLoginResult = { ok: true; session: FirstLoginSession } | { ok: false; code: FirstLoginCode };

const LIMIT_MS = 30_000;
const POLL_MS = 250;
const KILL_WAIT_MS = 3000;
const MARKER = 'LAIR-READY-7f3a';
const PROMPT = /password:\s*$|Password for/i;

/** posix 받는 쪽: 표식을 찍어 로그인 끝을 알리고(그 뒤에야 줄을 보낸다) 줄을 authorized_keys 에 덧붙인다. */
const POSIX_REMOTE = `printf '${MARKER}\\n'; umask 077; mkdir -p ~/.ssh && cat >> ~/.ssh/authorized_keys`;

/** Windows 받는 쪽 고정 PowerShell: 관리자 파일 여부(Match Group administrators + 관리자 그룹)를 원격에서 가려 거기에 덧붙이고 ACL 을 SID 로 맞춘다. */
const WINDOWS_REMOTE_SCRIPT = [
  "$ErrorActionPreference = 'Stop'",
  `[Console]::Out.WriteLine('${MARKER}')`,
  '$u = New-Object System.Text.UTF8Encoding($false)',
  'try { [Console]::InputEncoding = $u } catch { }',
  '$l = ([Console]::In.ReadToEnd()).Trim()',
  'if (-not $l) { exit 2 }',
  "$cfg = Join-Path $env:ProgramData 'ssh\\sshd_config'",
  '$m = (Test-Path -LiteralPath $cfg) -and (@(Get-Content -LiteralPath $cfg | Where-Object { $_ -match \'^\\s*Match\\s+Group\\s+administrators\' }).Count -gt 0)',
  "$a = $m -and ((& whoami.exe /groups) -match 'S-1-5-32-544')",
  "if ($a) { $p = Join-Path $env:ProgramData 'ssh\\administrators_authorized_keys' } else { $d = Join-Path $env:USERPROFILE '.ssh'; New-Item -ItemType Directory -Force -Path $d | Out-Null; $p = Join-Path $d 'authorized_keys' }",
  // UTF-8(BOM 없음)으로 줄만 덧붙인다. 파일 전체를 읽어 다시 쓰지 않아, 같은 계정에 다른 기기가 동시에 등록하거나 받는 쪽 앱이 키를 고쳐도 다른 줄을 덮지 않는다(B-810 감사 확인 N1).
  '$nl = [string][char]10',
  '$lead = \'\'',
  'if (Test-Path -LiteralPath $p) { $b = [System.IO.File]::ReadAllBytes($p); if ($b.Length -gt 0 -and $b[$b.Length - 1] -ne 10) { $lead = $nl } }',
  '[System.IO.File]::AppendAllText($p, $lead + $l + $nl, $u)',
  // 관리자 키 파일이면 ACL 을 SYSTEM·Administrators 두 SID 로만 맞추고 검증한다(실패하면 던져 종료 코드가 0 이 아니다).
  'if ($a) {',
  ...windowsAdminAclScript('$p').map(line => `  ${line}`),
  '}',
].join('\n');

function windowsRemoteCommand(): string {
  const encoded = Buffer.from(WINDOWS_REMOTE_SCRIPT, 'utf16le').toString('base64');
  return `powershell -NoProfile -NonInteractive -EncodedCommand ${encoded}`;
}

interface PtyHandle {
  exit: Promise<number>;
  write(data: string): void;
  kill(): void;
  exited(): boolean;
  authFailed(): boolean;
  markerSeen(): boolean;
  failure(): SshFailureCode;
}

/** pty 로 ssh 를 띄운다. 암호 줄을 보면 암호를 한 번 쓰고, 두 번째 물음이면 auth 실패로 멈춘다. 출력은 끝 2KB 만, 암호를 지워 쥔다. */
function startPty(params: { loadPty: FirstLoginInput['loadPty']; sshPath: string; args: string[]; password: string; onMarker?: () => void }): PtyHandle | null {
  let pty: IPty;
  try {
    const env: Record<string, string> = {};
    for (const [key, value] of Object.entries(process.env)) {
      if (typeof value === 'string' && key !== 'SSH_ASKPASS' && key !== 'SSH_ASKPASS_REQUIRE') env[key] = value;
    }
    pty = params.loadPty().spawn(params.sshPath, params.args, { name: 'xterm', cols: 160, rows: 30, env });
  } catch {
    return null;
  }
  const password = params.password;
  let tail = '';
  let prompt = '';
  let passwordSent = false;
  let authFailed = false;
  let markerSeen = false;
  let exited = false;
  const data = pty.onData(chunk => {
    const text = password ? chunk.split(password).join('') : chunk;
    tail = (tail + text).slice(-2048);
    prompt = (prompt + text).slice(-256);
    if (!markerSeen && tail.includes(MARKER)) {
      markerSeen = true;
      params.onMarker?.();
    }
    if (PROMPT.test(prompt)) {
      prompt = '';
      if (!passwordSent) {
        passwordSent = true;
        pty.write(`${password}\r`);
      } else {
        authFailed = true;
        try { pty.kill(); } catch { /* 이미 끝남 */ }
      }
    }
  });
  const exit = new Promise<number>(resolve => {
    const done = pty.onExit(event => {
      exited = true;
      data.dispose();
      done.dispose();
      resolve(event.exitCode);
    });
  });
  return {
    exit,
    write: text => { if (!exited) pty.write(text); },
    kill: () => { if (!exited) { try { pty.kill(); } catch { /* 이미 끝남 */ } } },
    exited: () => exited,
    authFailed: () => authFailed,
    markerSeen: () => markerSeen,
    failure: () => (authFailed ? 'auth' : classifySshFailure(tail)),
  };
}

/** pty 들을 죽이고 모두 끝날 때까지 기다린다(최대 KILL_WAIT_MS, 타이머는 늘 해제한다). */
async function killAndWait(handles: PtyHandle[]): Promise<void> {
  for (const handle of handles) handle.kill();
  let timer: NodeJS.Timeout | undefined;
  const limit = new Promise<void>(resolve => { timer = setTimeout(resolve, KILL_WAIT_MS); });
  try { await Promise.race([Promise.all(handles.map(handle => handle.exit)).then(() => undefined), limit]); } finally { if (timer) clearTimeout(timer); }
}

/** ms 뒤나 wake 가 이뤄지면 끝나는 기다림(타이머는 늘 해제한다). */
function pause(ms: number, wake: Promise<unknown>): Promise<void> {
  return new Promise(resolve => {
    const timer = setTimeout(resolve, ms);
    void wake.then(() => { clearTimeout(timer); resolve(); });
  });
}

/**
 * 암호 세션으로 ssh -N -L 을 열고 로컬 포트가 받을 때까지(최대 30초) 기다린다. 취소(signal)·시간 초과면 pty 를 죽이고 코드로 돌려준다.
 * 호스트 키는 known_hosts 에 미리 있어야 한다(StrictHostKeyChecking=yes).
 */
export async function openFirstLoginSession(input: FirstLoginInput): Promise<OpenFirstLoginResult> {
  const connect: SshConnectInput = {
    user: input.user, host: input.host, port: input.port, identityFile: input.identityFile, knownHostsFile: input.knownHostsFile,
    batchMode: false, passwordAuth: true,
  };
  const built = buildSshTunnelArgs({ ...connect, localPort: input.localPort, remotePort: input.remotePort, tailscalePort: input.tailscalePort });
  if (!built.ok) return { ok: false, code: built.code === 'invalid-input' ? 'invalid' : built.code };
  if (typeof input.password !== 'string' || input.password.length === 0 || /[\r\n\0]/.test(input.password)) return { ok: false, code: 'invalid' };
  const password = input.password;
  const limit = input.timeoutMs ?? LIMIT_MS;

  const tunnel = startPty({ loadPty: input.loadPty, sshPath: input.sshPath, args: built.args, password });
  if (!tunnel) return { ok: false, code: 'unavailable' };

  let aborted = input.signal?.aborted ?? false;
  let wakeAbort: () => void = () => undefined;
  const abortPromise = new Promise<void>(resolve => { wakeAbort = resolve; });
  const onAbort = (): void => { aborted = true; wakeAbort(); };
  input.signal?.addEventListener('abort', onAbort, { once: true });
  const wake = Promise.race([tunnel.exit, abortPromise]);
  const deadline = Date.now() + limit;
  let opened = false;
  let failure: FirstLoginCode = 'timeout';
  try {
    for (;;) {
      if (aborted) { failure = 'cancelled'; break; }
      if (tunnel.exited()) { failure = tunnel.failure(); break; }
      if (await canConnectLocal(input.localPort, POLL_MS)) { opened = true; break; }
      if (Date.now() >= deadline) { failure = 'timeout'; break; }
      await pause(POLL_MS, wake);
    }
  } finally {
    input.signal?.removeEventListener('abort', onAbort);
  }
  if (!opened) {
    await killAndWait([tunnel]);
    return { ok: false, code: failure };
  }

  const running = new Set<PtyHandle>([tunnel]);
  let closed = false;
  const session: FirstLoginSession = {
    localPort: input.localPort,
    async close() {
      closed = true;
      const handles = [...running];
      running.clear();
      await killAndWait(handles);
    },
    async installKey(publicKeyLine, platform) {
      if (closed) return 'cancelled';
      if (typeof publicKeyLine !== 'string' || /[\r\n]/.test(publicKeyLine) || parseAuthorizedKeyLines(publicKeyLine).length !== 1) return 'invalid';
      const command = buildSshCommandArgs(connect, platform === 'win32' ? windowsRemoteCommand() : POSIX_REMOTE);
      if (!command.ok) return command.code === 'invalid-input' ? 'invalid' : command.code;
      // 표식이 찍힌 뒤(= 로그인이 끝나 원격 명령이 stdin 을 읽을 차례)에만 줄을 보낸다. 앞서 보내면 암호 읽기가 지워 버린다.
      // 앞의 빈 줄은 기존 파일 끝에 줄바꿈이 없을 때 줄이 붙는 것을 막고, 마지막 ^D 는 표준 입력을 닫는다.
      let handle: PtyHandle | null = null;
      let early = false;
      const send = (): void => { if (handle) handle.write(`\n${publicKeyLine}\n\x04`); else early = true; };
      handle = startPty({ loadPty: input.loadPty, sshPath: input.sshPath, args: command.args, password, onMarker: send });
      if (!handle) return 'unavailable';
      if (early) send();
      running.add(handle);
      const started = handle;
      let timer: NodeJS.Timeout | undefined;
      const timedOut = new Promise<'timeout'>(resolve => { timer = setTimeout(() => resolve('timeout'), limit); });
      try {
        const outcome = await Promise.race([started.exit, timedOut]);
        if (outcome === 'timeout') { started.kill(); return closed ? 'cancelled' : 'timeout'; }
        if (closed) return 'cancelled';
        if (started.authFailed()) return 'auth';
        if (outcome === 0 && started.markerSeen()) return 'done';
        const code = started.failure();
        return code === 'auth' || code === 'hostkey' || code === 'refused' || code === 'timeout' || code === 'forward' ? code : 'other';
      } finally {
        if (timer) clearTimeout(timer);
        running.delete(started);
        started.kill();
      }
    },
  };
  // 세션이 스스로 끊겨도 목록에서 빠지게 한다.
  void tunnel.exit.then(() => running.delete(tunnel));
  return { ok: true, session };
}
