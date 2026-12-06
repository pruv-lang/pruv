// Lair에 사용자가 등록한 스킬 폴더(프로젝트 realpath 기준 .claude/skills·.agents/skills, 전역은 Claude 홈들·$HOME/.agents/skills).
// docs/notes/mcp-skills-minimal-2026-10-10.md, 전역: docs/notes/skills-global-b762-2026-11-09.md
import { createHash, randomUUID } from 'node:crypto';
import { constants } from 'node:fs';
import { chmod, copyFile, lstat, mkdir, mkdtemp, readdir, readFile, realpath, rename, rm } from 'node:fs/promises';
import { homedir } from 'node:os';
import { basename, dirname, join, relative, resolve, sep } from 'node:path';
import type { LairCustomSkillCopy, LairCustomSkillRecord, LairCustomSkillSummary } from '../shared/contracts';
import { wire, WireError } from '../shared/i18n/wire';
import { validAccountId } from './accounts';
import { hasLinkPiece, pathPieces, samePath, withinPath } from './path-compare';
import { CUSTOM_SKILL_ID } from './input-limits';
import { claudeConfigDir } from './claude-config-dir';

const MAX_REGISTRATIONS_PER_PROJECT = 64;
const MAX_REGISTRATIONS_GLOBAL = 64;
const MAX_REGISTRATIONS_TOTAL = 64 * 32;
/** 스킬 폴더 이름(등록이 받는 이름). 스킬 꾸러미 스키마(transfer/schema.ts)와 스킬 보내기도 이 정의를 쓴다. */
export const SKILL_FOLDER_NAME = /^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$/;

export type CustomSkillEngine = 'claude' | 'codex';

export type OwnedCopyState = 'ok' | 'missing' | 'modified' | 'outside' | 'link' | 'path-mismatch';

export interface SkillFrontmatter {
  displayName: string;
  claudeKey: string;
}

/** 사본 메타 한 칸을 읽는다. 모양이 틀리면 undefined. */
function readCopy(slot: unknown): LairCustomSkillCopy | undefined {
  if (!slot || typeof slot !== 'object') return undefined;
  const { destPath, contentHash, directoryDev, directoryIno } = slot as Record<string, unknown>;
  if (typeof destPath !== 'string' || destPath.length < 1 || destPath.length > 4096) return undefined;
  if (typeof contentHash !== 'string' || !/^[a-f0-9]{64}$/i.test(contentHash)) return undefined;
  return { destPath, contentHash,
    ...(typeof directoryDev === 'number' && Number.isSafeInteger(directoryDev) ? { directoryDev } : {}),
    ...(typeof directoryIno === 'number' && Number.isSafeInteger(directoryIno) ? { directoryIno } : {}),
  };
}

/** 전역 기록인가(scope 칸이 없는 옛 기록은 프로젝트). */
export function isGlobalSkill(record: Pick<LairCustomSkillRecord, 'scope'>): boolean { return record.scope === 'global'; }

export function readLairCustomSkills(value: unknown): LairCustomSkillRecord[] {
  if (!Array.isArray(value)) return [];
  const out: LairCustomSkillRecord[] = [];
  for (const item of value) {
    if (!item || typeof item !== 'object') continue;
    const row = item as Record<string, unknown>;
    if (typeof row.id !== 'string' || !CUSTOM_SKILL_ID.test(row.id)) continue;
    const global = row.scope === 'global';
    if (!global && (typeof row.projectId !== 'string' || row.projectId.length < 1 || row.projectId.length > 64)) continue;
    if (typeof row.folderName !== 'string' || !SKILL_FOLDER_NAME.test(row.folderName)) continue;
    if (typeof row.displayName !== 'string' || row.displayName.length < 1 || row.displayName.length > 200) continue;
    if (row.enabled !== undefined && row.enabled !== true && row.enabled !== false) continue;
    if (typeof row.registeredAt !== 'string') continue;
    const engines: LairCustomSkillRecord['engines'] = {};
    for (const eng of ['claude', 'codex'] as const) {
      const copy = readCopy(row.engines && typeof row.engines === 'object' ? (row.engines as Record<string, unknown>)[eng] : undefined);
      if (copy) engines[eng] = copy;
    }
    if (!engines.claude && !engines.codex) continue;
    const accountCopies: Record<string, LairCustomSkillCopy> = {};
    if (global && engines.claude && row.claudeAccountCopies && typeof row.claudeAccountCopies === 'object') {
      for (const [accountId, slot] of Object.entries(row.claudeAccountCopies as Record<string, unknown>).slice(0, 64)) {
        const copy = validAccountId(accountId) ? readCopy(slot) : undefined;
        if (copy) accountCopies[accountId] = copy;
      }
    }
    const claudeSkillKey = row.claudeSkillKey;
    const codexSkillPath = row.codexSkillPath;
    out.push({
      id: row.id, ...(global ? { scope: 'global' as const } : { projectId: row.projectId as string }), folderName: row.folderName, displayName: row.displayName,
      enabled: row.enabled !== false, registeredAt: row.registeredAt, engines,
      ...(Object.keys(accountCopies).length ? { claudeAccountCopies: accountCopies } : {}),
      ...(typeof claudeSkillKey === 'string' && claudeSkillKey.length >= 1 && claudeSkillKey.length <= 200 ? { claudeSkillKey } : {}),
      ...(typeof codexSkillPath === 'string' && codexSkillPath.length >= 1 && codexSkillPath.length <= 4096 ? { codexSkillPath } : {}),
    });
  }
  return out;
}

