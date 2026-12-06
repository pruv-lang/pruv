// @source src/server/data-life.ts 10-12, 123-148, 169-198
const MAX_SOCK_PATH = process.platform === 'darwin' ? 104 : 108;
const MAX_LINE = 128 * 1024;
const ALLOWED = new Set(['status', 'shutdown', 'pair', 'password-create', 'devices', 'device-rename', 'device-permission', 'device-revoke', 'address-list', 'address-add', 'address-remove', 'address-via', 'backup', 'restore', 'job-status', 'terminal-forget', 'maintenance-start', 'maintenance-status', 'maintenance-cancel', 'update-restart']);

function managePaths(directory: string): { dir: string; socket: string } {
  const dir = join(directory, MANAGE_DIR);
  const socket = join(dir, MANAGE_SOCK);
  if (Buffer.byteLength(socket) > MAX_SOCK_PATH) {
    throw new Error(`관리 소켓 경로가 너무 길어(${Buffer.byteLength(socket)} > ${MAX_SOCK_PATH}).`);
  }
  return { dir, socket };
}

function assertManageDirectory(dir: string): void {
  const dirStat = lstatSync(dir);
  if (dirStat.isSymbolicLink() || !dirStat.isDirectory()) throw new Error('관리 폴더가 올바르지 않아.');
  if ((dirStat.mode & 0o777) !== 0o700) throw new Error('관리 폴더 권한이 0700이 아니야.');
  const expectedUid = process.getuid?.();
  if (expectedUid !== undefined && dirStat.uid !== expectedUid) throw new Error('관리 폴더 소유자가 현재 사용자와 달라.');
}

function assertSocketFile(path: string): void {
  const stat = lstatSync(path);
  if (stat.isSymbolicLink()) throw new Error('관리 소켓 경로에 심볼릭 링크가 있어.');
  if ((stat.mode & constants.S_IFMT) !== constants.S_IFSOCK) throw new Error('관리 소켓 파일 종류가 맞지 않아.');
  if ((stat.mode & 0o777) !== 0o600) throw new Error('관리 소켓 권한이 0600이 아니야.');
  const expectedUid = process.getuid?.();
  if (expectedUid !== undefined && stat.uid !== expectedUid) throw new Error('관리 소켓 소유자가 현재 사용자와 달라.');
}


function parseRequest(line: string, bootNonce: string): ManagementRequest {
  if (Buffer.byteLength(line, 'utf8') > MAX_LINE) throw new Error('요청 크기가 128KiB를 넘어.');
  let payload: { reason?: unknown; stopRunning?: unknown; id?: unknown; forget?: unknown; entryId?: unknown; action?: unknown; bootNonce?: unknown; path?: unknown; confirmed?: unknown; jobId?: unknown; deviceId?: unknown; name?: unknown; permission?: unknown; addresses?: unknown; via?: unknown };
  try {
    payload = JSON.parse(line) as typeof payload;
  } catch {
    throw new Error('요청 JSON 형식이 올바르지 않아.');
  }
  if (typeof payload.action !== 'string' || !ALLOWED.has(payload.action)) {
    throw new Error('허용되지 않은 관리 동작이야.');
  }
  if (payload.bootNonce !== bootNonce) throw new Error('server boot nonce가 맞지 않아.');
  return {
    action: payload.action,
    ...(typeof payload.path === 'string' ? { path: payload.path } : {}),
    ...(payload.confirmed === true ? { confirmed: true } : {}),
    ...(typeof payload.jobId === 'string' ? { jobId: payload.jobId } : {}),
    ...(typeof payload.deviceId === 'string' ? { deviceId: payload.deviceId } : {}),
    ...(typeof payload.name === 'string' ? { name: payload.name } : {}),
    ...(typeof payload.permission === 'string' ? { permission: payload.permission } : {}),
    ...(Array.isArray(payload.addresses) && payload.addresses.length <= 16 && payload.addresses.every(item => typeof item === 'string' && item.length <= 300) ? { addresses: payload.addresses as string[] } : {}),
    ...(typeof payload.via === 'string' ? { via: payload.via } : {}),
    ...(typeof payload.reason === 'string' ? { reason: payload.reason.slice(0, 200) } : {}),
    ...(payload.stopRunning === true ? { stopRunning: true } : {}),
    ...(typeof payload.id === 'string' ? { id: payload.id } : {}),
    ...(payload.forget === 'terminal-helper' || payload.forget === 'last-cleanup' ? { forget: payload.forget } : {}),
    ...(typeof payload.entryId === 'string' ? { entryId: payload.entryId } : {}),
  };
}

