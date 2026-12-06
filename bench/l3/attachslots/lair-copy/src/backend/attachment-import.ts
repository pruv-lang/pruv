// 파일 경로를 대화의 대기 첨부로 가져오는 본문(서비스 importFiles 에서 꺼냄). 서비스를 import 하지 않고, 필요한 함수만 deps 로 받는다.
import { isAbsolute } from 'node:path';
import { WireError, wire } from '../shared/i18n/wire';
import type { Attachment, AttachmentScene, Session, Snapshot } from '../shared/contracts';
import { uploadedAttachment } from './attachment-pick';
import { PATH_MAX } from './input-limits';
import { appendPendingAttachments } from './pending-attachments';
import { identifier } from './requests/common';
import { ATTACH_LIMIT_TEXT, ATTACH_LIMIT_WIRE, ATTACHMENTS_PER_REQUEST } from './session-run';

export interface AttachmentImportDeps {
  session(sessionId: string): Session | undefined;
  requireFileMutation(session: Session): void;
  /** 가져오는 동안 대화를 준비 중으로 표시한다. 돌려받은 함수로 반드시 푼다. */
  prepare(sessionId: string): () => void;
  /** 그 대화의 첨부 사본 통로에 파일을 복사한다. 결과 순서는 paths 순서다. */
  copy(sessionId: string, paths: string[], names?: readonly string[]): Promise<Attachment[]>;
  /** 복사를 기다린 뒤 확정해도 되는 상태인지 다시 확인한다. 안 되면 던진다. */
  assertStillWritable(session: Session): void;
  commit(sessionId: string, build: (current: Session) => Attachment[]): Session;
  startReads(session: Session, files: Attachment[]): void;
  snapshot(sessionId: string): Snapshot;
}

/** 화면 상태와, 이번 호출이 확정한 첨부 번호(paths 순서). */
export interface ImportedAttachments { snapshot: Snapshot; attachmentIds: string[] }

export async function importAttachmentFiles(deps: AttachmentImportDeps, sessionId: unknown, paths: unknown, uploadId?: unknown, names?: readonly string[], scenes?: readonly (AttachmentScene | undefined)[]): Promise<ImportedAttachments> {
  if (typeof sessionId !== 'string' || !identifier.test(sessionId) || !Array.isArray(paths)
    || !paths.length || paths.length > ATTACHMENTS_PER_REQUEST || !paths.every(path => typeof path === 'string' && isAbsolute(path) && path.length <= PATH_MAX)) {
    throw new WireError(wire('wireExtra.session.attachPick', { limit: ATTACHMENTS_PER_REQUEST }), `첨부할 파일 선택을 확인해 줘. ${ATTACH_LIMIT_TEXT}`);
  }
  if (uploadId !== undefined && (typeof uploadId !== 'string' || !identifier.test(uploadId) || paths.length !== 1)) throw new WireError(wire('wireRequests.service.uploadIdInvalid'), '올린 파일 번호가 올바르지 않아.');
  const upload = typeof uploadId === 'string' ? uploadId.toLowerCase() : undefined;
  const session = deps.session(sessionId);
  if (!session) throw new WireError(wire('wireRequests.service.attachSessionMissing'), '첨부할 대화를 찾을 수 없어.');
  // 원격 올리기 확정은 한 번만 한다(폰 약속 8.5, 16.3 10번). 같은 올리기 번호로 만든 첨부가 이 대화에 있으면 새로 만들지 않고 지금 상태를 돌려준다.
  const existing = upload ? uploadedAttachment(session, upload) : undefined;
  if (existing) return { snapshot: deps.snapshot(session.id), attachmentIds: [existing.id] };
  deps.requireFileMutation(session);
  if ((session.pendingAttachments?.length ?? 0) + paths.length > ATTACHMENTS_PER_REQUEST) throw new WireError(ATTACH_LIMIT_WIRE, ATTACH_LIMIT_TEXT);
  const done = deps.prepare(session.id);
  try {
    const files = await deps.copy(session.id, paths as string[], names);
    deps.assertStillWritable(session);
    // 올리기 번호를 첨부와 같은 저장에 남긴다. 원격 문이 확정 도중 끝나도 다시 확정이 이 첨부를 찾는다.
    if (upload) for (const file of files) file.uploadId = upload;
    scenes?.forEach((scene, index) => { if (scene && files[index]) files[index].scene = scene; }); // files 는 paths 순서(영상 장면 묶음, b559 D4)
    const next = deps.commit(session.id, appendPendingAttachments(files));
    deps.startReads(next, files);
    return { snapshot: deps.snapshot(next.id), attachmentIds: files.map(file => file.id) };
  } finally { done(); }
}
