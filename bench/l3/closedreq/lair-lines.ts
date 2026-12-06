// @source src/server/host-controller.ts 32-43,45-58
function closedBackupOutcome(item: { backup?: boolean; deferredError?: string; deferredOutcome?: { kind?: string; folder?: string; deleted?: boolean; detail?: string; detailI18n?: WireText } },
  closeInfo: { confirmed: boolean }): BackupClosedOutcome | null {
  if (!item.backup || item.deferredError === undefined) return null;
  const outcome = item.deferredOutcome;
  const base = { ...(outcome?.folder ? { folder: outcome.folder } : {}), ...(outcome?.deleted !== undefined ? { deleted: outcome.deleted } : {}) };
  const causeI18n = outcome?.detailI18n ? { causeI18n: outcome.detailI18n } : {};
  if (outcome?.kind === 'aborted') return { kind: 'aborted', ...base };
  if (outcome?.kind === 'failed') return { kind: 'failed', ...base, cause: item.deferredError ?? outcome.detail ?? '백업이 실패했어.', ...causeI18n };
  if (outcome?.kind === 'unknown' || (!outcome?.kind && !closeInfo.confirmed)) return { kind: 'unknown', ...base, ...(outcome?.detail ? { cause: outcome.detail } : {}), ...causeI18n };
  return null;
}

function closedRequestMessage(item: { deferredError?: string; deferredOutcome?: { kind?: string; folder?: string; deleted?: boolean; detail?: string; detailI18n?: WireText } },
  closeInfo: { confirmed: boolean }): string {
  const outcome = item.deferredOutcome;
  if (outcome?.kind === 'aborted') {
    const cleaned = outcome.folder ? (outcome.deleted ? ` 미완성 백업 폴더 ${outcome.folder} 는 지웠어.` : ` 미완성 백업 폴더 ${outcome.folder} 는 지우지 못했어. 직접 확인해 줘.`) : '';
    return `이 서버가 종료되면서 백업이 중단됐어.${cleaned}`;
  }
  if (outcome?.kind === 'failed') return item.deferredError ?? outcome.detail ?? '백업이 실패했어.';
  if (outcome?.kind === 'unknown' || (!outcome?.kind && item.deferredError !== undefined && !closeInfo.confirmed)) {
    return '결과를 확인하지 못했어. 백업 폴더에 완성 표지(manifest.json)가 있는지 확인해 줘.';
  }
  return item.deferredError ? `이 서버가 끝나 요청을 마치지 못했어. (${item.deferredError})` : '이 서버가 끝나 요청을 마치지 못했어.';
}

