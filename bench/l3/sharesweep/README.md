# sharesweep (LMAP-MO)

Lair `b7af0679`의 `src/backend/share-store.ts`에서 메타데이터 검증, 만료 및 세션 유무 판정, 목록 필터와 정렬, 만료 시각 계산, 기동 시 정리할 파일명 판정을 옮겼다. Pruv와 수기 Rust는 같은 함수 순서와 안정 삽입 정렬을 사용한다. 시각은 정수 밀리초이며 플래그는 0이 거짓이다.

## 실행

```sh
python3 bench/l3/sharesweep/run.py --lair-copy bench/l3/sharesweep/lair-copy
```

`--lair-copy`에는 해당 커밋의 `src/backend/share-store.ts`와 `src/shared/share-format.ts`가 들어 있는 경로를 넘긴다. 생략하면 판정기가 로컬 `~/Projects/lair`에서 해당 커밋을 읽는다. Node의 TypeScript 타입 제거 기능과 기존 `pruvc-rs` 바이너리, Rust 및 LLVM 링크 도구가 필요하다. `--only structure|cases|hand|mutants|perf`와 `--backend rust|llvm`으로 실행 범위를 좁힐 수 있다.

판정기는 실제 `ShareStore`의 `open`, `sweep`, `list`, `create` 및 내부 `validMeta`를 실행한다. 기동과 정리에는 메모리 파일시스템, 고정 시계, 테스트용 세션 조회를 사용한다. 목록 순서는 실제 `Array.sort` 비교 함수의 `localeCompare` 결과를 재현하도록 시각을 정규 ISO 문자열로, ID 순위를 문자열로 대응시킨다. 순위가 같은 입력은 정렬 안정성을 확인한다. 파일명 정리는 실제 필터식을 따로 실행해 각 플래그를 독립적으로 검사한다. 약 `2^53`까지 확장된 정수 범위는 JS `Date`의 표현 한계를 넘으므로 원본 산술식을 `BigInt`로 평가한다.

## 계약과 측정 범위

`list_order` 계약은 결과 길이와 인덱스 범위를 증명한다. 순열 여부, 정렬 순서, 안정성은 Node 판정기로 확인하며 증명 계약에는 포함하지 않았다. 정수 시각 정렬은 정규 ISO 문자열과의 대응을 전제로 하며 임의의 `createdAt` 문자열은 범위 밖이다.

성능 스모크는 난수 입력 20,000개를 정렬하는 `list_order_L`과 정수 판정 두 셀을 rs/rust 및 rs/llvm에서 측정한다. 비율은 Pruv 경과 시간을 수기 Rust 경과 시간으로 나눈 값이며, 기본값은 교대로 실행한 5라운드의 중앙값이다. Linux에서 `SHARESWEEP_PC_LINUX=1`을 지정하면 결과에 `(smoke, PC Linux, owed to REMEAS-n)`이 표시된다.
