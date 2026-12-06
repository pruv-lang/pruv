// 입력 검사와 처리 모듈이 함께 쓰는 한도·모양 상수만 둔다(docs/notes/refactor-phase4-2026-10-16.md 4b B6).
export const ENGINE_PATH_MAX = 4096;
/** 경로 칸 길이 한도(입력 검사 src/backend/inputs/common.ts 가 다시 내보내고 동기화 요청 검사도 쓴다). */
export { PATH_MAX } from '../shared/input-limits';
/** 감사 기록의 사건·행위자·대상 번호와 원격 요청이 싣는 기기 번호 모양(기기 번호가 감사 대상으로 그대로 실린다). */
export const AUDIT_ID_TEXT = /^[A-Za-z0-9._:-]{1,120}$/;
/** Lair 사용자 스킬 번호(randomUUID). */
export const CUSTOM_SKILL_ID = /^[a-f0-9-]{36}$/i;
