export const identifier = /^[a-f\d]{8}-[a-f\d]{4}-[a-f\d]{4}-[a-f\d]{4}-[a-f\d]{12}$/i;
export const PATH_MAX = 8192;
export const PROJECT_FOLDER_LIMIT = 8;
export const CONTROL_CHARS = new RegExp('[\\u0000-\\u001f\\u007f-\\u009f\\u2028\\u2029]');
export const validId =(id: unknown) => typeof id === 'string' && identifier.test(id);
export function fits(schema: v.GenericSchema, value: unknown): boolean {
  return v.is(schema, value);
}
export const idSchema = v.pipe(v.string(), v.regex(identifier));
export const absolutePathSchema = v.custom<string>(value => typeof value === 'string' && value.length <= PATH_MAX && isAbsolute(value));
export const pathTextSchema = v.pipe(v.string(), v.maxLength(PATH_MAX));
function sessionFolderName(value: unknown): string {
  if (typeof value !== 'string' || CONTROL_CHARS.test(value)) {
    throw new WireError(wire('wireWork.request.folderNameControl'), '대화 폴더 이름에 줄바꿈이나 제어 문자는 사용할 수 없어.');
  }
  const name = value.normalize('NFC').trim();
  if (name.length < 1 || name.length > 60) throw new WireError(wire('wireWork.request.folderNameLength'), '대화 폴더 이름은 앞뒤 공백을 제외한 1~60자로 입력해 줘.');
  return name;
}

/** 폴더에 이을 실제 폴더 자리의 모양(docs/notes/folder-paths-2026-10-01.md 10번). 'new' 또는 {path, trust}. */
function folderPlace(value: unknown): FolderPlace {
  if (value === 'new') return 'new';
  const place = value as { path?: unknown; trust?: unknown; broad?: unknown } | null;
  if (place && typeof place === 'object' && fits(absolutePathSchema, place.path)
    && (place.trust === undefined || typeof place.trust === 'boolean')) {
    return { path: place.path as string, ...(place.trust === true ? { trust: true } : {}), ...(place.broad === true ? { broad: true } : {}) };
  }
  throw new WireError(wire('wireWork.request.folderPlace'), '폴더에 이을 실제 폴더를 확인해 줘.');
}

const folderIdSchema = v.object({ folderId: idSchema });
const nullableIdSchema = v.nullable(idSchema);
const pathSchema = v.object({ path: absolutePathSchema });
const addProjectSchema = v.object({ path: absolutePathSchema, trust: v.optional(v.boolean()) });
// 넓은 범위 확인 창의 보조 읽기(docs/notes/multi-folder-2026-10-28.md 18.2). 절대 경로 문자열 하나.
const inspectFolderScopeSchema = v.object({ path: absolutePathSchema });
// 배열 칸은 v.array 로 항목을 읽지 않는다(길이 → 항목, 구멍은 every 가 건너뛴다). 항목은 배열도 객체로 받는다.
// 옛 "새로 만들기"(create) 항목은 더 이상 받지 않는다(field-check-2026-10-01.md 4번).
const mapImportedFoldersSchema = v.object({
  trust: v.boolean(),
  items: v.custom<Array<{ folderId: string; path: string }>>(value => Array.isArray(value) && value.length <= 100
    && value.every(item => item && typeof item === 'object' && validId((item as { folderId?: unknown }).folderId)
      && (item as { create?: unknown }).create === undefined
      && fits(absolutePathSchema, (item as { path?: unknown }).path))),
});
const removeProjectSchema = v.object({ projectId: idSchema });
const setProjectFoldersSchema = v.object({
  projectId: idSchema,
  folders: v.custom<string[]>(value => Array.isArray(value) && value.length <= PROJECT_FOLDER_LIMIT
    && value.every(item => fits(absolutePathSchema, item))),
});
// 위치 바꾸기(docs/notes/project-relocate-b528-2026-11-01.md 단계 a). trust·broad·dryRun 은 true 만 받고, expectFrom·planId 는 선택 문자열이다.
const relocateProjectSchema = v.object({
  projectId: idSchema,
  path: absolutePathSchema,
  expectFrom: v.optional(v.string()),
  planId: v.optional(v.string()),
});
// 이름 바꾸기(B-790). name 은 문자열(길이 상한은 위치 바꾸기 path 와 같은 PATH_MAX), 내용 검사는 확정 흐름(rename.ts)이 한다.
const renameProjectSchema = v.object({
  projectId: idSchema,
  name: pathTextSchema,
  expectFrom: v.optional(v.string()),
  planId: v.optional(v.string()),
});
const moveSessionFolderSchema = v.object({ sessionId: idSchema, folderId: nullableIdSchema });
const reorderSessionFoldersSchema = v.object({ folderIds: v.pipe(v.array(idSchema), v.maxLength(1000)) });
const setSessionProjectSchema = v.object({ sessionId: idSchema, projectId: nullableIdSchema });
// projectId 는 생략(옮긴 경로로 자동 판정)과 null(소속 없음)을 구별한다(docs/notes/ai-p5-2026-10-26.md D2).
const relocateSessionSchema = v.object({ sessionId: idSchema, projectPath: v.optional(absolutePathSchema), noFolder: v.optional(v.literal(true)), expectFrom: v.optional(absolutePathSchema), projectId: v.optional(nullableIdSchema), undoOf: v.optional(idSchema) });
const folderStatusSchema = v.object({ path: v.pipe(absolutePathSchema, v.minLength(1), v.check(value => !value.includes('\0'))) });
const setWorkspaceSchema = v.object({ path: pathTextSchema });

