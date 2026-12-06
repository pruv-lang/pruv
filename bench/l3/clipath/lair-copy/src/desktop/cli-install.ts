// 설정 "명령줄과 링크" 절의 주 프로세스 쪽(docs/notes/lair-command-2026-10-19.md 설계 논쟁 필수 11·권고의 설치 줄).
// lair 명령 설치·해제와 lair:// 링크 처리기 보기·바꾸기. 모두 사람이 설정에서 누를 때만 불리고, 비동기이며 감시자·타이머가 없다.
// 개발 실행(포장 안 됨·--data-dir·LAIR_NEXT_DATA_DIR)은 사용자 PATH·홈·OS 처리기를 바꾸지 않는다. 사람용 문구는 없고 코드만 돌려준다.
import { execFile } from 'node:child_process';
import { chmod, lstat, mkdir, readFile, readlink, realpath, rename, stat, symlink, unlink, writeFile } from 'node:fs/promises';
import { homedir } from 'node:os';
import { delimiter, dirname, isAbsolute, join, resolve } from 'node:path';
import { app } from 'electron';
import { systemPowerShellPath } from '../backend/windows-system';
import { CLI_DATA_DIR_ENV, CLI_LINK_REGISTER_ARGS } from '../shared/cli-door';
import type { CliDoorStatus, CliInstallStatus, LinkHandlerStatus } from '../shared/cli-bridge';
import { DESKTOP_FILE } from './capture-overlay';
import type { IpcRegister } from './ipc-register';
import { launch } from './single-instance';
import { execToken } from './update/registrations';

const COMMAND = 'lair';
const SCHEME = 'lair';
const MIME = 'x-scheme-handler/lair';
/** Windows 등록 인자(공유 상수). 단일 실행 자동 등록(single-instance.ts registerLinkHandlerIfMissing)과 같아야 isDefaultProtocolClient 가 맞는다. */
const WINDOWS_LINK_ARGS = [...CLI_LINK_REGISTER_ARGS];
const DEB_LINK = `/usr/bin/${COMMAND}`;
const DEB_DESKTOP = `/usr/share/applications/${DESKTOP_FILE}`;
const TOOL_TIMEOUT_MS = 15_000;
/** 사용자 데이터 폴더(XDG 규격: $XDG_DATA_HOME 이 절대 경로면 그것, 아니면 ~/.local/share). .desktop 조회와 tar.gz 등록이 같이 쓴다. */
function userDataHome(): string {
  const given = process.env.XDG_DATA_HOME;
  return given && isAbsolute(given) ? given : join(homedir(), '.local', 'share');
}

/** 포장 안 된 실행이거나 시험 데이터 폴더 실행이면 참. 설치판의 PATH·링크·처리기를 덮지 않게 한다. */
function devRun(): boolean {
  return !app.isPackaged || launch.dataArgument !== undefined || Boolean(process.env[CLI_DATA_DIR_ENV]);
}

/** 이 꾸러미의 명령 껍데기(맥 Contents/Resources/bin/lair, Windows·Linux resources 아래 bin). */
const shellDir = (): string => join(process.resourcesPath, 'bin');
const shellFile = (): string => join(shellDir(), process.platform === 'win32' ? `${COMMAND}.cmd` : COMMAND);
const localLink = (): string => join(homedir(), '.local', 'bin', COMMAND);

function run(file: string, args: string[], env?: NodeJS.ProcessEnv): Promise<string> {
  return new Promise((done, fail) => {
    execFile(file, args, { env: env ?? process.env, timeout: TOOL_TIMEOUT_MS, windowsHide: true, maxBuffer: 256 * 1024 }, (error, stdout) => {
      if (error) fail(error); else done(String(stdout));
    });
  });
}

