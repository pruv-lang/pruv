export const identifier = /^[a-f\d]{8}-[a-f\d]{4}-[a-f\d]{4}-[a-f\d]{4}-[a-f\d]{12}$/i;
export function fits(schema: v.GenericSchema, value: unknown): boolean {
  return v.is(schema, value);
}
export const idSchema = v.pipe(v.string(), v.regex(identifier));
export const plainObjectSchema = v.custom<Record<string, unknown>>(value => value !== null && typeof value === 'object' && !Array.isArray(value));
export const noNulTextSchema = (max: number, empty = false) => v.pipe(v.string(), v.minLength(empty ? 0 : 1), v.maxLength(max), v.check(value => !value.includes('\0')));
const pathSchema = noNulTextSchema(4096);
const text128Schema = noNulTextSchema(128);
const text255Schema = noNulTextSchema(255);
const host253Schema = noNulTextSchema(253);
const user100Schema = noNulTextSchema(100);
/** 빈 글도 되는 검색어 칸(2000자, NUL 없음). */
const searchSchema = noNulTextSchema(2000, true);
/** 빈 글도 되는 설정 값 칸(4096자, NUL 없음). */
const settingsTextSchema = noNulTextSchema(4096, true);
/** 줄바꿈·NUL 금지 글 칸(1자 이상). */
const plainTextSchema = (max: number) => v.pipe(v.string(), v.minLength(1), v.maxLength(max), v.check(value => !/[\0\r\n]/.test(value)));
const plain255Schema = plainTextSchema(255);
const plain4096Schema = plainTextSchema(4096);
const versionOrEmptySchema = v.pipe(v.string(), v.regex(/^(?:[a-f\d]{64})?$/));
const oidSchema = v.pipe(v.string(), v.regex(/^(?:[0-9a-f]{40}|[0-9a-f]{64})$/));
const countSchema = v.pipe(v.number(), v.integer(), v.minValue(1), v.maxValue(2_147_483_647));
const pushUrlsSchema = v.custom<string[]>(value => Array.isArray(value) && value.length <= 32 && value.every(item => fits(plain4096Schema, item)));
const folderRequestSchema = v.object({ folder: pathSchema });
const folderPathSchema = v.object({ folder: pathSchema, path: pathSchema });

