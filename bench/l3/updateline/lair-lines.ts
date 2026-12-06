function updateAgo(iso: string): string {
  const at = new Date(iso).getTime();
  if (Number.isNaN(at)) return iso;
  const minutes = Math.floor((Date.now() - at) / 60000);
  if (minutes < 1) return spText('settingsPanels.update.agoNow');
  const relative = new Intl.RelativeTimeFormat(uiLocale(), { numeric: 'always' });
  if (minutes < 60) return relative.format(-minutes, 'minute');
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return relative.format(-hours, 'hour');
  return relative.format(-Math.floor(hours / 24), 'day');
}

function updateResultText(status: UpdateStatus): string {
  const result = status.lastResult;
  if (!result) return '';
  const when = `${updateTime(result.at)} · `;
  const detail = `${result.reason ? spText('settingsPanels.update.reasonPart', { reason: updateReasonText(result.reason, result.why) }) : ''}${result.logPath ? spText('settingsPanels.update.logPart', { path: result.logPath }) : ''}${result.previousPath ? spText('settingsPanels.update.previousPart', { path: result.previousPath }) : ''}`;
  if (result.outcome === 'updated') return spText('settingsPanels.update.updated', { when, build: result.toBuild });
  if (result.outcome === 'rolled-back') return spText('settingsPanels.update.rolledBack', { when, build: result.toBuild, detail });
  if (result.outcome === 'held') return spText('settingsPanels.update.held', { when, detail });
  // 교체 자체가 실패했을 수도 있어 이유 글이 있으면 새 판이 떴다고 단정하지 않는다.
  if (result.reason) return spText('settingsPanels.update.unconfirmed', { when, detail });
  return spText('settingsPanels.update.notVerified', { when, detail });
}

type UpdateButtonName = 'check' | 'download' | 'cancel' | 'apply' | 'folder';
/** 한 행에 보일 것 하나: 상태 글 한 줄(색 점 톤), 단추 하나, (준비 중일 때) 진행 막대. 단계 이름·배지는 화면에 내지 않는다. */
interface UpdateLine {
  text: string;
  tone: 'ok' | 'busy' | 'action' | 'error' | 'neutral';
  button: UpdateButtonName | null;
  /** 단추 글(check·download·apply·cancel. cancel 은 없으면 '중지', folder 는 고정 글) */
  label?: string;
  /** percent: 받은 비율이 있는 막대, wait: 비율을 모르는 막대 */
  bar?: 'percent' | 'wait';
  percent?: number;
}

/** 다시 시작을 누른 동안(restarting)에는 '다시 시작' 단추 줄의 글을 진행 글로 덮는다. updateLine 은 순수 함수로 두고 부르는 쪽에서 덮는다. */
function withRestarting(line: UpdateLine, restarting: boolean): UpdateLine {
  if (!restarting || line.button !== 'apply') return line;
  return { ...line, text: spText('settingsPanels.update.line.restarting'), tone: 'busy' };
}