/** 눌림이 겹쳐도 한 번에 하나만 돈다(PATH 읽고 쓰기·링크 만들기가 서로 끼어들지 않게). */
let queue: Promise<unknown> = Promise.resolve();
function exclusive<T>(job: () => Promise<T>): Promise<T> {
  const next = queue.then(job, job);
  queue = next.catch(() => undefined);
  return next;
}

// ---- 맥·Linux: ~/.local/bin/lair 심볼릭 링크 ----

/** 링크가 이 꾸러미 껍데기를 곧바로 가리키는지. 상대 링크는 링크 폴더 기준으로 풀고, 위치 표기가 달라도 실제 경로가 같으면 같다. */
async function pointsAtShell(link: string): Promise<boolean> {
  const target = resolve(dirname(link), await readlink(link));
  const shell = shellFile();
  if (target === shell) return true;
  const [a, b] = await Promise.all([realpath(target).catch(() => null), realpath(shell).catch(() => null)]);
  return a !== null && a === b;
}

type LinkKind = 'ours' | 'missing' | 'other';
async function linkKind(link: string): Promise<LinkKind> {
  let info;
  try { info = await lstat(link); } catch (error) {
    if ((error as NodeJS.ErrnoException).code === 'ENOENT') return 'missing';
    throw error;
  }
  if (!info.isSymbolicLink()) return 'other';
  return (await pointsAtShell(link).catch(() => false)) ? 'ours' : 'other';
}

function localBinOnPath(): boolean {
  const wanted = dirname(localLink());
  return (process.env.PATH ?? '').split(delimiter).some(entry => entry !== '' && resolve(entry) === wanted);
}

async function unixStatus(): Promise<CliInstallStatus> {
  const link = localLink();
  const kind = await linkKind(link).catch(() => 'other' as const);
  if (kind === 'ours') return { state: 'installed', path: link, onPath: localBinOnPath() };
  if (process.platform === 'linux' && (await linkKind(DEB_LINK).catch(() => 'other' as const)) === 'ours') return { state: 'package', path: DEB_LINK, onPath: true };
  if (kind === 'other') return { state: 'other', path: link, reason: 'other-owner' };
  return { state: 'missing', path: link, onPath: localBinOnPath() };
}

async function unixInstall(): Promise<CliInstallStatus> {
  const link = localLink();
  const before = await unixStatus();
  if (before.state !== 'missing') return before;
  try {
    await stat(shellFile());
    await mkdir(dirname(link), { recursive: true });
    await symlink(shellFile(), link);
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code !== 'EEXIST') return { ...(await unixStatus()), reason: 'failed' };
  }
  return unixStatus();
}

async function unixUninstall(): Promise<CliInstallStatus> {
  const link = localLink();
  const before = await unixStatus();
  // 링크가 우리 껍데기를 가리킬 때만 지운다. 다른 프로그램의 파일은 건드리지 않는다.
  if (before.state !== 'installed') return before;
  try { await unlink(link); } catch { return { ...(await unixStatus()), reason: 'failed' }; }
  return unixStatus();
}

// ---- Windows: 사용자 PATH 에 resources\bin 더하고 빼기 ----

const POWERSHELL = (): string => systemPowerShellPath();
/**
 * 경로와 동작은 스크립트 글에 끼우지 않고 환경 변수로 넘긴다. setx 는 쓰지 않는다(1024자 잘림).
 * HKCU\Environment 의 Path 를 펼치지 않은 원문과 값 종류로 읽고, 다른 항목·빈 항목·순서·종류는 그대로 둔 채 우리 항목만 더하거나 뺀다.
 * 실제로 쓴 뒤에만 WM_SETTINGCHANGE 를 알린다. 설치 제거기(scripts/windows-installer.nsi 의 un.RemoveCliPath)와 같은 방식으로 맞춘다.
 */