const saveBrowserRecordSchema = v.object({ sessionId: idSchema, turnId: idSchema });
const generatedImageSchema = v.object({ sessionId: idSchema, turnId: idSchema, path: pathSchema });
const generatedAttachTargetSchema = v.object({ targetSessionId: idSchema });
const issueNumberSchema = v.object({ folder: pathSchema, number: countSchema });
const readFileVersionSchema = v.object({ folder: pathSchema, path: pathSchema, id: text128Schema, base: v.optional(text128Schema) });
const pushTargetSchema = v.object({
  remote: v.pipe(plain255Schema, v.check(value => !value.startsWith('-'))),
  branch: plain255Schema,
  oid: oidSchema,
  urls: pushUrlsSchema,
});
const writeSchema = v.object({
  folder: pathSchema,
  path: pathSchema,
  text: v.pipe(v.string(), v.maxLength(2 * 1024 * 1024)),
  version: v.pipe(v.string(), v.regex(/^[a-f\d]{40,64}$/)),
});
const folderOnly: ChangesReader = r => {
  if (!fits(folderRequestSchema, r)) return undefined;
  return { kind: r.kind as 'list' | 'list-marks' | 'unstage-all' | 'read-remote' | 'read-badge' | 'fetch', folder: r.folder as string };
};
// 폴더와 경로를 받는 요청 셋(locate·unstage-file·revert-file).
const folderAndPath: ChangesReader = r => {
  if (!fits(folderPathSchema, r)) return undefined;
  return { kind: r.kind as 'locate' | 'unstage-file' | 'revert-file', folder: r.folder as string, path: r.path as string };
};
const readGeneratedCommon: ChangesReader = r => {
  if (!fits(generatedImageSchema, r)) return undefined;
  if (r.kind === 'save-generated-image') return { kind: 'save-generated-image', sessionId: r.sessionId as string, turnId: r.turnId as string, path: r.path as string };
  if (fits(generatedAttachTargetSchema, r)) {
    return { kind: 'generated-attach', sessionId: r.sessionId as string, turnId: r.turnId as string, path: r.path as string, targetSessionId: r.targetSessionId as string };
  }
  return undefined;
};
const readIssueNumber: ChangesReader = r => {
  if (!fits(issueNumberSchema, r)) return undefined;
  return { kind: r.kind as 'read-issue' | 'read-pr-reviews', folder: r.folder as string, number: r.number as number };
};
const readFileVersion: ChangesReader = r => {
  if (!fits(readFileVersionSchema, r)) return undefined;
  return { kind: r.kind as 'read-file-version' | 'read-file-version-image', folder: r.folder as string, path: r.path as string, id: r.id as string,
    ...(r.base !== undefined ? { base: r.base as string } : {}) };
};
const readWrite: ChangesReader = r => {
  if (!fits(writeSchema, r)) return undefined;
  return { kind: r.kind as 'write-index' | 'write-file', folder: r.folder as string, path: r.path as string, text: r.text as string, version: r.version as string };
};
// 폴더만 받던 종류가 선택 칸(target·versions)을 가지면, 칸이 없을 때만 폴더만 돌려준다.
const readPush: ChangesReader = r => {
  if (!fits(folderRequestSchema, r)) return undefined;
  const folder = r.folder as string;
  if (r.target === undefined) return { kind: 'push', folder };
  // 원격 동작(docs/notes/git-menu-design-2026-10-11.md 8절). 해시·이름·주소 모양만 보고 실행부(git-changes.ts)가 다시 확인한다.
  if (!fits(pushTargetSchema, r.target)) return undefined;
  const t = r.target as Record<string, unknown>;
  return { kind: 'push', folder, target: { remote: t.remote as string, branch: t.branch as string, oid: t.oid as string, urls: t.urls as string[] } };
};
const readStageAll: ChangesReader = r => {
  if (!fits(folderRequestSchema, r)) return undefined;
  const folder = r.folder as string;
  if (r.versions === undefined) return { kind: 'stage-all', folder };
  // 비교를 본 파일의 판(docs/notes/windows-qa-2026-09-27.md D2). 경로는 실행부가 파일마다 다시 확인한다.
  if (!fits(plainObjectSchema, r.versions)) return undefined;
  const entries = Object.entries(r.versions as Record<string, unknown>);
  if (entries.length > 5000 || !entries.every(([path, version]) => fits(pathSchema, path) && fits(versionOrEmptySchema, version))) return undefined;
  return { kind: 'stage-all', folder, versions: Object.fromEntries(entries) as Record<string, string> };
};
// 일괄 받기(이번 턴 모두 받기). 경로 2000개까지, 경로와 판 모양은 stage-file·stage-all 과 같고 실행부(git-changes.ts)가 경로마다 다시 확인한다.
const readStageFiles: ChangesReader = r => {
  if (!fits(folderRequestSchema, r)) return undefined;
  const paths = r.paths;
  if (!Array.isArray(paths) || paths.length < 1 || paths.length > 2000 || !paths.every(path => fits(pathSchema, path))) return undefined;
  const folder = r.folder as string;
  if (r.versions === undefined) return { kind: 'stage-files', folder, paths: paths as string[] };
  if (!fits(plainObjectSchema, r.versions)) return undefined;
  const entries = Object.entries(r.versions as Record<string, unknown>);
  if (entries.length > 2000 || !entries.every(([path, version]) => fits(pathSchema, path) && fits(versionOrEmptySchema, version))) return undefined;
  return { kind: 'stage-files', folder, paths: paths as string[], versions: Object.fromEntries(entries) as Record<string, string> };
};