export const FOLDERS_INPUTS = {
  // 판정 중 던지는 함수다. 던지는 순서: place → name.
  'create-session-folder': r => {
    const place = r.place === undefined ? undefined : folderPlace(r.place);
    return { kind: 'create-session-folder', name: sessionFolderName(r.name), ...(place !== undefined ? { place } : {}) };
  },
  'set-session-folder-path': r => {
    if (!fits(folderIdSchema, r)) return undefined;
    return { kind: 'set-session-folder-path', folderId: r.folderId as string, place: folderPlace(r.place) };
  },
  'set-folder-root': r => {
    if (!fits(pathSchema, r)) return undefined;
    return { kind: 'set-folder-root', path: r.path as string };
  },
  'rename-session-folder': r => {
    if (!fits(folderIdSchema, r)) return undefined;
    return { kind: 'rename-session-folder', folderId: r.folderId as string, name: sessionFolderName(r.name) };
  },
  'remove-session-folder': r => {
    if (!fits(folderIdSchema, r)) return undefined;
    return r as unknown as Extract<AppRequest, { kind: 'remove-session-folder' }>;
  },
  'reorder-session-folders': r => {
    if (!fits(reorderSessionFoldersSchema, r)) return undefined;
    return { kind: 'reorder-session-folders', folderIds: [...(r.folderIds as string[])] };
  },
  'add-project': r => {
    if (!fits(addProjectSchema, r)) return undefined;
    return { kind: 'add-project', path: r.path as string, ...(r.trust === true ? { trust: true } : {}), ...(r.broad === true ? { broad: true } : {}) };
  },
  'inspect-folder-scope': r => {
    if (!fits(inspectFolderScopeSchema, r)) return undefined;
    return { kind: 'inspect-folder-scope', path: r.path as string };
  },
  'inspect-imported-folders': () => ({ kind: 'inspect-imported-folders' }),
  'list-chat-folder-projects': () => ({ kind: 'list-chat-folder-projects' }),
  'map-imported-folders': r => {
    if (!fits(mapImportedFoldersSchema, r)) return undefined;
    return { kind: 'map-imported-folders', trust: r.trust as boolean, items: (r.items as Array<{ folderId: string; path: string }>).map(item => ({ folderId: item.folderId, path: item.path })) };
  },
  'remove-project': r => {
    if (!fits(removeProjectSchema, r)) return undefined;
    return { kind: 'remove-project', projectId: r.projectId as string };
  },
  'set-project-folders': r => {
    if (!fits(setProjectFoldersSchema, r)) return undefined;
    return { kind: 'set-project-folders', projectId: r.projectId as string, folders: [...(r.folders as string[])], ...(r.broad === true ? { broad: true } : {}) };
  },
  'relocate-project': r => {
    if (!fits(relocateProjectSchema, r)) return undefined;
    // trust·broad·dryRun 은 있으면 true 여야 한다(false·문자열은 요청 전체를 거절).
    if ([r.trust, r.broad, r.dryRun].some(flag => flag !== undefined && flag !== true)) return undefined;
    return { kind: 'relocate-project', projectId: r.projectId as string, path: r.path as string,
      ...(r.trust === true ? { trust: true } : {}), ...(r.broad === true ? { broad: true } : {}), ...(r.dryRun === true ? { dryRun: true } : {}),
      ...(r.expectFrom !== undefined ? { expectFrom: r.expectFrom as string } : {}), ...(r.planId !== undefined ? { planId: r.planId as string } : {}) };
  },
  'rename-project': r => {
    if (!fits(renameProjectSchema, r)) return undefined;
    if (r.dryRun !== undefined && r.dryRun !== true) return undefined;
    return { kind: 'rename-project', projectId: r.projectId as string, name: r.name as string,
      ...(r.dryRun === true ? { dryRun: true } : {}),
      ...(r.expectFrom !== undefined ? { expectFrom: r.expectFrom as string } : {}), ...(r.planId !== undefined ? { planId: r.planId as string } : {}) };
  },
  'move-session-folder': r => {
    if (!fits(moveSessionFolderSchema, r)) return undefined;
    return r as unknown as Extract<AppRequest, { kind: 'move-session-folder' }>;
  },
  'set-session-project': r => {
    if (!fits(setSessionProjectSchema, r)) return undefined;
    return { kind: 'set-session-project', sessionId: r.sessionId as string, projectId: r.projectId as string | null };
  },
  'relocate-session': r => {
    if (!fits(relocateSessionSchema, r)) return undefined;
    // 폴더 없음 대상(noFolder)이면 projectPath 는 없다. 그 밖에는 경로가 꼭 있어야 한다.
    if (r.noFolder !== true && r.projectPath === undefined) return undefined;
    return { kind: 'relocate-session', sessionId: r.sessionId as string, ...(r.noFolder === true ? { noFolder: true as const } : { projectPath: r.projectPath as string }),
      ...(r.expectFrom !== undefined ? { expectFrom: r.expectFrom as string } : {}), ...(r.projectId !== undefined ? { projectId: r.projectId as string | null } : {}),
      ...(r.undoOf !== undefined ? { undoOf: r.undoOf as string } : {}) };
  },
  'folder-status': r => {
    if (!fits(folderStatusSchema, r)) return undefined;
    return { kind: 'folder-status', path: r.path as string };
  },
  'set-workspace': r => {
    if (!fits(setWorkspaceSchema, r)) return undefined;
    return r as unknown as Extract<AppRequest, { kind: 'set-workspace' }>;
  },
} satisfies InputReaders<FoldersInputKind>;