const PATH_SCRIPT = [
  "$ErrorActionPreference = 'Stop'",
  '$bin = $env:LAIR_CLI_BIN',
  '$mode = $env:LAIR_CLI_MODE',
  "function Norm($s) { return $s.Trim().Trim('\"').TrimEnd('\\').ToLowerInvariant() }",
  "$write = ($mode -eq 'add' -or $mode -eq 'remove')",
  '$has = $false',
  '$changed = $false',
  '$key = $null',
  'try {',
  "  $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment', $write)",
  "  if ($null -eq $key -and $mode -eq 'add') { $key = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Environment') }",
  '  if ($null -ne $key) {',
  "    $raw = ''",
  '    $kind = [Microsoft.Win32.RegistryValueKind]::ExpandString',
  "    $exists = (@($key.GetValueNames()) -contains 'Path')",
  '    if ($exists) {',
  "      $raw = [string]$key.GetValue('Path', '', [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)",
  "      $kind = $key.GetValueKind('Path')",
  '    }',
  '    $usable = ($kind -eq [Microsoft.Win32.RegistryValueKind]::String -or $kind -eq [Microsoft.Win32.RegistryValueKind]::ExpandString)',
  '    if (-not $usable) {',
  "      if ($write) { throw 'Path value kind is not String or ExpandString' }",
  "      $raw = ''",
  '    }',
  "    $items = @()",
  "    if ($raw -ne '') { $items = @($raw.Split(';')) }",
  '    $expand = ($kind -eq [Microsoft.Win32.RegistryValueKind]::ExpandString)',
  '    $binNorm = Norm $bin',
  '    $keep = @()',
  '    foreach ($item in $items) {',
  '      $match = $false',
  "      if ($item -ne '') {",
  '        if ((Norm $item) -eq $binNorm) { $match = $true }',
  '        elseif ($expand -and (Norm ([Environment]::ExpandEnvironmentVariables($item))) -eq $binNorm) { $match = $true }',
  '      }',
  '      if ($match) { $has = $true } else { $keep += $item }',
  '    }',
  "    if ($mode -eq 'add' -and -not $has) {",
  "      if ($raw -eq '') { $new = $bin } else { $new = $raw + ';' + $bin }",
  "      $key.SetValue('Path', $new, $kind)",
  '      $has = $true',
  '      $changed = $true',
  "    } elseif ($mode -eq 'remove' -and $has) {",
  "      $new = ($keep -join ';')",
  "      if ($new -eq '') { $key.DeleteValue('Path') } else { $key.SetValue('Path', $new, $kind) }",
  '      $has = $false',
  '      $changed = $true',
  '    }',
  '  }',
  '} finally {',
  '  if ($null -ne $key) { $key.Close() }',
  '}',
  'if ($changed) {',
  '  try {',
  "    $sig = '[DllImport(\"user32.dll\", CharSet = CharSet.Unicode, SetLastError = true)] public static extern IntPtr SendMessageTimeout(IntPtr hWnd, uint Msg, UIntPtr wParam, string lParam, uint fuFlags, uint uTimeout, out UIntPtr lpdwResult);'",
  "    Add-Type -MemberDefinition $sig -Name 'NativeBroadcast' -Namespace 'LairCli'",
  '    $result = [UIntPtr]::Zero',
  "    [void][LairCli.NativeBroadcast]::SendMessageTimeout([IntPtr]0xFFFF, 0x1A, [UIntPtr]::Zero, 'Environment', 2, 5000, [ref]$result)",
  '  } catch { }',
  '}',
  "if ($has) { Write-Output 'present' } else { Write-Output 'absent' }",
].join('\n');

/**
 * PowerShell 스크립트를 -EncodedCommand 로 돌려 표준 출력을 돌려준다. 스크립트 글에는 값을 끼우지 않고 값은 env(환경 변수)로만 넘긴다.
 * 문 열기 전 권한 판정(lair-command-door.ts)도 이 함수를 같이 쓴다.
 */
export function runPowerShell(script: string, env: Record<string, string>): Promise<string> {
  const encoded = Buffer.from(script, 'utf16le').toString('base64');
  return run(POWERSHELL(), ['-NoProfile', '-NonInteractive', '-EncodedCommand', encoded], { ...process.env, ...env });
}

