// @source src/desktop/linux-relaunch.ts 29,35-51,57-61,64-69,72-76,82-106,109-142,353-361
export type StatRead = { result: 'alive'; start: string } | { result: 'gone' } | { result: 'unknown' };
export function procStatOf(read: (path: string) => string, pid: number): StatRead {
  let text: string;
  try {
    text = read('/proc/' + pid + '/stat');
  } catch (error) {
    const code = (error as { code?: unknown } | null)?.code;
    return code === 'ENOENT' || code === 'ESRCH' ? { result: 'gone' } : { result: 'unknown' };
  }
  const close = text.lastIndexOf(')');
  if (close < 0) return { result: 'unknown' };
  const fields = text.slice(close + 1).trim().split(/\s+/);
  const state = fields[0];
  const start = fields[19];
  if (!state || !start) return { result: 'unknown' };
  if (state === 'Z') return { result: 'gone' };
  return { result: 'alive', start: start };
}
const O_CLOEXEC = 0o2000000;
const CLOSABLE_TARGET = /^(socket|pipe):\[\d+\]$/;

export interface InheritedFd { fd: number; target: string }
export interface InheritScan { scanned: number; other: number; failed: number; ms: number; error?: string }
export function parseFdFlags(text: string): number | null {
  const match = /^flags:\s*([0-7]+)\s*$/m.exec(text);
  if (!match) return null;
  const value = Number.parseInt(match[1], 8);
  return Number.isNaN(value) ? null : value;
}
export interface FdCloseFs {
  readlinkSync(path: string): string;
  readFileSync(path: string, encoding: 'utf8'): string;
  closeSync(fd: number): void;
}
export function closeInheritedFds(fs: FdCloseFs, list: unknown, parseFlags: (text: string) => number | null): { closed: string[]; skipped: string[] } {
  const closed: string[] = [];
  const skipped: string[] = [];
  const seen = new Set<number>();
  const items: unknown[] = Array.isArray(list) ? list : [];
  for (const item of items) {
    const fd = (item as { fd?: unknown } | null)?.fd;
    try {
      if (typeof fd !== 'number' || !Number.isInteger(fd) || fd < 4) { skipped.push(String(fd) + /* i18n-keep: relaunch.log·helper.log 기록 */ ':번호 이상'); continue; }
      if (seen.has(fd)) { skipped.push(fd + /* i18n-keep: relaunch.log·helper.log 기록 */ ':중복'); continue; }
      seen.add(fd);
      const target = (item as { target?: unknown }).target;
      if (typeof target !== 'string' || !/^(socket|pipe):\[\d+\]$/.test(target)) { skipped.push(fd + /* i18n-keep: relaunch.log·helper.log 기록 */ ':대상 형식'); continue; }
      if (fs.readlinkSync('/proc/self/fd/' + fd) !== target) { skipped.push(fd + /* i18n-keep: relaunch.log·helper.log 기록 */ ':대상 다름'); continue; }
      const flags = parseFlags(fs.readFileSync('/proc/self/fdinfo/' + fd, 'utf8'));
      if (flags === null) { skipped.push(fd + /* i18n-keep: relaunch.log·helper.log 기록 */ ':플래그 해석 실패'); continue; }
      if (flags & 0o2000000) { skipped.push(fd + /* i18n-keep: relaunch.log·helper.log 기록 */ ':O_CLOEXEC 있음'); continue; }
      fs.closeSync(fd);
      closed.push(fd + ':' + target);
    } catch (error) {
      skipped.push(String(fd) + ':' + ((error as { code?: unknown } | null)?.code || /* i18n-keep: relaunch.log·helper.log 기록 */ '읽기·닫기 실패'));
    }
  }
  return { closed: closed, skipped: skipped };
}
export function collectInheritable(): InheritScan & { list: InheritedFd[] } {
  const started = Date.now();
  const list: InheritedFd[] = [];
  let scanned = 0;
  let other = 0;
  let failed = 0;
  let names: string[];
  try {
    names = readdirSync('/proc/self/fd');
  } catch (error) {
    return { list, scanned, other, failed, ms: Date.now() - started, error: describe(error) };
  }
  const seen = new Set<number>();
  for (const name of names) {
    const fd = Number(name);
    if (!Number.isInteger(fd) || fd < 4 || seen.has(fd)) continue;
    seen.add(fd);
    scanned += 1;
    let target: string;
    let flags: number | null;
    try {
      target = readlinkSync(`/proc/self/fd/${fd}`);
      flags = parseFdFlags(readFileSync(`/proc/self/fdinfo/${fd}`, 'utf8'));
    } catch {
      failed += 1;
      continue;
    }
    if (flags === null) { failed += 1; continue; }
    if (flags & O_CLOEXEC) continue;
    if (CLOSABLE_TARGET.test(target)) list.push({ fd, target });
    else other += 1;
  }
  return { list, scanned, other, failed, ms: Date.now() - started };
}
function helperFailureText(code: unknown, detail: unknown): string {
  const text = code === 'parent' ? t('desktop.restart.helperCheckParent')
    : code === 'exec' ? t('desktop.restart.helperCheckExec')
    : code === 'cwd' ? t('desktop.restart.helperCheckCwd')
    : code === 'log' ? t('desktop.restart.helperCheckLog')
    : t('desktop.restart.helperCheckOther');
  return typeof detail === 'string' && detail ? `${text} (${detail})` : text;
}

