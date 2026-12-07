# LMAP-TH 요청 예산 상태 판단

Lair 커밋 `03f76602a`의 `src/backend/request-budget.ts`에서 예산과 작업 카드의 순수 판단을 옮겼다. `hand/budgetstate.rs`와 `root.pruv`는 같은 선언과 함수 순서를 갖는다. `judge.mjs`는 원본의 연속 구간을 줄별 SHA-256 지문으로 확인한 뒤 Node의 TypeScript 타입 제거 기능으로 실행한다. 생성자의 TypeScript 매개변수 프로퍼티는 동일한 필드 대입으로 바꾼다. 판정기는 타이머, 시간, 저장 및 후속 작업을 테스트 객체로 제공한다.

## 실행

저장소의 `pruvc-rs/`에서 `cargo build --profile fast-release -p pruvc-rs`로 컴파일러를 빌드하거나, 기존 컴파일러를 `PRUVC_RS`로 지정한다. Node의 `node:module.stripTypeScriptTypes`, Rust, clang이 필요하다. 아래 명령은 이 디렉터리에서 실행한다.

```sh
python3 run.py --only structure
python3 run.py --only cases --random 300
python3 run.py --only mutants --random 300
python3 run.py --only perf --rounds 3
```

판정기는 기본적으로 `LAIR_REPO` 또는 `~/Projects/lair`에서 `git show 03f76602a:<path>`로 원본을 읽는다. `--lair-copy DIR`는 `src/backend/request-budget.ts`와 `src/shared/request-budget.ts`가 든 디렉터리를 받는다. 두 고정 파일을 직접 담은 `_wk`도 이 옵션으로 사용할 수 있다. LLVM 링크는 `tests/llvm_lto.py`의 `bench_link_args`를 이용한다.

| 옵션 | 의미 |
| --- | --- |
| `--only cases\|mutants\|structure\|perf` | 원본 대조, 돌연변이, 선언 순서 비교, 성능 스모크 중 선택. 기본값은 `cases` |
| `--seed N` | 난수 시드. 기본값 1 |
| `--random N` | 경계 사례에 추가할 난수 묶음 수. 묶음마다 7개 사례. 기본값 300 |
| `--rounds N` | 성능 측정 반복 횟수. 기본값 3 |
| `--lair-copy DIR` | 고정 원본 파일이 포함된 디렉터리 |
| `PRUVC_RS`, `RUSTC`, `CLANG` | 도구 경로 지정 |

## 함수·자료형 대응

| Lair 구간 | 공통 함수 | 공통 자료형 |
| --- | --- | --- |
| 176–242 | `is_halted`, `attach`, `user_message_step`, `reopen_ok`, `close`, `size_times`, `opened_unlimited`, `opened_limits` | `BState`, `AttachStep`, `UserStep`, `Origin`, `End`, `Closed`, `Unit`, `Size`, `Limits` |
| 248–278 | `charge_verdict`, `charged`, `note_failure`, `note_tool` | `Budget`, `Used`, `Charge`, `ChargeVerdict`, `Counter` |
| 312–372 | `clock_step`, `arm_step`, `fire_step`, `settle_added` | `Run`, `ClockStep`, `ArmStep`, `FireStep` |
| 381–478 | `halt_ok`, `close_ok`, `max_limit`, `raised`, `raise_resettle`, `extended_limits`, `decide_step` | `Limits`, `Unit`, `Size`, `Choice`, `Decide` |
| 145–154, 480–518 | `space_at`, `text_span`, `valid_text`, `utf16_at_most_300`, `valid_lines`, `same`, `verify_status`, `card_state`, `check_card`, `has_card` | `Targets`, `Verify`, `Span`, `CardErr` |

카운터와 시간 상한은 고정 폭 정수이며 벡터 길이와 위치는 `usize`다. 손 Rust는 UTF-8을 `u8` 바이트와 `usize` 위치로 순회한다(LMAPHE-S1). 카드의 300자 제한은 JS와 같은 UTF-16 코드 단위다. `text_span`이 반환한 바이트 범위는 검증을 통과한 카드의 산출물, 완료 조건, 확인 항목 레이블 및 충돌 문구를 잘라낼 때 사용한다. 대상의 `note`는 원문 길이로 검사하고 공백을 유지한다. 호스트가 카드의 나머지 필드, 선택 필드의 원래 존재 여부, 작성자 및 갱신 시간을 조립한다.

### 의도, 버그, 구현상의 표현

- 상한에 정확히 도달하는 차감을 허용한다. 초과 시 고정 카운터 순서의 첫 항목을 돌려주고 모든 차감을 보류한다. 무제한에서도 사용량과 재시도를 기록한다.
- 예약의 예산 교체는 후속 표시를 넘기는 동작을 생략한다. 시계가 역행하면 정산량은 0이다. 이미 무제한인 예산에도 유한 크기 증액으로 표시 상한이 커질 수 있다. 세 동작 모두 고정 원본을 따른다.
- 비교 중 원본의 버그로 판정한 동작은 없었다. 런타임 객체의 필드 존재 여부를 타입과 분리하기 어려운 경우 호스트가 검증 입력으로 정규화한다. 잘못된 정수 대상 수는 타입 경계에서 거부 대상으로 표시한다. 유효 UTF-8로 표현 가능한 텍스트를 입력으로 받는다.
- 현재 예산의 ID 일치 검사, 찾지 못한 예산의 차감 통과, 시계 및 타이머 소유권, 저장, 실제 정지, 보류 이동, 자동 이어가기, 복구, 카드 오류 문구는 호스트 몫이다. 문구 구현은 `budgettext`에 있다.

성능 스모크는 미리 만든 입력으로 각 셀을 백만 회 실행한다. 차감은 약 8회당 한 번 상한을 초과하고, 시계는 1~64개의 실행을 훑으며, 작업 카드는 완료 조건과 확인 항목을 5개씩 검사한다. 각 라운드에서 실행 순서를 바꾸고 셀별 시간과 프로세스 최대 RSS를 기록한다. RSS는 셀을 합친 프로세스 값이다.

### 로컬 검증

기본 시드에서 rs/rust와 rs/llvm 각각 2,723개 사례가 원본과 일치했다. 선언 57개를 비교해 차이 0건을 확인했고, 돌연변이 10개를 모두 증명 단계에서 검출했다.

아래는 macOS arm64에서 3라운드로 측정한 셀별 중앙값(ns/호출)과 라운드 중 가장 큰 RSS(바이트)다. macOS에서는 별도 샘플러의 `getrusage`로 RSS를 읽었다. Linux 경로는 `/usr/bin/time -v`를 사용한다.

| 구현 | 차감 | 시계 | 증액 | 카드 | 정산·타이머 | 최대 RSS |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| hand Rust | 6.14 | 12.40 | 2.28 | 120.89 | 0.52 | 1,867,776 |
| rs/rust | 7.23 | 22.52 | 2.59 | 131.60 | 0.63 | 1,867,776 |
| rs/llvm | 7.68 | 12.01 | 2.19 | 177.33 | 0.64 | 2,015,232 |

