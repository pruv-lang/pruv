// Windows 모델 작업자의 작업 개체 보관자(docs/notes/bypass-remediation-design-2026-10-06.md 결정 4). Windows 에서만 동작한다.
// 작업자를 띄운 직후 그 pid 를 받아, PowerShell 5.1 도우미가 KILL_ON_JOB_CLOSE 작업 개체를 만들고 작업자를 넣는다. 이후 작업자가 띄우는 자손은 작업 개체를 물려받는다.
// 도우미는 작업 개체 핸들을 쥐고 표준 입력을 기다린다. 멈춤 요청("stop" 한 줄)이나 표준 입력 종료가 오면 작업 개체를 끝내고 남은 프로세스 0 을 확인해 알린다.
// 도우미(작업 개체 밖)가 죽으면 핸들이 닫혀 OS 가 남은 프로세스를 끝낸다. 작업 개체 방식은 command-supervisor.ts 의 도우미(HOLD_CSHARP·HOLD_SCRIPT)를 줄여 복제했다(그 파일은 고치지 않는다).
// 한계(경쟁): 작업자를 띄운 뒤 도우미가 뜨고 컴파일해 작업 개체에 넣기까지(보통 1~3초) 작업자가 이미 띄운 손자는 작업 개체에 들지 않는다. 작업 개체에 든 뒤에 생긴 자손만 묶인다.
//   그 구간의 손자는 기존 taskkill /T 가 작업자 본체가 살아 있을 때만 찾는다. 작업자가 먼저 끝났다면 그 손자는 정리하지 못한다.
// 그래서 작업 개체 0 만으로 정리 성공(reaped true)을 말하지 않는다(감사 필수 G). 도우미가 다음을 더한다.
//   1) 작업 개체에 넣은 직후 작업자의 자손(부모 pid 연결 + 생성 시각 순서)을 조회해, 이미 있던 것은 작업 개체에 넣어 묶는다. 넣지 못한 것이 있으면 unbound.
//   2) 멈춤 뒤 작업 개체 0 을 본 다음, 같은 방식으로 원래 작업자 pid 의 자손이 남았는지 다시 조회한다(조회만 하고 끝내지 않는다. pid 재사용으로 남의 프로세스를 끝내지 않으려는 것이다).
//   판정: 작업 개체 0 못 봄·남은 자손 보임 = false. 그 밖(clean 이어도)은 null(확인 안 함). true 는 내지 않는다.
//   이유: 넣기 전에 만들어졌다 먼저 끝난 중간 프로세스의 고아 손자는 부모 연결이 끊겨 조회로 찾지 못한다. 작업자를 작업 개체 안에서 시작했다는 보장이 없으면 빠진 자손이 없다고 말할 수 없다.
//   결과: Windows 작업자의 정리 확인은 늘 null 이하다. 앱 종료 중 돌던 작업자는 정리 확인이 없어 결과 불명으로 남는다.
// 후속(이번엔 하지 않음): 도우미가 자기 자신을 작업 개체에 넣은 뒤 작업자를 띄우고 표준 입출력·pid·시작 시각을 물려주면 이 구간이 없어지고, 그때 judgeReapLine 이 다시 true 를 낼 수 있다. 바뀌는 범위가 커서 따로 한다.
// 도우미를 만들지 못하거나 작업 개체에 못 넣으면 작업을 막지 않고 로그만 남긴 채 기존 방식(process-tree 의 taskkill)으로 돌아간다.
import { spawn, type ChildProcess } from 'node:child_process';
import { logLine } from './app-log';
import { systemPowerShellPath, systemTaskkillPath } from './windows-system';

type Log = (message: string) => void;