export function assertCustomSkillMetadataLimit(records: readonly LairCustomSkillRecord[]): void {
  if (records.length > MAX_REGISTRATIONS_TOTAL) {
    throw new WireError(wire('wireRequests.customSkills.tooMany', { perProject: MAX_REGISTRATIONS_PER_PROJECT, total: MAX_REGISTRATIONS_TOTAL }),
      `등록한 스킬이 너무 많아. 프로젝트마다 ${MAX_REGISTRATIONS_PER_PROJECT}개까지, 전체 ${MAX_REGISTRATIONS_TOTAL}개까지 등록할 수 있어.`);
  }
}

function parseFrontmatter(skillMd: string, fallbackFolder: string): SkillFrontmatter {
  const head = skillMd.replace(/^﻿/, '').split(/\r?\n/).slice(0, 80).join('\n');
  if (!head.startsWith('---')) return { displayName: fallbackFolder.slice(0, 200), claudeKey: fallbackFolder };
  const end = head.indexOf('\n---', 3);
  const block = end >= 0 ? head.slice(3, end) : head.slice(3);
  let displayName = fallbackFolder;
  let claudeKey = fallbackFolder;
  for (const line of block.split(/\r?\n/)) {
    const nameMatch = /^name:\s*(.*?)\s*$/.exec(line);
    if (nameMatch) {
      const raw = nameMatch[1].trim().replace(/\s+#.*$/, '').replace(/^(['"])(.*)\1$/, '$2').trim();
      if (raw) { displayName = raw.slice(0, 200); claudeKey = raw; }
      continue;
    }

  }
  return { displayName: displayName.slice(0, 200), claudeKey: claudeKey.slice(0, 200) };
}

async function listFilesRecursive(root: string): Promise<Array<{ rel: string; size: number; mode: number }>> {
  const out: Array<{ rel: string; size: number; mode: number }> = [];
  async function walk(dir: string): Promise<void> {
    const entries = await readdir(dir, { withFileTypes: true });
    for (const entry of entries.sort((a, b) => a.name.localeCompare(b.name))) {
      const abs = join(dir, entry.name);
      if (entry.isSymbolicLink()) throw new WireError(wire('wireRequests.customSkills.symlinkInFolder'), '스킬 폴더에 심볼릭 링크가 있어 등록할 수 없어.');
      if (entry.isDirectory()) await walk(abs);
      else if (entry.isFile()) {
        const info = await lstat(abs);
        out.push({ rel: relative(root, abs).split(sep).join('/'), size: info.size, mode: info.mode });
      } else throw new WireError(wire('wireRequests.customSkills.nonRegularEntry'), '스킬 폴더에 일반 파일이 아닌 항목이 있어 등록할 수 없어.');
    }
  }
  await walk(root);
  return out;
}

async function directoryEntries(root: string): Promise<Array<{ rel: string; mode: number }>> {
  const out: Array<{ rel: string; mode: number }> = [];
  async function walk(dir: string): Promise<void> {
    const entries = await readdir(dir, { withFileTypes: true });
    for (const entry of entries.sort((a, b) => a.name.localeCompare(b.name))) {
      const abs = join(dir, entry.name);
      if (entry.isSymbolicLink()) throw new WireError(wire('wireRequests.customSkills.linkInFolder'), '스킬 폴더에 링크가 있어 등록할 수 없어.');
      if (entry.isDirectory()) { const info = await lstat(abs); out.push({ rel: relative(root, abs).split(sep).join('/'), mode: info.mode & 0o777 }); await walk(abs); }
    }
  }
  await walk(root);
  return out;
}

async function preserveDirectories(source: string, target: string): Promise<void> {
  const dirs = await directoryEntries(source);
  for (const dir of dirs) await mkdir(join(target, dir.rel), { recursive: true, mode: 0o700 });
  for (const dir of [...dirs].reverse()) await chmod(join(target, dir.rel), dir.mode);
}

async function contentHash(root: string, files: Array<{ rel: string; size: number }>): Promise<string> {
  const hash = createHash('sha256');
  for (const dir of await directoryEntries(root)) hash.update('dir\0').update(dir.rel).update('\0').update(String(dir.mode)).update('\0');
  for (const file of files) {
    hash.update(file.rel).update('\0').update(String(file.size)).update('\0');
    const abs = join(root, file.rel);
    const info = await lstat(abs);
    if (!info.isFile() || info.size !== file.size) throw new WireError(wire('wireRequests.customSkills.changedRetry'), '스킬 폴더가 등록 도중 바뀌었어. 다시 시도해 줘.');
    hash.update(String(info.mode & 0o777)).update('\0');
    const data = await readFile(abs);
    hash.update(data);
  }
  return hash.digest('hex');
}

async function copyTreeToStaging(sourceRoot: string, stagingRoot: string, files: Array<{ rel: string; size: number; mode: number }>): Promise<void> {
  await mkdir(stagingRoot, { recursive: true, mode: 0o700 });
  for (const file of files) {
    const from = join(sourceRoot, file.rel);
    const to = join(stagingRoot, file.rel);
    if (await hasLinkPiece(from, sourceRoot)) throw new WireError(wire('wireRequests.customSkills.linkInFolder'), '스킬 폴더에 링크가 있어 등록할 수 없어.');
    const info = await lstat(from);
    if (!info.isFile() || info.size !== file.size) throw new WireError(wire('wireRequests.customSkills.changedDuring'), '스킬 폴더가 등록 도중 바뀌었어.');
    await mkdir(dirname(to), { recursive: true, mode: 0o700 });
    await copyFile(from, to);
    await chmodPreserve(to, file.mode);
  }
  await preserveDirectories(sourceRoot, stagingRoot);
}

async function chmodPreserve(path: string, mode: number): Promise<void> {
  await chmod(path, mode & 0o777);
}

type CopySlot = LairCustomSkillCopy;

async function removeClaimedCopy(dest: string, boundary: string, identity: { dev: number; ino: number }, staging: string): Promise<void> {
  if (await hasLinkPiece(dest, boundary)) throw new WireError(wire('wireRequests.customSkills.copyPathChanged'), '사본 경로가 바뀌어 자동 회수하지 않았어.');
  const current = await lstat(dest).catch(() => null);
  if (!current) return;
  if (!current.isDirectory() || current.dev !== identity.dev || current.ino !== identity.ino) throw new WireError(wire('wireRequests.customSkills.copyOwnerChanged'), '사본 소유가 바뀌어 자동 회수하지 않았어.');
  const sourceFiles = await listFilesRecursive(staging);
  const allowed = new Set(sourceFiles.map(item => item.rel));
  const actual = await listFilesRecursive(dest);
  for (const item of actual) {
    if (!allowed.has(item.rel)) throw new WireError(wire('wireRequests.customSkills.copyHasNewFile'), '사본에 새 파일이 있어 자동 회수하지 않았어.');
    const expected = await readFile(join(staging, item.rel));
    const content = await readFile(join(dest, item.rel));
    if (content.length > expected.length || !content.equals(expected.subarray(0, content.length))) throw new WireError(wire('wireRequests.customSkills.copyModified'), '사본이 수정되어 자동 회수하지 않았어.');
  }
  const again = await lstat(dest);
  if (again.dev !== identity.dev || again.ino !== identity.ino || await hasLinkPiece(dest, boundary)) throw new WireError(wire('wireRequests.customSkills.copyPathChanged'), '사본 경로가 바뀌어 자동 회수하지 않았어.');
  await rm(dest, { recursive: true });
}

async function hasExistingLinkPiece(path: string, boundary: string): Promise<boolean> {
  for (const piece of pathPieces(path, boundary)) {
    try { if ((await lstat(piece)).isSymbolicLink()) return true; }
    catch (error) { if ((error as NodeJS.ErrnoException).code === 'ENOENT') return false; throw error; }
  }
  return false;
}

async function publishStaging(stagingRoot: string, destRoot: string, boundary: string): Promise<{ dev: number; ino: number }> {
  const parent = dirname(destRoot);
  if (await hasExistingLinkPiece(parent, boundary)) throw new WireError(wire('wireRequests.customSkills.linkAtDest'), '대상 위치에 링크가 있어 등록할 수 없어.');
  await mkdir(parent, { recursive: true, mode: 0o700 });
  if (await hasExistingLinkPiece(parent, boundary)) throw new WireError(wire('wireRequests.customSkills.linkAtDest'), '대상 위치에 링크가 있어 등록할 수 없어.');
  // 목적 폴더를 배타적으로 만든 경우에만 회수 권한이 생긴다. 기존 폴더에는 손대지 않는다.
  try { await mkdir(destRoot, { mode: 0o700 }); }
  catch (error) { if ((error as NodeJS.ErrnoException).code === 'EEXIST') throw new WireError(wire('wireRequests.customSkills.folderExistsAtDest'), '같은 위치에 폴더가 이미 있어. 덮어쓰지 않았어.'); throw error; }
  const identity = await lstat(destRoot);
  try {
    const files = await listFilesRecursive(stagingRoot);
    // 본문은 마지막에 공개해 미완성 사본이 스킬로 발견되지 않게 한다.
    files.sort((a, b) => Number(a.rel === 'SKILL.md') - Number(b.rel === 'SKILL.md'));
    for (const file of files) {
      const to = join(destRoot, file.rel);
      await mkdir(dirname(to), { recursive: true, mode: 0o700 });
      if (await hasExistingLinkPiece(to, boundary)) throw new WireError(wire('wireRequests.customSkills.linkAppeared'), '대상 경로에 링크가 생겨 등록을 멈췄어.');
      await copyFile(join(stagingRoot, file.rel), to, constants.COPYFILE_EXCL);
      await chmod(to, file.mode & 0o777);
    }
    await preserveDirectories(stagingRoot, destRoot);
    return { dev: identity.dev, ino: identity.ino };
  } catch (error) {
    await removeClaimedCopy(destRoot, boundary, identity, stagingRoot);
    throw error;
  }
}

/** 프로젝트 안에서 그 엔진의 스킬 폴더들이 놓이는 자리. */
export function projectSkillsDir(engine: CustomSkillEngine, projectRoot: string): string {
  return join(projectRoot, engine === 'claude' ? '.claude' : '.agents', 'skills');
}

function destForEngine(engine: CustomSkillEngine, projectRoot: string, folderName: string): string {
  return join(projectSkillsDir(engine, projectRoot), folderName);
}

function withinProject(projectRoot: string, path: string): boolean {
  return withinPath(projectRoot, path, false) || samePath(projectRoot, path);
}

async function rejectSelfCopy(sourceReal: string, dests: string[]): Promise<void> {
  for (const dest of dests) {
    const destReal = await realpath(dest).catch(() => dest);
    if (samePath(sourceReal, destReal) || withinPath(sourceReal, destReal, true) || withinPath(destReal, sourceReal, true)) {
      throw new WireError(wire('wireRequests.customSkills.overlap'), '등록 대상이 원본이거나 서로 겹쳐 등록할 수 없어.');
    }
  }
}

/** (includeGlobal 이면) 전역 기록 + (projectId 가 있으면) 그 프로젝트 기록. 메모리 필터만 쓴다. */
export function summarizeCustomSkills(records: readonly LairCustomSkillRecord[], projectId?: string, includeGlobal = true): LairCustomSkillSummary[] {
  return records.filter(item => isGlobalSkill(item) ? includeGlobal : projectId !== undefined && item.projectId === projectId).map(item => ({
    id: item.id,
    displayName: item.displayName,
    folderName: item.folderName,
    engines: (['claude', 'codex'] as const).filter(eng => Boolean(item.engines[eng])),
    enabled: item.enabled,
    scope: isGlobalSkill(item) ? 'global' as const : 'project' as const,
  }));
}

/** 사본 한 벌의 자리: dest 는 사본 폴더, boundary 는 그 아래 조각만 링크를 보는 믿은 홈(또는 프로젝트) 폴더. accountId 는 Claude 추가·연결 계정 사본일 때. */
interface PlannedCopy { engine: CustomSkillEngine; dest: string; boundary: string; accountId?: string }

export interface RegisterCustomSkillInput {
  /** 없으면 project. */
  scope?: 'global' | 'project';
  projectId?: string;
  projectPath?: string;
  sourceFolder: string;
  engines: CustomSkillEngine[];
  existing: readonly LairCustomSkillRecord[];
  stagingParent: string;
  /** 전역: Claude 추가·연결 계정의 번호와 홈. */
  claudeAccounts?: ReadonlyArray<{ id: string; home: string }>;
  /** 전역: 기본 Claude 홈·$HOME 을 바꿔 쓸 때만(시험). 없으면 엔진이 쓰는 것과 같은 해석. */
  claudeHome?: string;
  codexHome?: string;
}

/** 기본 Claude 홈. 엔진이 쓰는 해석(CLAUDE_CONFIG_DIR 환경, 없으면 ~/.claude)을 claude-config-dir.ts 한 곳에서 쓴다. */
const defaultClaudeHome = claudeConfigDir;

async function realFolder(path: string): Promise<string | null> {
  const real = await realpath(path).catch(() => null);
  if (!real) return null;
  return (await lstat(real).catch(() => null))?.isDirectory() ? real : null;
}

/** 파일시스템 오류가 '없음' 뜻인가(ENOENT·ENOTDIR). 그 밖의 오류(권한·입출력)는 일시 오류로 본다. */
function isMissing(error: unknown): boolean {
  const code = (error as NodeJS.ErrnoException | undefined)?.code;
  return code === 'ENOENT' || code === 'ENOTDIR';
}

/** realFolder 와 달리 오류를 삼키지 않는다: 폴더가 아니면 null, 읽기·경로 오류는 던진다(보충이 표시 없이 다음 실행에 다시 시도하게). missingOk 면 '없음'만 null. */
async function realFolderStrict(path: string, missingOk = false): Promise<string | null> {
  try {
    const real = await realpath(path);
    return (await lstat(real)).isDirectory() ? real : null;
  } catch (error) {
    if (missingOk && isMissing(error)) return null;
    throw error;
  }
}

/** 전역 사본 자리 전부: 기본 Claude 홈 + 홈이 있는 모든 Claude 계정 홈(같은 실제 폴더는 한 번)과 Codex $HOME/.agents/skills. */
async function planGlobalCopies(engines: readonly CustomSkillEngine[], folderName: string, input: Pick<RegisterCustomSkillInput, 'claudeAccounts' | 'claudeHome' | 'codexHome'>): Promise<PlannedCopy[]> {
  const planned: PlannedCopy[] = [];
  if (engines.includes('claude')) {
    const home = resolve(input.claudeHome ?? defaultClaudeHome());
    const root = await realFolder(home) ?? home;
    planned.push({ engine: 'claude', dest: join(root, 'skills', folderName), boundary: root });
    for (const account of input.claudeAccounts ?? []) {
      const accountRoot = await realFolder(account.home);
      if (!accountRoot || planned.some(item => item.engine === 'claude' && samePath(item.boundary, accountRoot))) continue;
      planned.push({ engine: 'claude', dest: join(accountRoot, 'skills', folderName), boundary: accountRoot, accountId: account.id });
    }
  }
  if (engines.includes('codex')) {
    const home = resolve(input.codexHome ?? homedir());
    const root = await realFolder(home) ?? home;
    planned.push({ engine: 'codex', dest: join(root, '.agents', 'skills', folderName), boundary: root });
  }
  return planned;
}

export interface RegisterCustomSkillResult {
  record: LairCustomSkillRecord;
  rollback: () => Promise<void>;
}

export async function registerCustomSkill(input: RegisterCustomSkillInput): Promise<RegisterCustomSkillResult> {
  const engines = [...new Set(input.engines.filter((e): e is CustomSkillEngine => e === 'claude' || e === 'codex'))];
  if (!engines.length) throw new WireError(wire('wireRequests.customSkills.pickEngine'), '대상 형식을 하나 이상 골라 줘.');
  assertCustomSkillMetadataLimit(input.existing);
  const global = input.scope === 'global';
  let projectRoot = '';
  if (!global) {
    projectRoot = await realpath(input.projectPath ?? '').catch(() => { throw new WireError(wire('wireRequests.customSkills.projectFolderNotFound'), '프로젝트 폴더를 찾을 수 없어.'); });
    const projectInfo = await lstat(projectRoot);
    if (!projectInfo.isDirectory()) throw new WireError(wire('wireRequests.customSkills.projectFolderNotFound'), '프로젝트 폴더를 찾을 수 없어.');
    if (await hasLinkPiece(projectRoot)) throw new WireError(wire('wireRequests.customSkills.linkInProjectPath'), '프로젝트 경로에 링크가 있어 스킬을 등록할 수 없어.');
  }
  if (await hasLinkPiece(resolve(input.sourceFolder)))throw new WireError(wire('wireRequests.customSkills.linkInSourcePath'), '스킬 폴더 경로에 링크가 있어 등록할 수 없어.');
  const sourceReal = await realpath(input.sourceFolder).catch(() => { throw new WireError(wire('wireRequests.customSkills.sourceNotFound'), '스킬 폴더를 찾을 수 없어.'); });
  const sourceInfo = await lstat(sourceReal);
  if (!sourceInfo.isDirectory()) throw new WireError(wire('wireRequests.customSkills.notFolder'), '스킬 폴더가 아니야.');
  if (await hasLinkPiece(sourceReal)) throw new WireError(wire('wireRequests.customSkills.linkInSourcePath'), '스킬 폴더 경로에 링크가 있어 등록할 수 없어.');
  const skillMd = join(sourceReal, 'SKILL.md');
  const skillMdInfo = await lstat(skillMd).catch(() => null);
  if (!skillMdInfo?.isFile()) throw new WireError(wire('wireRequests.customSkills.needSkillMd'), 'SKILL.md 가 있는 폴더를 골라 줘.');
  const folderName = basename(sourceReal);
  if (!SKILL_FOLDER_NAME.test(folderName)) throw new WireError(wire('wireRequests.customSkills.badFolderName'), '폴더 이름에 쓸 수 없는 글자가 있어.');
  if (global ? input.existing.filter(isGlobalSkill).length >= MAX_REGISTRATIONS_GLOBAL : input.existing.filter(item => item.projectId === input.projectId).length >= MAX_REGISTRATIONS_PER_PROJECT) {
    throw global ? new WireError(wire('wireRequests.customSkills.globalLimit', { max: MAX_REGISTRATIONS_GLOBAL }), `전역으로 등록한 스킬은 ${MAX_REGISTRATIONS_GLOBAL}개까지야.`)
      : new WireError(wire('wireRequests.customSkills.perProjectLimit', { max: MAX_REGISTRATIONS_PER_PROJECT }), `프로젝트에 등록한 스킬은 ${MAX_REGISTRATIONS_PER_PROJECT}개까지야.`);
  }
  // 같은 범위의 같은 폴더 이름은 nameTaken, 전역과 프로젝트 사이의 같은 이름은 별도로 거절한다(Claude 는 개인 스킬이 프로젝트 스킬보다 앞선다).
  const sameName = input.existing.filter(item => item.folderName === folderName);
  if (sameName.some(item => global ? isGlobalSkill(item) : !isGlobalSkill(item) && item.projectId === input.projectId)) throw new WireError(wire('wireRequests.customSkills.nameTaken'), '같은 이름의 스킬 폴더가 이미 있어. 덮어쓰지 않았어.');
  if (sameName.some(item => global ? !isGlobalSkill(item) : isGlobalSkill(item))) throw new WireError(wire('wireRequests.customSkills.nameTakenOtherScope'), '전역 등록과 프로젝트 등록에 같은 이름의 스킬 폴더가 있으면 안 돼. 덮어쓰지 않았어.');
  const front = parseFrontmatter(await readFile(skillMd, 'utf8'), folderName);
  const files = await listFilesRecursive(sourceReal);
  const hash = await contentHash(sourceReal, files);
  const planned: PlannedCopy[] = global ? await planGlobalCopies(engines, folderName, input)
    : engines.map(engine => ({ engine, dest: destForEngine(engine, projectRoot, folderName), boundary: projectRoot }));
  await rejectSelfCopy(sourceReal, planned.map(item => item.dest));
  for (const item of planned) {
    try {
      const exists = await lstat(item.dest);
      if (exists.isDirectory() || exists.isFile()) throw new Error('already');
    } catch (error) {
      if ((error as NodeJS.ErrnoException)?.code !== 'ENOENT') {
        if ((error as Error).message === 'already') throw new WireError(wire('wireRequests.customSkills.engineFolderExists', { engine: item.engine === 'claude' ? 'Claude' : 'Codex' }), `${item.engine === 'claude' ? 'Claude' : 'Codex'} 위치에 같은 폴더가 이미 있어.`);
        throw error;
      }
    }
  }
  const published: Array<{ engine: CustomSkillEngine; dest: string; boundary: string; accountId?: string; slot: CopySlot }> = [];
  const rollback = async () => {
    // 전역은 홈이 여럿이라 한 사본을 못 지워도 멈추지 않고 남은 사본마다 끝까지 시도한 뒤 남긴 것을 모아 알린다.
    const kept: string[] = [];
    for (const item of [...published].reverse()) {
      try {
        if (await verifyOwnedCopy(item.slot, item.boundary, item.dest) === 'ok') await rm(item.dest, { recursive: true });
        else kept.push(item.dest);
      } catch { kept.push(item.dest); }
    }
    if (kept.length) throw new WireError(wire('wireRequests.customSkills.rollbackKept', { path: kept.join(', ') }), '등록을 마치지 못했고 변경된 사본은 보존했어. ' + kept.join(', '));
  };
  try {
    for (const item of planned) {
      const staging = await mkdtemp(join(input.stagingParent, 'lair-skill-'));
      try {
        await copyTreeToStaging(sourceReal, staging, files);
        const stagedHash = await contentHash(staging, files);
        if (stagedHash !== hash) throw new WireError(wire('wireRequests.customSkills.verifyFailed'), '등록 사본 검증에 실패했어. 다시 시도해 줘.');
        const identity = await publishStaging(staging, item.dest, item.boundary);
        published.push({ ...item, slot: { destPath: item.dest, contentHash: hash, directoryDev: identity.dev, directoryIno: identity.ino } });
        await rm(staging, { recursive: true });
      } catch (error) {
        await rm(staging, { recursive: true, force: true }).catch(() => undefined);
        throw error;
      }
    }
  } catch (error) {
    await rollback();
    throw error;
  }
  const codexSkillPath = planned.find(item => item.engine === 'codex') ? join(planned.find(item => item.engine === 'codex')!.dest, 'SKILL.md') : undefined;
  const record: LairCustomSkillRecord = {
    id: randomUUID(),
    ...(global ? { scope: 'global' as const } : input.projectId ? { projectId: input.projectId } : {}),
    folderName,
    displayName: front.displayName,
    claudeSkillKey: front.claudeKey,
    ...(codexSkillPath ? { codexSkillPath } : {}),
    enabled: true,
    registeredAt: new Date().toISOString(),
    engines: {},
  };
  for (const item of published) {
    if (item.accountId) (record.claudeAccountCopies ??= {})[item.accountId] = item.slot;
    else record.engines[item.engine] = item.slot;
  }
  return { record, rollback };
}

export async function verifyOwnedCopy(
  slot: CopySlot,
  projectRoot: string,
  expectedDest: string,
  /** 참이면 '없음'이 아닌 읽기 오류를 상태로 바꾸지 않고 던진다(보충용). 해제·등록은 거짓(기본)이라 못 읽은 사본은 수정된 것으로 보고 보존한다. */
  strict = false,
): Promise<OwnedCopyState> {
  const real = (path: string) => realpath(path).catch((error: unknown) => { if (strict && !isMissing(error)) throw error; return null; });
  const rootReal = await real(projectRoot);
  if (!rootReal) return 'outside';
  if (!samePath(expectedDest, slot.destPath) && resolve(expectedDest) !== resolve(slot.destPath)) return 'path-mismatch';
  if (!withinProject(rootReal, slot.destPath)) return 'outside';
  if (await hasExistingLinkPiece(slot.destPath, rootReal)) return 'link';
  const destReal = await real(slot.destPath);
  if (!destReal) return 'missing';
  if (!samePath(destReal, expectedDest)) return 'path-mismatch';
  const parent = dirname(destReal);
  if (await hasLinkPiece(parent, rootReal)) return 'link';
  try {
    const atPath = await lstat(slot.destPath);
    const atReal = await lstat(destReal);
    if (atPath.ino !== atReal.ino || atPath.dev !== atReal.dev || atPath.dev !== slot.directoryDev || atPath.ino !== slot.directoryIno) return 'modified';
    const files = await listFilesRecursive(destReal);
    const hash = await contentHash(destReal, files);
    return hash === slot.contentHash ? 'ok' : 'modified';
  } catch (error) {
    if (strict && !isMissing(error)) throw error;
    return 'modified';
  }
}

/** stageIn 은 해제 임시 폴더를 둘 같은 장치의 폴더(없으면 projectRoot). 전역 Codex 사본은 홈 바로 아래가 아니라 $HOME/.agents 를 쓴다. */
export async function stageOwnedCopy(slot: CopySlot, projectRoot: string, expectedDest: string, stagingParent: string, stageIn?: string): Promise<string | null> {
  const state = await verifyOwnedCopy(slot, projectRoot, expectedDest);
  if (state !== 'ok') return null;
  const staged = join(stageIn ?? projectRoot, `.lair-skill-unlink-${randomUUID()}`);
  const before = await lstat(slot.destPath);
  if (before.dev !== slot.directoryDev || before.ino !== slot.directoryIno || await hasLinkPiece(slot.destPath, projectRoot)) return null;
  await rename(slot.destPath, staged);
  const moved = await lstat(staged);
  if (moved.dev !== slot.directoryDev || moved.ino !== slot.directoryIno) { await rename(staged, slot.destPath); throw new WireError(wire('wireRequests.customSkills.unregisterPathChanged'), '사본 경로가 변경되어 해제를 멈췄어.'); }
  return staged;
}

export async function commitStagedRemovals(staged: ReadonlyArray<{ stagedPath: string; slot: CopySlot; projectRoot: string }>): Promise<boolean> {
  let preserved = false;
  for (const item of staged) {
    const slot = { ...item.slot, destPath: item.stagedPath };
    if (await verifyOwnedCopy(slot, item.projectRoot, item.stagedPath) !== 'ok') { preserved = true; continue; }
    try { await rm(item.stagedPath, { recursive: true }); } catch { preserved = true; }
  }
  return preserved;
}

export async function restoreStagedCopies(staged: ReadonlyArray<{ engine: CustomSkillEngine; stagedPath: string; destPath: string }>): Promise<void> {
  for (const item of staged) {
    if (await lstat(item.destPath).catch(() => null)) throw new WireError(wire('wireRequests.customSkills.restoreKept', { path: item.stagedPath }), '원래 위치에 새 폴더가 있어 복구 사본은 보존했어. ' + item.stagedPath);
    await rename(item.stagedPath, item.destPath);
  }
}

export function destForEnginePath(engine: CustomSkillEngine, projectPath: string, folderName: string): string {
  return destForEngine(engine, resolve(projectPath), folderName);
}

/** 전역 기록 해제 때 회수할 사본 한 벌. boundary 는 믿은 홈 폴더(실제 경로), stageIn 은 해제 임시 폴더를 둘 자리. */
export interface GlobalRemoval { engine: CustomSkillEngine; slot: CopySlot; expected: string; boundary: string; stageIn?: string }

/**
 * 전역 기록의 모든 사본(기본 Claude 홈·Claude 계정 홈들·Codex)을 회수 대상으로 푼다. 홈 폴더가 사라진 사본은 이미 없는 것으로 보고 뺀다.
 * accountHome 은 계정 번호의 홈 계산(accounts.ts accountHome 에 dataDir 를 묶은 것)이다.
 */
export async function planGlobalRemovals(record: LairCustomSkillRecord, accountHome: (id: string) => string, homes: { claudeHome?: string; codexHome?: string } = {}): Promise<GlobalRemoval[]> {
  const out: GlobalRemoval[] = [];
  if (record.engines.claude) {
    const root = await realFolder(resolve(homes.claudeHome ?? defaultClaudeHome()));
    if (root) out.push({ engine: 'claude', slot: record.engines.claude, expected: join(root, 'skills', record.folderName), boundary: root });
  }
  for (const [accountId, slot] of Object.entries(record.claudeAccountCopies ?? {})) {
    const root = await realFolder(accountHome(accountId));
    if (root) out.push({ engine: 'claude', slot, expected: join(root, 'skills', record.folderName), boundary: root });
  }
  if (record.engines.codex) {
    const root = await realFolder(resolve(homes.codexHome ?? homedir()));
    if (root) out.push({ engine: 'codex', slot: record.engines.codex, expected: join(root, '.agents', 'skills', record.folderName), boundary: root, stageIn: join(root, '.agents') });
  }
  return out;
}

/** 이 계정·기록 쌍을 이번 실행에서 끝냈는가(메모리). 성공하거나 의도해 건너뛴 쌍만 표시하고, 일시 실패는 표시하지 않아 다음 실행에 다시 시도한다. */
const handledAccountCopies = new Set<string>();

/** 실행 직전 확인(메모리만): 이 Claude 계정 홈에 사본 메타가 아직 없고 처리한 적도 없는 전역 기록. 없으면 빈 배열이라 디스크를 건드리지 않는다. */
export function pendingGlobalAccountCopies(records: readonly LairCustomSkillRecord[], accountId: string): LairCustomSkillRecord[] {
  return records.filter(item => isGlobalSkill(item) && item.engines.claude && !item.claudeAccountCopies?.[accountId] && !handledAccountCopies.has(`${item.id}|${accountId}`));
}

export function markGlobalAccountCopyHandled(recordId: string, accountId: string): void { handledAccountCopies.add(`${recordId}|${accountId}`); }

/**
 * 나중에 생긴 Claude 계정 홈에 전역 사본을 만든다. 내용 해시가 그대로인 기존 사본(기본 홈 먼저, 그다음 다른 계정 홈)에서만 복사하고,
 * 같은 이름 폴더가 이미 있거나 믿을 원본이 없을 때만(의도한 건너뛰기) null 이다. 파일시스템 오류(계정 홈을 못 읽음·원본을 못 읽음·복사 중 바뀜)는 던져
 * 부른 쪽이 완료 표시 없이 다음 실행에 다시 시도하게 한다(부른 쪽은 실행을 막지 않고 삼킨다).
 */
export async function copyGlobalSkillToAccount(record: LairCustomSkillRecord, accountHomePath: string, stagingParent: string): Promise<CopySlot | null> {
  const accountRoot = await realFolderStrict(accountHomePath);
  if (!accountRoot) return null;
  const dest = join(accountRoot, 'skills', record.folderName);
  const taken = await lstat(dest).then(() => true, (error: unknown) => { if (isMissing(error)) return false; throw error; });
  if (taken) return null;
  const candidates = [record.engines.claude, ...Object.values(record.claudeAccountCopies ?? {})].filter((slot): slot is CopySlot => Boolean(slot));
  for (const slot of candidates) {
    const root = await realFolderStrict(dirname(dirname(slot.destPath)), true);
    if (!root || await verifyOwnedCopy(slot, root, slot.destPath, true) !== 'ok') continue;
    const sourceReal = await realpath(slot.destPath);
    const files = await listFilesRecursive(sourceReal);
    const staging = await mkdtemp(join(stagingParent, 'lair-skill-'));
    try {
      await copyTreeToStaging(sourceReal, staging, files);
      if (await contentHash(staging, files) !== slot.contentHash) throw new Error('source changed while copying');
      const identity = await publishStaging(staging, dest, accountRoot);
      return { destPath: dest, contentHash: slot.contentHash, directoryDev: identity.dev, directoryIno: identity.ino };
    } finally {
      await rm(staging, { recursive: true, force: true }).catch(() => undefined);
    }
  }
  return null;
}

/** 복사한 사본을 되돌린다(메타 저장이 실패했을 때). 소유가 그대로일 때만 지운다. */
export async function removeGlobalAccountCopy(slot: CopySlot, accountHomePath: string): Promise<void> {
  const root = await realFolder(accountHomePath);
  if (root && await verifyOwnedCopy(slot, root, slot.destPath) === 'ok') await rm(slot.destPath, { recursive: true });
}

/** 사본 폴더의 SKILL.md 가 지금 쓰는 Claude 이름(비동기). 읽을 수 없거나 믿을 수 없는 파일이면 undefined. */
async function readCopyClaudeName(copyPath: string, root: string, folderName: string): Promise<string | undefined> {
  const path = join(copyPath, 'SKILL.md');
  try {
    const info = await lstat(path);
    const real = await realpath(path);
    if (info.isFile() && info.size <= 1024 * 1024 && samePath(real, path) && withinPath(root, real, false)) return parseFrontmatter(await readFile(path, 'utf8'), folderName).claudeKey || undefined;
  } catch { /* 사본을 읽을 수 없으면 기존에 저장한 키를 유지한다. */ }
  return undefined;
}

/**
 * 꺼진 Claude 사본(기본 홈 사본과 전역의 계정 사본)이 지금 쓰는 이름을 사본 경로별로 읽는다. 실행 직전 비동기 단계(prepareRun)에서 한 번 읽어
 * 메모리에 두고, 실행 인자를 만드는 동기 경로(customSkillDisableKeys)는 그 값만 쓴다. 사용자가 사본의 name 을 고친 뒤에도 끔이 먹게 한다.
 */
export async function readClaudeCurrentNames(records: readonly LairCustomSkillRecord[], projectPaths: ReadonlyMap<string, string>, scope?: ClaudeNameScope): Promise<Map<string, string>> {
  const out = new Map<string, string>();
  for (const target of claudeNameTargets(records, projectPaths, scope)) {
    const key = await readCopyClaudeName(target.destPath, target.root, target.folderName);
    if (key) out.set(target.destPath, key);
  }
  return out;
}

/** 이름을 읽을 범위. 없으면 전부(옛 동작). 있으면 전역 기록의 기본 홈 사본 + accountId 계정의 사본 + runDir 이 속한 프로젝트 기록만이다. */
export interface ClaudeNameScope { runDir?: string; accountId?: string }

/** 이름을 읽을 사본 자리(메모리 계산만). 꺼진 Claude 기록의 사본 가운데 범위에 드는 것. */
export function claudeNameTargets(records: readonly LairCustomSkillRecord[], projectPaths: ReadonlyMap<string, string>, scope?: ClaudeNameScope): Array<{ destPath: string; root: string; folderName: string }> {
  const out: Array<{ destPath: string; root: string; folderName: string }> = [];
  const runReal = scope?.runDir === undefined ? undefined : resolve(scope.runDir);
  for (const record of records) {
    if (record.enabled || !record.engines.claude) continue;
    const global = isGlobalSkill(record);
    const projectPath = global ? undefined : projectPaths.get(record.projectId ?? '');
    if (!global && !projectPath) continue;
    if (!global && scope) {
      const root = resolve(projectPath!);
      if (runReal === undefined || (!withinPath(root, runReal, true) && !samePath(root, runReal))) continue;
    }
    const accountCopy = global && scope?.accountId && validAccountId(scope.accountId) ? record.claudeAccountCopies?.[scope.accountId] : undefined;
    const slots = global ? [record.engines.claude, ...(scope ? (accountCopy ? [accountCopy] : []) : Object.values(record.claudeAccountCopies ?? {}))] : [record.engines.claude];
    for (const slot of slots) out.push({ destPath: slot.destPath, root: global ? dirname(dirname(slot.destPath)) : resolve(projectPath!), folderName: record.folderName });
  }
  return out;
}

export interface DisableKeyOptions {
  /** 필요한 엔진 하나만 계산한다. 없으면 둘 다. */
  engine?: CustomSkillEngine;
  /** readClaudeCurrentNames 로 미리 읽어 둔 사본별 현재 이름. 없으면 등록 때 저장한 키만 쓴다. */
  names?: ReadonlyMap<string, string>;
  /** 이 Claude 실행의 설정 홈(추가 계정이면 계정 홈). 그 계정 사본의 현재 이름도 끔 키에 넣는다. */
  claudeHome?: string;
}

/** 파일은 읽지 않는다(메모리 기록과 미리 읽어 둔 이름만 쓴다). */
export function customSkillDisableKeys(
  records: readonly LairCustomSkillRecord[],
  projectPaths: ReadonlyMap<string, string>,
  runProjectPath: string | undefined,
  options: DisableKeyOptions = {},
): { claude: string[]; codex: string[] } {
  const claude: string[] = [];
  const codex: string[] = [];
  const runReal = resolve(runProjectPath ?? '');
  const accountId = options.claudeHome ? basename(options.claudeHome) : undefined;
  for (const record of records) {
    if (record.enabled) continue;
    // 전역 기록의 끔은 실행 폴더와 상관없이 모든 실행에 붙인다.
    const global = isGlobalSkill(record);
    if (!global) {
      const projectPath = runProjectPath === undefined ? undefined : projectPaths.get(record.projectId ?? '');
      if (!projectPath) continue;
      const root = resolve(projectPath);
      if (!withinPath(root, runReal, true) && !samePath(root, runReal)) continue;
    }
    if (record.engines.claude && options.engine !== 'codex') {
      if (record.claudeSkillKey) claude.push(record.claudeSkillKey);
      // 사본을 사용자가 고친 뒤에도 현재 이름에 사용 끄기를 적용한다(기본 홈 사본과 이 실행 계정의 사본). 등록 당시 키도 보존한다.
      const accountCopy = global && accountId && validAccountId(accountId) ? record.claudeAccountCopies?.[accountId] : undefined;
      for (const slot of [record.engines.claude, ...(accountCopy ? [accountCopy] : [])]) {
        const key = options.names?.get(slot.destPath);
        if (key && !claude.includes(key)) claude.push(key);
      }
    }
    if (record.codexSkillPath && record.engines.codex && options.engine !== 'claude') codex.push(record.codexSkillPath);
  }
  return { claude, codex };
}