/** 사용자 PATH 에 우리 bin 폴더가 있는지(mode 에 따라 더하거나 빼고 난 뒤). */
async function windowsPath(mode: 'read' | 'add' | 'remove'): Promise<boolean> {
  const out = await runPowerShell(PATH_SCRIPT, { LAIR_CLI_BIN: shellDir(), LAIR_CLI_MODE: mode });
  return out.trim().endsWith('present');
}

async function windowsStatus(): Promise<CliInstallStatus> {
  try {
    const present = await windowsPath('read');
    return { state: present ? 'installed' : 'missing', path: shellDir(), onPath: present };
  } catch {
    return { state: 'missing', path: shellDir(), reason: 'failed' };
  }
}

async function windowsChange(mode: 'add' | 'remove'): Promise<CliInstallStatus> {
  try {
    if (mode === 'add') await stat(shellFile());
    await windowsPath(mode);
  } catch {
    return { ...(await windowsStatus()), reason: 'failed' };
  }
  const after = await windowsStatus();
  return after.reason ? after : { ...after, reason: 'new-terminal' };
}

// ---- lair 명령: 다섯 처리기 중 앞 셋 ----

const supported = (): boolean => process.platform === 'darwin' || process.platform === 'linux' || process.platform === 'win32';

export function cliInstallStatus(): Promise<CliInstallStatus> {
  return exclusive(async () => {
    if (!supported()) return { state: 'unsupported' };
    if (devRun()) return { state: 'dev', reason: 'dev-run' };
    return process.platform === 'win32' ? windowsStatus() : unixStatus();
  });
}

export function cliInstall(): Promise<CliInstallStatus> {
  return exclusive(async () => {
    if (!supported()) return { state: 'unsupported' };
    if (devRun()) return { state: 'dev', reason: 'dev-run' };
    return process.platform === 'win32' ? windowsChange('add') : unixInstall();
  });
}

export function cliUninstall(): Promise<CliInstallStatus> {
  return exclusive(async () => {
    if (!supported()) return { state: 'unsupported' };
    if (devRun()) return { state: 'dev', reason: 'dev-run' };
    return process.platform === 'win32' ? windowsChange('remove') : unixUninstall();
  });
}

// ---- lair:// 링크 처리기 ----

/** Linux 의 기본 처리기 .desktop 이름(xdg-mime). 설정이 없으면 빈 글. Electron 의 isDefaultProtocolClient 는 Linux 에서 동기로 도구를 부르므로 쓰지 않는다. */
async function linuxHandlerDesktop(): Promise<string> {
  try { return (await run('xdg-mime', ['query', 'default', MIME])).trim(); } catch { return ''; }
}

/** .desktop 파일 이름이 안전한 한 칸 이름인지(xdg-mime 출력으로 다른 경로를 읽지 않게). */
const DESKTOP_NAME = /^[^/\\\0\s]+\.desktop$/;

/** .desktop Exec 값의 첫 칸(따옴표 안이면 닫는 따옴표까지, 아니면 첫 공백 앞). */
function execFirstToken(value: string): string {
  const text = value.trim();
  if (text.startsWith('"')) { const end = text.indexOf('"', 1); return end > 0 ? text.slice(1, end) : ''; }
  return text.split(/\s/, 1)[0] ?? '';
}

/**
 * 그 이름의 .desktop 을 찾아($XDG_DATA_HOME, 없으면 ~/.local/share 의 applications 우선, 그다음 $XDG_DATA_DIRS 각 applications, 비어 있으면 /usr/local/share·/usr/share)
 * [Desktop Entry] 의 Exec 첫 칸을 돌려준다. 먼저 찾은 파일이 이긴다. 없으면 null.
 */
