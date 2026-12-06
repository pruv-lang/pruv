// @source src/backend/codex-account-watcher.ts 114-163
async function otherGroupMembersAlive(): Promise<'yes' | 'no' | 'unknown'> {
  try {
    const { observePid, stdout } = await runDetachedPs();
    for (const line of stdout.split('\n')) {
      const trimmed = line.trim();
      if (!trimmed || /^pid/i.test(trimmed)) continue;
      const parts = trimmed.split(/\s+/);
      if (parts.length < 2) continue;
      const pid = Number(parts[0]);
      const pgid = Number(parts[1]);
      if (!Number.isFinite(pid) || !Number.isFinite(pgid)) return 'unknown';
      if (pgid === ownedPgid && pid !== process.pid && pid !== observePid) return 'yes';
    }
    return 'no';
  } catch {
    return 'unknown';
  }
}

function runDetachedPs(): Promise<{ observePid: number; stdout: string }> {
  return new Promise((resolve, reject) => {
    const child = spawn('ps', ['-eo', 'pid,pgid'], {
      detached: true,
      shell: false,
      stdio: ['ignore', 'pipe', 'ignore'],
    });
    let stdout = '';
    let settled = false;
    const finishUnknown = () => {
      if (settled) return;
      settled = true;
      reject(new Error('ps unknown'));
    };
    const timer = setTimeout(finishUnknown, PS_OBSERVE_MS);
    child.once('error', () => { clearTimeout(timer); finishUnknown(); });
    child.stdout?.setEncoding('utf8');
    child.stdout?.on('data', (chunk: string) => { stdout += chunk; });
    child.once('close', code => {
      clearTimeout(timer);
      if (settled) return;
      settled = true;
      const observePid = child.pid;
      if (observePid === undefined || code !== 0) {
        reject(new Error('ps unknown'));
        return;
      }
      resolve({ observePid, stdout });
    });
  });
}