export type WindowsJobStop = {
  /** 이 pid 의 작업 개체 보관자가 있었고 멈춤을 처리했는가. false 면 호출부가 기존 taskkill 로 이어간다. */
  handled: boolean;
  /** true: 작업 개체 0 + 원래 작업자 자손 없음 + 못 묶은 자손 없음을 확인. false: 작업 개체 0 을 못 봤거나 남은 자손이 보임. null: 빠진 자손이 없다고 확인하지 못함(조회 실패·못 묶은 자손·pid 재사용 의심). */
  reaped: boolean | null;
};

const READY_WAIT_MS = 20_000;
const STOP_WAIT_MS = 12_000;

const CSHARP = [
  'using System; using System.Runtime.InteropServices;',
  'public static class LairWinJob {',
  '  [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr CreateJobObjectW(IntPtr a, string n);',
  '  [DllImport("kernel32.dll", SetLastError = true)] static extern bool SetInformationJobObject(IntPtr j, int c, IntPtr i, uint l);',
  '  [DllImport("kernel32.dll", SetLastError = true)] static extern bool AssignProcessToJobObject(IntPtr j, IntPtr p);',
  '  [DllImport("kernel32.dll", SetLastError = true)] static extern bool QueryInformationJobObject(IntPtr j, int c, IntPtr i, uint l, out uint r);',
  '  [DllImport("kernel32.dll", SetLastError = true)] static extern bool TerminateJobObject(IntPtr j, uint c);',
  '  [DllImport("kernel32.dll", SetLastError = true)] static extern IntPtr OpenProcess(uint a, bool i, int id);',
  '  [DllImport("kernel32.dll", SetLastError = true)] static extern bool CloseHandle(IntPtr h);',
  '  static IntPtr job = IntPtr.Zero;',
  '  public static bool Create() {',
  '    IntPtr h = CreateJobObjectW(IntPtr.Zero, null);',
  '    if (h == IntPtr.Zero) return false;',
  '    int size = IntPtr.Size == 8 ? 144 : 112;',
  '    IntPtr p = Marshal.AllocHGlobal(size);',
  '    try {',
  '      for (int i = 0; i < size; i++) Marshal.WriteByte(p, i, 0);',
  '      Marshal.WriteInt32(p, 16, 0x2000);',
  '      if (!SetInformationJobObject(h, 9, p, (uint)size)) return false;',
  '    } finally { Marshal.FreeHGlobal(p); }',
  '    job = h; return true;',
  '  }',
  // 0 이면 성공. 아니면 마지막 Win32 오류 번호.
  '  public static int Attach(int id) {',
  '    IntPtr h = OpenProcess(0x0001 | 0x0100, false, id);',
  '    if (h == IntPtr.Zero) return Marshal.GetLastWin32Error();',
  '    try { return AssignProcessToJobObject(job, h) ? 0 : Marshal.GetLastWin32Error(); } finally { CloseHandle(h); }',
  '  }',
  '  public static void Terminate() { TerminateJobObject(job, 1); }',
  // 작업 개체에 든 살아 있는 프로세스 수. 조회에 실패하면 -1.
  '  public static int Count() {',
  '    int size = 8 + IntPtr.Size;',
  '    IntPtr p = Marshal.AllocHGlobal(size);',
  '    try {',
  '      for (int i = 0; i < size; i++) Marshal.WriteByte(p, i, 0);',
  '      uint r;',
  '      bool ok = QueryInformationJobObject(job, 3, p, (uint)size, out r);',
  '      if (!ok && Marshal.GetLastWin32Error() != 234) return -1;',
  '      return Marshal.ReadInt32(p, 0);',
  '    } finally { Marshal.FreeHGlobal(p); }',
  '  }',
  '}',
].join('\n');