async function desktopExecFirst(name: string): Promise<string | null> {
  if (!DESKTOP_NAME.test(name)) return null;
  const dataDirs = (process.env.XDG_DATA_DIRS || '/usr/local/share:/usr/share').split(':').filter(dir => dir !== '' && isAbsolute(dir));
  for (const base of [userDataHome(), ...dataDirs]) {
    let text: string;
    try { text = await readFile(join(base, 'applications', name), 'utf8'); } catch { continue; }
    let inEntry = false;
    for (const row of text.split(/\r?\n/)) {
      if (row.startsWith('[')) { inEntry = row.trim() === '[Desktop Entry]'; continue; }
      if (inEntry && row.startsWith('Exec=')) return execFirstToken(row.slice('Exec='.length)) || null;
    }
    return null;
  }
  return null;
}

/** 우리 이름의 .desktop 이 실제로 지금 이 실행 파일을 가리키는지(실제 경로 비교). 다른 설치의 같은 이름 파일은 기본으로 보지 않는다. */
async function desktopPointsAtMe(name: string): Promise<boolean> {
  const exec = await desktopExecFirst(name);
  if (exec === null) return false;
  const [a, b] = await Promise.all([realpath(exec).catch(() => null), realpath(process.execPath).catch(() => null)]);
  return a !== null && a === b;
}

async function linkHandlerStatus(): Promise<LinkHandlerStatus> {
  const canSet = supported() && !devRun();
  const reason = canSet ? {} : { reason: supported() ? 'dev-run' as const : 'unsupported' as const };
  if (process.platform === 'linux') {
    const desktop = await linuxHandlerDesktop();
    return { isDefault: desktop === DESKTOP_FILE && await desktopPointsAtMe(desktop),...(desktop ? { handlerName: desktop.replace(/\.desktop$/, '') } : {}), canSet, ...reason };
  }
  if (process.platform === 'win32' || process.platform === 'darwin') {
    let isDefault = false;
    let handlerName: string | undefined;
    try {
      isDefault = process.platform === 'win32' ? app.isDefaultProtocolClient(SCHEME, process.execPath, WINDOWS_LINK_ARGS) : app.isDefaultProtocolClient(SCHEME);
      handlerName = app.getApplicationNameForProtocol(`${SCHEME}://`) || undefined;
    } catch { /* 질의를 못 하면 기본이 아닌 것으로 보인다 */ }
    return { isDefault, ...(handlerName ? { handlerName } : {}), canSet, ...reason };
  }
  return { isDefault: false, canSet: false, reason: 'unsupported' };
}

/** 꾸러미 .deb 가 둔 .desktop 이 이 실행 파일을 가리키는지(tar.gz 와 가른다). */
async function debInstalled(): Promise<boolean> {
  try { return (await readFile(DEB_DESKTOP, 'utf8')).includes(process.execPath); } catch { return false; }
}

/** 꾸러미 .deb 의 .desktop(scripts/package-linux-preview.py desktop_entry)과 같은 이름·아이콘. Exec 는 이 실행 파일의 절대 경로다. */
function desktopEntry(exec: string): string {
  return ['[Desktop Entry]', 'Type=Application', 'Name=Lair', `Exec=${exec} ${CLI_LINK_REGISTER_ARGS.join(' ')} %u`, 'Icon=lair', 'Terminal=false',
    'Categories=Development;Utility;', `MimeType=${MIME};`, ''].join('\n');
}

