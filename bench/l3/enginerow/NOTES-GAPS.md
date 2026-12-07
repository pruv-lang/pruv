# Step 0 — TS 표현과 포트 타입

- UTF-16. 호스트가 명령 문자열의 truthiness를 판정한다. 빈 문자열과 nullish 값은 구별한다.
- 문자열 유니언. 판 비교, 업데이트 주체, 배치 상태와 복사 출처는 enum으로 옮긴다. 명시 비교 태그는 Option으로 표현한다.
- JSON 형태의 스냅숏. 호스트가 선택적 경로를 읽고 값 전달 facts struct, bool, enum, 배치 벡터로 바꾼다.
- i18n. 배치 결과는 다섯 u32 카운터로 반환하고 호스트는 양수 항목만 현지화해 구분자로 잇는다.
- 정렬 비교자. 대상 로직의 배치 출력 순서는 고정이다.
- Date.now. 대상 판정은 시계를 읽지 않는다.

## 동작 분류

- 의도. 최신 정보가 없으면 Unknown이며, 있으면 명시 태그가 newer보다 우선한다. 경로 조건, 스위치 가드, 자동 업데이트와 메뉴 가드, 배치 집계를 보존한다.
- 보존한 구현상 경계 동작. 가이드 테이블 명령이 빈 문자열이면 TS의 `??`가 대체 명령을 고르지 않는다. 가이드와 앱 분기에서 수동 명령으로 내려가지 않는다. 자동 업데이트 포함은 명시적인 false만 제외한다.
- 알려진 차이 없음. Node judge가 고정 TS를 실행해 빈 문자열, 누락 값, 분기 우선순위 및 배치 출력 순서를 검사한다.
- 미포팅. otherComputer / providerLabel의 WHATWG URL 처리(LMAPBE-G1)는 0건. DOM, IPC, i18n, 타이머는 호스트 범위다.

## 컴파일러 제약

| 이슈 | 확인한 진단과 처리 |
|---|---|
| R-6p-21 / GAPFIX-7 | Rust에서 직접 `Vec<State>` 인자를 선언하면 `type/entry_signature`가 발생한다. enum 필드를 가진 `Item`으로 감싼 `take states: Vec<Item>`는 Rust에서 소유 벡터 인자로 컴파일된다. |
| LLVM 소유 컬렉션 공개 ABI · GAPS 후보 | 동일한 `Vec<Item>`에서 `codegen/unsupported_type`이 발생한다. 메시지는 `host entry crate::batch_summary has owned collections in its signature, which have no C ABI`다. 정확히 이 진단이 발생할 때 runner는 배치 선언 구간을 제외하고 나머지 엔트리를 LLVM으로 재빌드한다. 배치 430건은 LLVM 실행에서 hand-only다. |
| `Vec<u32>` 대체안 · GAPS 후보 | LLVM 프로브에서 `parse/small_int_unsupported`, `u32: non-i64 integer and [u16] type arguments require P11`로 거부됐다. 따라서 벡터 태그 대체안을 적용하지 않고 두 소스의 `Vec<Item>` 형태를 유지했다. |
| `CopyKind::None` 파싱 · GAPS 후보 | enum 선언에서 `parse/syntax`, `expected identifier, found 'None'`이 발생해 양쪽 구현에서 `CopyKind::NoCommand`를 사용한다. |

## 로컬 검증

macOS arm64에서 지정한 release pruvc와 고정 Lair 소스로 `cases --lair-copy`, `mutants --lair-copy`, `perf --rounds 7`을 실행했다. LLVM 스칼라 엔트리는 LLVM 23 ThinLTO로 링크했다.

| 백엔드 | hand | Pruv | hand-only | 불일치 |
|---|---:|---:|---:|---:|
| rs/rust | 2,246 | 2,246 | 0 | 0 |
| rs/llvm | 2,246 | 1,816 | 430 | 0 |

케이스는 compare 20, path 8, switch 32, auto 28, batch 430, menu 1,728건이다. Rust 변이 18개 중 17개는 케이스 불일치, 1개는 사후조건 검증으로 검출했다.

## 성능 스모크

7회 반복의 중앙 표본에서 계산한 Pruv/hand 비율이다. 괄호 안 할당 횟수는 hand/Pruv 순서다. LMAPJE-P1 / LMAPJP-P1은 tiny 엔트리와 객체 경계를 넘는 호출 비용에 관한 참고 이슈다. 단일 로컬 스모크 표본으로 성능 회귀를 판정하지 않는다.

| 셀 | rs/rust 시간 | rs/rust 할당 | rs/llvm 시간 | rs/llvm 할당 |
|---|---:|---:|---:|---:|
| switch_state M | 1.023x | 1.000x (0/0) | 0.651x | 1.000x (0/0) |
| batch_summary S | 1.135x | 1.000x (96,969/96,969) | hand 4,617,625 ns | hand 96,969 |
| menu_state M | 1.078x | 1.000x (0/0) | 1.127x | 1.000x (0/0) |
| path_needed tiny | 0.422x | 1.000x (0/0) | 1.001x | 1.000x (0/0) |
| compare_of M | 0.802x | 1.000x (0/0) | 1.087x | 1.000x (0/0) |

PC Linux의 `linuxrun.sh`와 GNU `/usr/bin/time -v` 최대 RSS 측정은 미실행이다.