// 표준 출력 줄: "ready"(작업 개체에 넣음) · "error <이유>" · "reaped <true|false> tree=<clean|left|unknown> unbound=<수>"(멈춤 뒤 확인). 표준 입력의 첫 줄이나 끝이 오면 멈춘다.
//   reaped = 작업 개체 0 을 봤는가, tree = 원래 작업자 pid 의 자손 재조회 결과(unknown: 조회 실패·pid 재사용 의심), unbound = 넣을 때 작업 개체에 못 넣은 자손 수(조회 실패면 -1).
const SCRIPT = [
  "$ErrorActionPreference = 'Stop'",
  "$ProgressPreference = 'SilentlyContinue'",
  'function Say($t) { [Console]::Out.WriteLine($t); [Console]::Out.Flush() }',
  // 작업자 pid 의 자손(부모 pid 가 이어지고, 각자 부모보다 늦게 만들어진 것). 작업자 pid 가 다른 프로세스로 재사용됐으면 $null(판단 불가). 조회 실패도 $null.
  'function Get-Descendants([int]$root, $rootStart) {',
  '  try {',
  '    $all = @(Get-CimInstance Win32_Process -Property ProcessId,ParentProcessId,CreationDate)',
  '    $self = $all | Where-Object { $_.ProcessId -eq $root } | Select-Object -First 1',
  '    if ($self -and $self.CreationDate -ne $rootStart) { return $null }',
  '    $found = New-Object System.Collections.ArrayList',
  '    $queue = New-Object System.Collections.Queue',
  '    $queue.Enqueue(@($root, $rootStart))',
  '    while ($queue.Count -gt 0) {',
  '      $cur = $queue.Dequeue()',
  '      foreach ($p in $all) {',
  '        if ($p.ParentProcessId -eq $cur[0] -and $p.ProcessId -ne $PID -and $p.ProcessId -ne $root -and $p.CreationDate -ge $cur[1] -and -not ($found -contains $p.ProcessId)) {',
  '          [void]$found.Add([int]$p.ProcessId); $queue.Enqueue(@($p.ProcessId, $p.CreationDate))',
  '        }',
  '      }',
  '    }',
  '    return ,@($found)',
  '  } catch { return $null }',
  '}',
  '$unbound = -1; $rootStart = $null',
  'try {',
  '  $target = [int]$env:LAIR_JOB_PID',
  '  $csText = [System.Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($env:LAIR_JOB_CS))',
  "  foreach ($n in 'LAIR_JOB_PID','LAIR_JOB_CS') { Remove-Item ('env:' + $n) -ErrorAction SilentlyContinue }",
  '  Add-Type -TypeDefinition $csText',
  '  try { $rootStart = (Get-CimInstance Win32_Process -Filter ("ProcessId=" + $target) -Property CreationDate).CreationDate } catch { $rootStart = $null }',
  "  if (-not [LairWinJob]::Create()) { throw 'job object' }",
  '  $rc = [LairWinJob]::Attach($target)',
  '  if ($rc -ne 0) { throw ("assign " + $rc) }',
  // 넣기 전에 이미 있던 자손을 찾아 작업 개체에 넣는다. 넣지 못한 것(이미 끝났거나 거부)은 unbound 로 센다.
  '  if ($rootStart) {',
  '    $early = Get-Descendants $target $rootStart',
  '    if ($null -ne $early) {',
  '      $unbound = 0',
  '      foreach ($d in $early) { if ([LairWinJob]::Attach([int]$d) -ne 0 -and (Get-Process -Id $d -ErrorAction SilentlyContinue)) { $unbound++ } }',
  '    }',
  '  }',
  "  Say 'ready'",
  '} catch {',
  "  Say ('error ' + $_.ToString().Replace(\"`r\", ' ').Replace(\"`n\", ' '))",
  '  exit 1',
  '}',
  '$null = [Console]::In.ReadLine()',
  '[LairWinJob]::Terminate()',
  '$clean = $false; $deadline = (Get-Date).AddSeconds(8)',
  'while ((Get-Date) -lt $deadline) {',
  '  $n = [LairWinJob]::Count()',
  '  if ($n -eq 0) { $clean = $true; break }',
  '  if ($n -lt 0) { break }',
  '  [LairWinJob]::Terminate()',
  '  Start-Sleep -Milliseconds 100',
  '}',
  "$tree = 'unknown'",
  'if ($clean -and $rootStart) {',
  '  $left = Get-Descendants $target $rootStart',
  "  if ($null -ne $left) { $tree = $(if (@($left | Where-Object { Get-Process -Id $_ -ErrorAction SilentlyContinue }).Count -eq 0) { 'clean' } else { 'left' }) }",
  '}',
  "Say ('reaped ' + $clean.ToString().ToLower() + ' tree=' + $tree + ' unbound=' + $unbound)",
  'exit 0',
].join('\n');

