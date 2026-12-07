# 직접 위임 입력값 벤치

Lair `13c1c163`의 `src/renderer/direct-delegation.ts`에서 직접 위임의 기본 시간, 저장 기록 복원, 열기 차단, 엔진 준비 여부, 계정 모델 선택, 모드 변경을 옮겼다. DOM, 번역, 세션과 엔진 조회, IPC, ID 생성, 역할 기본 모드 결정, 엔진 모드 지원 조회는 호스트에 있다. 모드 변경에는 확정된 모드와 `supported`를 전달한다. 엔진 정보가 없으면 호스트가 준비 여부를 false로 판정한다.

| 엔트리 | 주요 타입 | 성능 셀 |
| --- | --- | --- |
| `prefill_of` | `StoredDelegation → Prefill`, `Option<Requested/Direct/Target>` | M, 분기 혼합 256건 |
| `models_of` | 선택 계정 ID, `AccountModels { id, models: Vec<String> }`, `Vec<String>` 결과 | S, 계정 0~8개 및 모델 0~64개 |
| `mode_changed` | `Target`, `WorkerMode`, `ModeChange` | tiny |
| `open_block` | `BlockFacts → Option<OpenBlock>` | tiny |
| `engine_ready` | `EngineFacts { state: EngineState, install: Option<Install>, … }` | tiny |
| `timeout_default` | `WorkerMode → i64` | tiny |

Rust는 문자열 비교에 `&str`을 쓰고 계정과 모델을 슬라이스로 읽는다. 바이트·위치 순회는 `u8/usize` 단위이며 제한 시간 값에 `i64`를 쓴다. Pruv는 R-6p-21의 Option 필드에 선택 열거형을 담기 위해 단일 열거형 필드 레코드를 사용한다. Pruv의 모드 변경 결과는 R-6p-21 적용 과정에서 직접 중첩한 `Target`이 거부되어 대상 필드를 바로 담는다. 바인딩이 Rust의 중첩 `ModeChange`로 복원한다. 시간은 LMAPRO-G1에 따라 `Option<i64>` 필드다. 모델 결과의 문자열 원소에 대한 사후조건은 컴파일러가 거부하므로, Pruv는 필터의 루프 불변식과 결과 길이 조건을 증명하고 judge는 전체 모델 목록을 비교한다. 설치 상태는 `cmdgate`의 `install_busy` 판정을 따르며, 설치 존재는 `Option<Install>`로, action/phase 비교 결과는 bool 필드로 받는다.

## 원문과 벤치 규칙

`lair.ts`는 고정된 소스 발췌이고, `engine-label.ts`는 `cmdgate`에서 사용한 설치 판정의 18~21행이다. judge는 원문과 `spec.ts`에 호스트 사실과 시간 상수(쓰기 30, 확인 30, 기타 15분)를 주입해 각각 실행한다. `run.py`는 제공된 1~160행에서 선택 범위를 행별 검증하고 규칙 변경도 확인한다.

- 모드 변경 시 `spec.ts`는 미지원 엔진의 `speed`도 지운다. 빈 문자열 엔진도 명시값으로 처리한다.
- 계정 조회 시 `spec.ts`는 빈 문자열 ID가 명시되면 일치 계정을 찾는다. `default` 계정 ID는 기본 엔진 모델을 선택하며 결과에서 `default` 모델 ID는 제거한다.
- 원문과 규칙이 다른 경우 두 판정을 출력하고, Rust와 Pruv는 벤치 규칙에 맞춰 비교한다.

## 실행

Node의 `module.stripTypeScriptTypes`를 사용한다. Pruv 비교에는 빌드된 `pruvc-rs`와 Rust, Clang이 필요하다.

```sh
python3 run.py --only oracle
python3 run.py --only cases --lair-copy /path/to/lair-copy
python3 run.py --only mutants
python3 run.py --only perf
```

`--lair-copy`는 `src/renderer/direct-delegation.ts`를 포함한 복사본 루트다. `LAIR_REPO`를 지정하면 해당 저장소에서 고정 커밋을 읽는다. 둘 다 생략하면 동봉된 소스를 사용한다. 변이는 정상 기준선을 먼저 검증하고 각 변이의 증명 거부나 결과 차이를 기록한다. 성능은 각 셀을 hand, rs/rust, rs/llvm 별도 프로세스로 실행한다. 측정값은 반복당 중앙 시간, 할당 호출 수, Rust 할당기의 추가 피크 바이트, OS의 최대 RSS 원시값(Linux KiB, macOS 바이트)이다. 결과는 `work/`에 기록한다.

SRCRP-1 (2026-12-07): re-porting to `Option<WorkerMode>` / `Option<Role>` / `Option<ResolvedBy>` fields was tried and is blocked. An `Option<enum>` field in an entry record that also owns text is `type/entry_signature` on both back ends as a parameter (`record_on_path` accepts only i64 / bool / String / record Option payloads); it compiles only as a result record or in a record without owned fields. The single-enum-field wrapper records stay until that compiler gap is fixed (GAPS LMAPSC-G1, reopened).