/** 설치 안내 명령에 넣을 셸 인용 글: 작은따옴표로 감싸고 안의 ' 는 '\'' 로 바꾼다(괄호·빈칸 이름도 그대로 붙여 넣어 돈다). */
function shellQuote(text: string): string {
  return `'${text.replace(/'/g, `'\\''`)}'`;
}

/** 내부 단계(off·idle·checking·available·downloading·verifying·ready·applying·error)를 화면의 한 줄로 옮긴다. 받기와 검증은 한 문장이다. */
function updateLine(status: UpdateStatus): UpdateLine {
  const check = { button: 'check' as const, label: spText('settingsPanels.update.btn.check') };
  // 잠금 때문에 미룬 확인은 확인을 받는 단계(받기·검증·적용 중이 아닌 때) 어디서나 생기니 대기 줄과 중지 단추를 먼저 보인다(B-379).
  if (status.waiting && (status.phase === 'idle' || status.phase === 'checking' || status.phase === 'available' || status.phase === 'ready' || status.phase === 'error')) {
    return { text: spText(status.waiting === 'install' ? 'settingsPanels.update.line.finishingWait' : 'settingsPanels.update.line.otherWindowWait'), tone: 'busy', button: 'cancel', label: spText('settingsPanels.update.btn.cancelCheck') };
  }
  switch (status.phase) {
    case 'off': return { text: spText('settingsPanels.update.line.off', { reason: status.disabledReason ? wireLocal(status.disabledReasonI18n, status.disabledReason) : spText('settingsPanels.update.offDefault') }), tone: 'neutral', button: null };
    case 'idle': case 'checking':
      if (status.phase === 'checking') return { text: spText('settingsPanels.update.line.checking'), tone: 'busy', button: null };
      // 방금 업데이트한 표지와 서버 확인 결과가 둘 다 있으면 함께 말한다. 하나만 있으면 그것만.
      if (status.startupUpdate && status.lastCheckedAt) return {
        text: spText(status.startupUpdate === 'confirmed' ? 'settingsPanels.update.line.updatedChecked' : 'settingsPanels.update.line.observingChecked', { ago: updateAgo(status.lastCheckedAt) }),
        tone: 'ok', ...check,
      };
      if (status.lastCheckedAt) return { text: spText('settingsPanels.update.line.idleChecked', { ago: updateAgo(status.lastCheckedAt) }), tone: 'ok', ...check };
      if (status.startupUpdate) return { text: spText(status.startupUpdate === 'confirmed' ? 'settingsPanels.update.line.confirmed' : 'settingsPanels.update.line.observing'), tone: 'ok', ...check };
      return { text: spText('settingsPanels.update.line.idleNever'), tone: 'neutral', ...check };
    // 링크 모드(Linux, 받기 주소가 있음): 앱이 받아 내려받기 폴더에 두고, 받았으면 설치 안내와 폴더 열기. 설치는 사람이 한다.
    case 'available': if (status.available?.savedPath) {
      const file = status.available.savedPath.split(/[\\/]/).pop() ?? '';
      return {
        text: status.available.linkReason === 'sandbox'
          ? spText('settingsPanels.update.line.savedSandbox', { version: status.available.version, file })
          : spText('settingsPanels.update.line.savedDeb', { version: status.available.version, path: shellQuote(`./${file}`) }),
        tone: 'ok', button: 'folder',
      };
    }
    if (status.available?.downloadUrl) return {
      text: status.available.linkReason === 'sandbox'
        ? spText('settingsPanels.update.line.availableSandbox', { version: status.available.version })
        : spText('settingsPanels.update.line.availableLink', { version: status.available.version }),
      tone: 'action', button: 'download', label: spText('settingsPanels.update.btn.get'),
    };
    return {
      // 사람이 보는 버전을 말한다(발행 순번은 고급 정보에만). 판 정보에 버전이 없으면 버전 없는 문구.
      text: status.available?.version
        ? spText('settingsPanels.update.line.availableVersion', { version: status.available.version })
        : spText('settingsPanels.update.line.availableUnknown'),
      tone: 'action', button: 'download', label: spText('settingsPanels.update.btn.update'),
    };
    case 'downloading': {
      const progress = status.progress;
      if (progress && progress.total > 0) {
        const percent = Math.min(100, Math.floor(progress.received / progress.total * 100));
        return { text: spText('settingsPanels.update.line.preparingPercent', { percent }), tone: 'busy', button: 'cancel', bar: 'percent', percent };
      }
      return { text: spText('settingsPanels.update.line.preparing'), tone: 'busy', button: 'cancel', bar: 'wait' };
    }
    case 'verifying': return { text: spText('settingsPanels.update.line.preparing'), tone: 'busy', button: null, bar: 'wait' };
    case 'ready': return status.canApply
      ? { text: spText('settingsPanels.update.line.readyApply'), tone: 'ok', button: 'apply', label: spText('settingsPanels.update.btn.restart') }
      : { text: spText('settingsPanels.update.line.readyManual'), tone: 'ok', button: 'folder' };
    // applying 은 실제로 설정하는 경로가 없다. 오면 마무리 중으로만 보인다.
    case 'applying': return { text: spText('settingsPanels.update.line.finishing'), tone: 'busy', button: null };
    // 실패한 동작 종류(주 프로세스가 채운 failed)대로 같은 동작을 다시 한다. 원문은 해석하지 않고 '자세히'에만 보인다.
    case 'error': return status.failed === 'download'
      ? { text: spText('settingsPanels.update.line.error'), tone: 'error', button: 'download', label: spText('settingsPanels.update.btn.retry') }
      : { text: spText('settingsPanels.update.line.error'), tone: 'error', button: 'check', label: spText('settingsPanels.update.btn.retry') };
  }
}
