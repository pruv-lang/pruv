// @source src/backend/migrate/git-info.ts 1-71
// 작업 폴더의 Git 브랜치·저장소 판정(docs/notes/tool-migration-2026-11-03.md 8절 '찾기'). git 을 실행하지 않고 .git 의 작은 파일만 읽는다.
// 위로 거슬러 올라가지 않는다(그 폴더 바로 아래 .git 만 본다). 어느 단계든 실패하면 그 칸을 빼고 던지지 않는다.
import { lstat, readFile } from 'node:fs/promises';
import { basename, dirname, join, resolve } from 'node:path';
import type { WorkScanRepo } from '../../shared/requests/migrate';

/** 읽는 작은 파일의 크기 상한 */
const SMALL_FILE_MAX = 4096;
/** 이 길이 이상의 16진 글이면 커밋 번호(떨어진 HEAD) */
const COMMIT_MIN = 40;
const COMMIT_SHORT = 7;

export interface GitInfo { branch?: string; repo?: WorkScanRepo }

/** 보통 파일이고 4KB 이하일 때만 첫 줄을 돌려준다. 아니면 undefined */
async function firstLine(path: string): Promise<string | undefined> {
  try {
    const info = await lstat(path);
    if (!info.isFile() || info.size > SMALL_FILE_MAX) return undefined;
    return (await readFile(path, 'utf8')).split(/\r?\n/, 1)[0].trim();
  } catch { return undefined; }
}

/** .git 이 파일이면 `gitdir: <경로>` 가 가리키는 폴더(상대 경로는 folder 기준) */
async function linkedGitDir(folder: string, dotGit: string): Promise<string | undefined> {
  const line = await firstLine(dotGit);
  const match = line === undefined ? null : /^gitdir:\s*(.+)$/.exec(line);
  return match ? resolve(folder, match[1].trim()) : undefined;
}

/** gitdir/HEAD 에서 브랜치 이름 또는 떨어진 HEAD 의 앞 7자리 */
async function branchOf(gitdir: string): Promise<string | undefined> {
  const head = await firstLine(join(gitdir, 'HEAD'));
  if (!head) return undefined;
  if (head.startsWith('ref:')) {
    const ref = head.slice('ref:'.length).trim();
    const name = ref.startsWith('refs/heads/') ? ref.slice('refs/heads/'.length) : ref;
    return name || undefined;
  }
  return head.length >= COMMIT_MIN && /^[0-9a-f]+$/i.test(head) ? head.slice(0, COMMIT_SHORT) : undefined;
}

/** 저장소 묶음 키·뿌리 폴더·이름. common 은 공통 git 폴더. 키만 win32 에서 소문자(`C:\Repo` 와 `c:/repo` 가 갈리지 않게), 뿌리·이름은 원문 */
function repoOf(common: string): WorkScanRepo {
  const path = resolve(common);
  const root = basename(path) === '.git' ? dirname(path) : path;
  return { key: process.platform === 'win32' ? path.toLowerCase() : path, root, name: basename(root).replace(/\.git$/, '') };
}

/** 폴더 바로 아래 .git 으로 브랜치와 저장소를 알아낸다. 작업트리면 공통 폴더로 같은 저장소에 묶는다. */
export async function readGitInfo(folder: string): Promise<GitInfo> {
  try {
    const dotGit = join(folder, '.git');
    const info = await lstat(dotGit).catch(() => undefined);
    if (!info) return {};
    let gitdir: string;
    let common: string;
    if (info.isDirectory()) {
      gitdir = dotGit;
      common = dotGit;
    } else if (info.isFile()) {
      const linked = await linkedGitDir(folder, dotGit);
      if (!linked) return {};
      gitdir = linked;
      const commondir = await firstLine(join(gitdir, 'commondir'));
      common = commondir ? resolve(gitdir, commondir) : gitdir;
    } else return {};
    const branch = await branchOf(gitdir);
    return { ...(branch ? { branch } : {}), repo: repoOf(common) };
  } catch { return {}; }
}