async function linuxSetHandler(): Promise<boolean> {
  if (await debInstalled()) {
    // 앱의 데스크톱 이름이 꾸러미 .desktop 이름일 때만 Electron 의 등록을 쓴다(xdg-settings 가 CHROME_DESKTOP 을 이름으로 쓴다).
    if (process.env.CHROME_DESKTOP === DESKTOP_FILE && app.setAsDefaultProtocolClient(SCHEME)) return true;
    await run('xdg-mime', ['default', DESKTOP_FILE, MIME]);
    return true;
  }
  const exec = execToken(process.execPath);
  if (exec === null) return false;
  const dir = join(userDataHome(), 'applications');
  await mkdir(dir, { recursive: true });
  const file = join(dir, DESKTOP_FILE);
  const temporary = `${file}.tmp-${process.pid}`;
  await writeFile(temporary, desktopEntry(exec), { mode: 0o644 });
  await chmod(temporary, 0o644);
  await rename(temporary, file).catch(async error => { await unlink(temporary).catch(() => undefined); throw error; });
  // 캐시 갱신 도구가 없으면 건너뛴다(없어도 xdg-mime 은 동작한다). 기본 처리기 지정은 따로 한다.
  await run('update-desktop-database', [dir]).catch(() => undefined);
  await run('xdg-mime', ['default', DESKTOP_FILE, MIME]);
  return true;
}

async function linkHandlerSet(): Promise<LinkHandlerStatus> {
  if (!supported() || devRun()) return linkHandlerStatus();
  let attempted = false;
  try {
    if (process.platform === 'win32') attempted = app.setAsDefaultProtocolClient(SCHEME, process.execPath, WINDOWS_LINK_ARGS);
    else if (process.platform === 'darwin') attempted = app.setAsDefaultProtocolClient(SCHEME);
    else attempted = await linuxSetHandler();
  } catch { attempted = false; }
  const after = await linkHandlerStatus();
  return !after.isDefault || !attempted ? { ...after, reason: 'failed' } : after;
}

/** 이 앱을 lair:// 링크의 기본 처리기로 지정한다. 창 IPC 와 AI 앱 동작(app.link-handler-set, 늘 확인 카드)이 같은 함수·같은 직렬화를 쓴다. */
export function setLinkHandler(): Promise<LinkHandlerStatus> {
  return exclusive(linkHandlerSet);
}

/** 연결 창 좁은 통로(remote:host-admin)도 같은 처리를 쓰도록 설치 상태·설치·해제·링크 처리기 상태를 묶는다. 링크 처리기 바꾸기는 OS 고르기 창이 이 컴퓨터에 떠서 넣지 않는다. */
export interface CliAdminOps {
  cliStatus(): Promise<CliInstallStatus>;
  install(): Promise<CliInstallStatus>;
  uninstall(): Promise<CliInstallStatus>;
  status(): Promise<{ cli: CliInstallStatus; linkHandler: LinkHandlerStatus }>;
}

export function cliAdminOps(doorStatus: () => CliDoorStatus): CliAdminOps {
  const withDoor = async (job: Promise<CliInstallStatus>): Promise<CliInstallStatus> => ({ ...await job, door: doorStatus() });
  const cliStatus = (): Promise<CliInstallStatus> => withDoor(cliInstallStatus());
  return {
    cliStatus,
    install: () => withDoor(cliInstall()),
    uninstall: () => withDoor(cliUninstall()),
    status: async () => ({ cli: await cliStatus(), linkHandler: await linkHandlerStatus() }),
  };
}

/**
 * 다섯 IPC 처리기를 등록한다(인자 없음). 채널 표(src/shared/ipc-channels.ts)가 창에서 온 호출만 받는다.
 * doorStatus 는 명령 문의 지금 상태를 읽는 좁은 함수(lair-command-door.ts 가 넘긴다). 설치 상태 응답에 door 칸으로 싣는다.
 */
export function registerCliInstall(ipc: Pick<IpcRegister, 'handle'>, doorStatus: () => CliDoorStatus): void {
  const ops = cliAdminOps(doorStatus);
  ipc.handle('lair:cli-install-status', () => ops.cliStatus());
  ipc.handle('lair:cli-install', () => ops.install());
  ipc.handle('lair:cli-uninstall', () => ops.uninstall());
  ipc.handle('lair:link-handler-status', () => linkHandlerStatus());
  ipc.handle('lair:link-handler-set', () => exclusive(linkHandlerSet));
}