/**
 * 도우미의 "reaped ..." 줄을 정리 판정으로 옮긴다. 줄이 없거나 모양이 다르면 false(확인 못 함).
 * 작업자를 작업 개체 안에서 시작했다는 보장이 없어(머리 주석의 후속), tree=clean·unbound=0 이어도 true 를 내지 않고 null 이다.
 * 넣기 전에 생겼다 끝난 중간 프로세스의 고아 손자는 부모 연결이 끊겨 조회에서 빠지기 때문이다. 그래서 이 함수는 지금 true 를 돌려주지 않는다.
 */
export function judgeReapLine(line: string | undefined): boolean | null {
  if (!line) return false;
  const match = /^reaped (true|false) tree=(clean|left|unknown) unbound=(-?\d+)$/.exec(line.trim());
  if (!match) return false;
  if (match[1] !== 'true' || match[2] === 'left') return false;
  return null;
}

type Holder = {
  helper: ChildProcess;
  /** 작업자가 작업 개체에 들어갔으면 true. 도우미 실패·종료·시간 초과면 false. */
  ready: Promise<boolean>;
  /** 도우미가 끝났을 때 알린 "reaped ..." 줄(알리지 못하고 끝났으면 undefined). */
  done: Promise<string | undefined>;
  stopping?: Promise<WindowsJobStop>;
};

const holders = new Map<number, Holder>();

const defaultLog: Log = message => logLine('backend', message);

/** 이 작업자(pid)의 작업 개체 보관자가 있는가. 멈춤 처리가 끝나 지워진 뒤에는 false. */
export function hasWindowsJob(pid: number): boolean {
  return holders.has(pid);
}

/**
 * Windows 에서만: 작업자를 띄운 직후 불러 작업 개체 보관자를 붙인다. 기다리지 않고 바로 돌아온다(작업을 막지 않는다).
 * 작업자가 끝나면(close) 보관자를 정리해 남은 자손도 끝낸다. 만들지 못하면 로그만 남기고 기존 방식으로 돈다.
 * 돌려주는 함수는 작업자가 끝난 뒤 불러, 작업자를 넣은 도우미가 멈춤 요청 전에 이미 죽어 있었는지(작업 개체가 닫혀 OS 가 작업자를 끊었는지) 알린다(B-1078).
 */
