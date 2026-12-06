const CHAT_NEW = 'new';
const CHAT_SAME = 'same';
const CHAT_MISSING = 'missing';
const CHAT_NONE = 'none';
const CHAT_PREFIX = 's:';
function listOf(text: string): string[] { return [...new Set(text.split(',').map(item => item.trim()).filter(Boolean))]; }
function timedRepeatOf(draft: FormState, kind: TimedKind): ScheduleRepeat | string {
  if (kind === 'once') {
    if (!draft.date || !draft.time) return t('workPanels.schedule.err.dateTime');
    return { kind: 'once', at: `${draft.date}T${draft.time}` };
  }
  if (kind === 'hourly') {
    if (!Number.isInteger(draft.minute) || draft.minute < 0 || draft.minute > 59) return t('workPanels.schedule.err.minute');
    return { kind: 'hourly', minute: draft.minute };
  }
  if (!draft.time) return t('workPanels.schedule.err.time');
  return kind === 'weekly' ? { kind: 'weekly', day: draft.day, time: draft.time } : { kind, time: draft.time };
}
function taskInputOf(draft: FormState, name: string): ScheduleInput | string {
  if (!draft.projectPath) return t('workPanels.schedule.err.folder');
  let repeat: ScheduleRepeat;
  if (draft.woken) repeat = draft.woken.repeat;
  else if (draft.taskKind === 'every') {
    const seconds = Number(draft.every.trim());
    if (!/^\d+$/.test(draft.every.trim()) || seconds < 1 || seconds > SCHEDULE_EVERY_MAX) return t('workPanels.schedule.local.err.interval');
    repeat = { kind: 'every', seconds };
  } else {
    const timed = timedRepeatOf(draft, draft.taskKind);
    if (typeof timed === 'string') return timed;
    repeat = timed;
  }
  const timeoutText = draft.timeout.trim() || String(LOCAL_TIMEOUT_DEFAULT);
  const timeoutSeconds = Number(timeoutText);
  if (draft.type === 'local' && (!/^\d+$/.test(timeoutText) || timeoutSeconds < 1 || timeoutSeconds > LOCAL_TIMEOUT_MAX)) return t('workPanels.schedule.local.err.timeout');
  if (draft.commandState === 'loading') return t(draft.savedKind === 'script' ? 'workPanels.schedule.script.loading' : 'workPanels.schedule.local.loading');
  if (draft.commandState === 'failed') return draft.commandError;
  const command = draft.command.trim();
  if (!command) return t('workPanels.schedule.local.err.command');
  // 백엔드 입력 검사와 같은 글자를 거절한다(탭은 허용).
  if (COMMAND_CONTROL.test(command)) return t('workPanels.schedule.local.err.oneLine');
  if (command.length > PRECHECK_COMMAND_MAX) return t('workPanels.schedule.local.err.tooLong');
  const project = app.snapshot?.projects.find(item => item.path === draft.projectPath);
  const url = draft.url.trim();
  const { profile, on } = draft.script ?? {};
  const target = draft.type === 'script'
    ? { script: { ...(url ? { url } : {}), ...(profile ? { profile } : {}), ...(on ? { on } : {}) } }
    : { local: { command, timeoutSeconds } };
  // 이 칸은 prompt(AI 판단 지시문)를 편집하지 않는다. 최신 백엔드는 taskForm 저장에서 저장값을 두고, 목록 값은 taskForm 을 모르는 옛 연결 컴퓨터를 위해 보낸다.
  const prompt = draft.savedKind ? app.snapshot?.schedules.find(item => item.id === draft.id)?.prompt ?? '' : '';
  const input: Omit<ScheduleInput, 'engine' | 'model'> = { name, prompt, repeat, ...target,
    projectPath: draft.projectPath, ...(project ? { projectId: project.id } : {}) };
  return input as ScheduleInput;
}
function inputOf(draft: FormState): ScheduleInput | string {
  const name = draft.name.trim();
  const prompt = draft.prompt.trim();
  if (!name) return commonText('common.prompt.nameRequired');
  if (draft.type !== 'ai') return taskInputOf(draft, name);
  if (!prompt) return t('workPanels.schedule.err.prompt');
  if (!draft.projectPath) return t('workPanels.schedule.err.folder');
  let repeat: ScheduleRepeat;
  if (draft.kind === 'github') {
    if (!isGit(draft.projectPath)) return t('workPanels.schedule.ghNoGit');
    const labels = listOf(draft.labels);
    if (draft.event === 'issue-labeled' && !labels.length) return t('workPanels.schedule.err.labels');
    const branch = draft.branch.trim();
    const authors = listOf(draft.authors).map(item => item.replace(/^@/, ''));
    repeat = { kind: 'github', event: draft.event,
      ...(draft.event !== 'issue-labeled' && branch ? { branch } : {}),
      ...(draft.event === 'issue-labeled' ? { labels } : {}),
      ...(authors.length ? { authors } : {}),
      ...(draft.event === 'pr-opened' && draft.drafts ? { drafts: true as const } : {}),
      ...(draft.anyone ? { anyone: true as const } : {}) };
  } else {
    const timed = timedRepeatOf(draft, draft.kind);
    if (typeof timed === 'string') return timed;
    repeat = timed;
  }
  const choice = draft.pick();
  if (choice.problem) return choice.problem;
  if (draft.account === null) return t('workPanels.schedule.err.account');
  // 사전 검사는 시각 예약(한 번 제외)에서만 보낸다. 읽기 전용 원격 화면은 보내지 않아 저장값이 그대로 남는다.
  // 고치기에서 칸을 비우면 지우기(precheckClear)를 명시한다. 생략은 저장값 유지다(ScheduleInput.precheckClear).
  let precheck: ScheduleInput['precheck'];
  let precheckClear = false;
  if (!draft.checkLocked && draft.kind !== 'once' && draft.kind !== 'github') {
    if (draft.precheckState === 'loading') return t('workPanels.schedule.precheck.loading');
    if (draft.precheckState === 'failed') return draft.precheckError;
    const command = draft.precheck.trim();
    if (/[\r\n]/.test(command)) return t('workPanels.schedule.precheck.err.oneLine');
    if (command.length > PRECHECK_COMMAND_MAX) return t('workPanels.schedule.precheck.err.tooLong');
    if (command) precheck = { command, ...(draft.attach ? { attachOutput: true as const } : {}) };
    else precheckClear = draft.id !== undefined;
  }
  // 끝내기(한 번짜리 제외). 입력값은 시간대 없는 'YYYY-MM-DDTHH:MM' 으로 보내 백엔드 컴퓨터 로컬로 읽게 한다.
  let stop: ScheduleInput['stop'];
  if (draft.kind !== 'once') {
    const next: NonNullable<ScheduleInput['stop']> = {};
    const maxText = draft.stopMax.trim();
    if (maxText) {
      const max = Number(maxText);
      if (!/^\d+$/.test(maxText) || max < 1 || max > 999) return t('workPanels.schedule.stop.errMaxRuns');
      next.maxRuns = max;
    }
    if (draft.stopDate || draft.stopTime) {
      if (!draft.stopDate || !draft.stopTime) return t('workPanels.schedule.stop.errUntil');
      const saved = draft.stopUntilSaved;
      next.until = saved && saved.date === draft.stopDate && saved.time === draft.stopTime ? saved.iso : `${draft.stopDate}T${draft.stopTime}`;
    }
    const when = draft.stopWhen.trim();
    if (when) {
      if (Array.from(when).length > 500) return t('workPanels.schedule.stop.errWhen');
      next.when = when;
    }
    if (Object.keys(next).length) stop = next;
  }
  const project = app.snapshot?.projects.find(item => item.path === draft.projectPath);
  // chat 은 늘 명시해서 보낸다. 찾을 수 없는 대화는 저장된 번호를 그대로 돌려 보낸다.
  const chat: NonNullable<ScheduleInput['chat']> = draft.chat === CHAT_NEW ? { kind: 'new' }
    : draft.chat === CHAT_NONE ? { kind: 'none' }
    : draft.chat === CHAT_MISSING && draft.chatMissingId ? { kind: 'same', sessionId: draft.chatMissingId }
    : draft.chat.startsWith(CHAT_PREFIX) ? { kind: 'same', sessionId: draft.chat.slice(CHAT_PREFIX.length) }
    : { kind: 'same' };
  return { name, prompt, repeat, chat, ...(chat.kind === 'same' ? { notifyParent: draft.notifyParent } : {}), engine: choice.engine, model: choice.model, ...(choice.effort ? { effort: choice.effort } : {}),
    ...(draft.account ? { account: draft.account } : {}), projectPath: draft.projectPath, ...(project ? { projectId: project.id } : {}),
    // 폴더 없는 회차는 격리를 싣지 않는다(백엔드가 버리는 값과 맞춘다, B-1029).
    ...(draft.isolate && !draftNoFolder(draft) ? { isolation: isGit(draft.projectPath) ? { kind: 'worktree' as const } : { kind: 'copy' as const } } : {}),
    ...(precheck ? { precheck } : precheckClear ? { precheckClear: true as const } : {}), ...(stop ? { stop } : {}) };
}
export const PRECHECK_COMMAND_MAX = 2000;
export const COMMAND_CONTROL = /[\u0000-\u0008\u000a-\u001f\u007f-\u009f\u{2028}\u{2029}]/u;
export const SCHEDULE_EVERY_MAX = 86_400;
export const LOCAL_TIMEOUT_MAX = 3600;
export const LOCAL_TIMEOUT_DEFAULT = 60;
