# ccsettings

Lair 커밋 `512ea1d47`의 코드 완성 설정에서 순수 결정 로직을 옮긴 벤치입니다. `hand/ccsettings.rs`와 `root.pruv`는 함수 이름과 순서가 같습니다. hand Rust walks bytes as u8 / usize, never widened to i64 (LMAPHE-S1).

| Lair 원본 | 진입점 |
| --- | --- |
| `src/renderer/completion-settings.ts:16–24,47–50` | `completion_shown`, `completion_open`, `completion_active` |
| 같은 파일 56–65행 | `completion_mark` |
| 같은 파일 76행, 92–110행, 119–125행 | `address`, `usable_accounts`, `form_of_setting`, `draft_dirty` |
| 같은 파일 136–145행 | `current_setting` |
| 같은 파일 190행, 198–202행, 214–215행, 228행, 234행 | `disabled`, `provider_list`, `model_list`, `load_disabled`, `status_pick` |
| 같은 파일 258–262행 | `discard_form` |
| `src/shared/code-completion.ts:13–19` | `completion_blocked_name` |

`completion_blocked_name`과 헬퍼는 `bench/l3/importcsv/root.pruv:112–119,219–267` 및 `bench/l3/importcsv/hand/importcsv.rs:86–88,155–189`에서 가져왔습니다. KD-2의 명세 오라클은 경로에 ASCII 소문자 변환을 적용합니다. 예를 들어 Lair는 `x.Key`를 차단하고 ASCII 변환에서는 이 이름이 허용됩니다. 트림은 acctname의 JS 공백 및 줄 종결 문자 표를 사용하며, UTF-8 경계를 계산해 빌린 문자열 뷰로 비교합니다(LMAPRB-P2).

- `Vec<Account>`는 제공자가 있는 계정의 ID, 엔진, 제공자 플래그와 모델 목록을 받습니다. Codex, Grok, Claude 순으로 결과 ID를 내보내며 엔진별 입력 순서를 유지합니다. `provider_list`는 해당 ID 목록과 선택값을 받습니다.
- `Mark`는 종류와 선택적 원문 세 필드를 반환합니다. `FormOut`은 제공자, 주소, 모델, `Format`을 반환합니다. `DirtyIn`은 저장 여부, 저장 폼 입력, 편집 폼, `Option<String>` 주소를 하나의 레코드에 담습니다. `ModelsIn`은 모델 목록과 선택적 현재 모델을 받습니다.
- `current_setting`은 네 개의 빌린 문자열을 받아 `Cur`로 검증 결과와 성공 시 주소 또는 계정 ID를 반환합니다. 저장할 모델의 트림과 최종 IPC 설정 객체 조립은 호스트가 담당합니다.
- 스냅숏 조회, 제공자가 없는 계정 제거, 계정별 모델 조회, DOM, `fillSelect`, 라벨과 i18n, IPC와 갱신, 편집기 등록 및 세대 무효화, 타이머와 모듈 상태는 호스트에서 처리합니다.

## 실행

```sh
python3 bench/l3/ccsettings/run.py --only structure
python3 bench/l3/ccsettings/run.py --only cases --lair-copy .briefs/lair --seed 1 --random 4000
python3 bench/l3/ccsettings/run.py --only mutants --lair-copy .briefs/lair
python3 bench/l3/ccsettings/run.py --only perf --lair-copy .briefs/lair --rounds 9
```

컴파일러는 `PRUVC_RS`로 지정할 수 있습니다. `--lair-copy`를 생략하면 고정 커밋에서 원본 두 파일을 읽습니다. `judge.mjs`는 원본에서 연속된 줄을 잘라 타입을 제거한 뒤 실행하며, 명세 답변과 Lair 답변, 하네스 입력을 출력합니다. `harness.rs`는 각 입력에 대해 hand와 Pruv 답변을 출력합니다. PC Linux smoke는 계정 0–64개, 초안 변경 조합, 0–1 KiB 현재 설정 문자열, 모델 0–256개를 대상으로 시간 중앙값, 라운드당 할당 수, 새 프로세스의 최대 RSS(KiB), Pruv/hand 비율을 기록합니다.