export function attachWindowsJob(child: ChildProcess, log: Log = defaultLog): (() => boolean) | undefined {
  if (process.platform !== 'win32') return undefined;
  const pid = child.pid;
  if (!pid || holders.has(pid)) return undefined;
  let helper: ChildProcess;
  try {
    helper = spawn(systemPowerShellPath(), ['-NoProfile', '-NonInteractive', '-EncodedCommand', Buffer.from(SCRIPT, 'utf16le').toString('base64')], {
      env: { ...process.env, LAIR_JOB_PID: String(pid), LAIR_JOB_CS: Buffer.from(CSHARP, 'utf8').toString('base64') },
      stdio: ['pipe', 'pipe', 'ignore'], windowsHide: true,
    });
  } catch (error) { log(`작업 개체 보관자를 띄우지 못해 기존 방식(taskkill)으로 돌려(PID ${pid}): ${(error as Error).message}`); return undefined; }
  let resolveReady!: (ok: boolean) => void;
  let resolveDone!: (reapLine: string | undefined) => void;
  const ready = new Promise<boolean>(resolve => { resolveReady = resolve; });
  const done = new Promise<string | undefined>(resolve => { resolveDone = resolve; });
  const holder: Holder = { helper, ready, done };
  holders.set(pid, holder);
  const readyTimer = setTimeout(() => {
    log(`작업 개체 보관자가 ${READY_WAIT_MS / 1000}초 안에 준비되지 않아 기존 방식(taskkill)으로 돌려(PID ${pid})`);
    resolveReady(false);
    try { helper.kill(); } catch { /* 이미 끝났다 */ }
  }, READY_WAIT_MS);
  readyTimer.unref();
  let buffer = '';
  let reapLine: string | undefined;
  // 도우미가 넣기 실패를 알렸으면 작업자는 작업 개체 밖이라 도우미가 죽어도 끊기지 않는다.
  let attachFailed = false;
  let lostBeforeExit = false;
  helper.stdout!.setEncoding('utf8');
  helper.stdout!.on('data', (chunk: string) => {
    buffer += chunk;
    let at: number;
    while ((at = buffer.indexOf('\n')) >= 0) {
      const line = buffer.slice(0, at).trim();
      buffer = buffer.slice(at + 1);
      if (line === 'ready') { clearTimeout(readyTimer); resolveReady(true); log(`작업 개체에 작업자를 넣었어(PID ${pid})`); }
      else if (line.startsWith('error')) { attachFailed = true; clearTimeout(readyTimer); log(`작업 개체에 작업자를 넣지 못해 기존 방식(taskkill)으로 돌려(PID ${pid}): ${line.slice(5).trim().slice(0, 300)}`); resolveReady(false); }
      else if (line.startsWith('reaped')) reapLine = line;
    }
  });
  helper.stdout!.on('error', () => { /* close 에서 정리한다 */ });
  helper.stdin!.on('error', () => { /* 도우미가 먼저 끝났다 */ });
  helper.on('error', error => { attachFailed = true; log(`작업 개체 보관자 오류(PID ${pid}): ${error.message}`); resolveReady(false); });
  helper.on('close', code => {
    clearTimeout(readyTimer);
    resolveReady(false);
    if (holders.get(pid) === holder) holders.delete(pid);
    if (!holder.stopping) log(`작업 개체 보관자가 멈춤 요청 없이 끝났어(PID ${pid}, 종료 코드 ${String(code)}). 작업 개체가 닫혀 OS 가 남은 프로세스를 끝낸다`);
    resolveDone(reapLine);
  });
  // 작업자 본체가 끝나면(exit) 보관자도 정리한다. 이때 작업 개체에 남은 자손도 끝난다. close 는 자손이 stdout·stderr 를 쥐고 있으면 오지 않으므로 exit 를 쓴다.
  child.once('exit', () => {
    // 멈춤 요청 전에 도우미가 이미 없으면 작업 개체가 닫혀 작업자가 끊긴 것이다. close 순서와 상관없이 지금 프로세스가 살아 있는지로 본다.
    if (!attachFailed && !holder.stopping) lostBeforeExit = !processAlive(helper);
    void stopWindowsJob(pid, log).then(stop => { if (stop.handled) log(`작업자 종료로 작업 개체를 정리했어(PID ${pid}, ${stop.reaped === true ? '남은 프로세스 0 확인' : stop.reaped === null ? '빠진 자손 없음을 확인하지 못함' : '남은 프로세스 확인 못 함'})`); });
  });
  // 셸 exit 뒤에 처리된 넣기 실패 보고도 본다. 호출하는 쪽은 도우미 정리(close)를 기다린 뒤 부르므로 그때는 도우미 출력이 다 읽혀 있다.
  return () => lostBeforeExit && !attachFailed;
}

function processAlive(proc: ChildProcess): boolean {
  if (proc.exitCode !== null || proc.signalCode !== null || !proc.pid) return false;
  // 신호 0 은 Windows 에서도 프로세스가 아직 끝나지 않았는지만 본다.
  try { process.kill(proc.pid, 0); return true; } catch { return false; }
}

