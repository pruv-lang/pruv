// @source src/desktop/remote-routes/cloudflared-bin.ts 18-26
export function cloudflareDirOf(dataDirectory: string): string { return join(dataDirectory, 'remote', 'cloudflare'); }
/** cloudflared 자식의 HOME·USERPROFILE */
export function cloudflareHomeOf(dataDirectory: string): string { return join(cloudflareDirOf(dataDirectory), 'home'); }

function toolsDirOf(dataDirectory: string): string { return join(dataDirectory, 'tools'); }

export function appBinaryPath(dataDirectory: string, platform: string = process.platform): string {
  return join(toolsDirOf(dataDirectory), platform === 'win32' ? 'cloudflared.exe' : 'cloudflared');
}

// @source src/desktop/remote-routes/cloudflared-bin.ts 39
const OUTPUT_CAP = 64 * 1024;

// @source src/desktop/remote-routes/cloudflared-bin.ts 87-88
    child.stdout?.on('data', (chunk: Buffer) => { stdout = (stdout + String(chunk)).slice(-OUTPUT_CAP); });
    child.stderr?.on('data', (chunk: Buffer) => { stderr = (stderr + String(chunk)).slice(-OUTPUT_CAP); });

// @source src/desktop/remote-routes/cloudflared-bin.ts 106-117
function systemCandidates(): string[] {
  const names = process.platform === 'win32' ? ['cloudflared.exe'] : ['cloudflared'];
  const dirs = (process.env.PATH ?? process.env.Path ?? '').split(delimiter).filter(Boolean);
  const out: string[] = [];
  for (const dir of dirs) for (const name of names) out.push(join(dir, name));
  if (process.platform === 'win32') {
    for (const base of [process.env.ProgramFiles, process.env['ProgramFiles(x86)']]) if (base) out.push(join(base, 'cloudflared', 'cloudflared.exe'));
  } else {
    for (const dir of ['/opt/homebrew/bin', '/usr/local/bin', '/usr/bin']) out.push(join(dir, 'cloudflared'));
  }
  return [...new Set(out)];
}

// @source src/desktop/remote-routes/cloudflared-bin.ts 123-135
export async function findCloudflared(options: { dataDirectory: string; env: Record<string, string>; signal?: AbortSignal }): Promise<CloudflaredBinary | null> {
  const candidates: Array<{ path: string; source: 'app' | 'system' }> = [
    { path: appBinaryPath(options.dataDirectory), source: 'app' },
    ...systemCandidates().map(path => ({ path, source: 'system' as const })),
  ];
  for (const candidate of candidates) {
    if (options.signal?.aborted) return null;
    if (!(await isRegularFile(candidate.path))) continue;
    const version = await readCloudflaredVersion(candidate.path, options.env, options.signal);
    if (version && versionAtLeast(version, CLOUDFLARED_MIN_VERSION)) return { path: candidate.path, source: candidate.source, version };
  }
  return null;
}