/** Job 대체 경로도 셸뿐 아니라 자손까지 끝내고 taskkill 종료를 기다린다. */
export function killWindowsTree(pid: number): Promise<void> {
  return new Promise((resolve, reject) => {
    const killer = spawn(systemTaskkillPath(), ['/PID', String(pid), '/T', '/F'], { windowsHide: true, stdio: 'ignore' });
    killer.once('error', reject);
    killer.once('close', code => {
      if (code === 0) resolve();
      else reject(new Error(`taskkill failed: ${String(code)}`));
    });
  });
}

/** 도우미 close 를 ms 동안만 기다린다. 닫혔으면 true. */
async function closedWithin(holder: Holder, ms: number): Promise<boolean> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const closed = await Promise.race([holder.done.then(() => true), new Promise<boolean>(resolve => { timer = setTimeout(() => resolve(false), ms); timer.unref(); })]);
  if (timer) clearTimeout(timer);
  return closed;
}

/**
 * 이 pid 의 작업 개체를 끝내고 남은 프로세스 0 을 확인한다. 같은 pid 에 여러 번 불러도 한 번만 돌고 같은 결과를 돌려준다.
 * 준비되지 못한 보관자도 종료를 기다린 뒤 handled false 를 돌려 호출부가 taskkill 로 이어가게 한다.
 */
export function stopWindowsJob(pid: number, log: Log = defaultLog): Promise<WindowsJobStop> {
  const holder = holders.get(pid);
  if (!holder) return Promise.resolve({ handled: false, reaped: false });
  holder.stopping ??= (async (): Promise<WindowsJobStop> => {
    if (!(await holder.ready)) {
      try { holder.helper.kill(); } catch { /* 이미 끝났다 */ }
      await closedWithin(holder, STOP_WAIT_MS);
      return { handled: false, reaped: false };
    }
    try { holder.helper.stdin!.write('stop\n'); holder.helper.stdin!.end(); } catch { /* 이미 닫혔으면 표준 입력 종료와 같다 */ }
    let timer: ReturnType<typeof setTimeout> | undefined;
    const answered = await Promise.race([holder.done.then(line => ({ line })), new Promise<'timeout'>(resolve => { timer = setTimeout(() => resolve('timeout'), STOP_WAIT_MS); timer.unref(); })]);
    if (timer) clearTimeout(timer);
    if (answered === 'timeout') {
      // 도우미가 대답하지 않으면 도우미를 끝내 작업 개체 핸들을 닫는다(OS 가 남은 프로세스를 끝낸다). 확인은 못 했으니 reaped false.
      log(`작업 개체 보관자가 ${STOP_WAIT_MS / 1000}초 안에 정리 확인을 알리지 않아 도우미를 끝내(PID ${pid})`);
      if (holder.helper.pid) {
        try { await killWindowsTree(holder.helper.pid); } catch { try { holder.helper.kill(); } catch { /* 이미 끝났다 */ } }
      }
      // 도우미가 끝내 닫히지 않으면 무기한 기다리지 않고 처리 못 함으로 돌려 호출부가 셸 묶음을 taskkill 로 끝내게 한다.
      if (!(await closedWithin(holder, STOP_WAIT_MS))) {
        log(/* i18n-keep: 로그 문구, 사용자에게 가지 않음 */ `작업 개체 보관자가 끝나지 않아 기존 방식(taskkill)으로 돌려(PID ${pid})`);
        return { handled: false, reaped: false };
      }
      return { handled: true, reaped: false };
    }
    const reaped = judgeReapLine(answered.line);
    if (reaped !== true) log(`작업 개체 정리 판정(PID ${pid}): ${answered.line ?? '도우미가 확인을 알리지 않음'}`);
    return { handled: true, reaped };
  })();
  return holder.stopping;
}
