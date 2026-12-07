# LMAP-RU 검증 노트

Pruv 작업 복사본은 `2c2849ce`를 기준으로 했고, 로컬 `main`에 `aa71c72f`가 포함된 것을 확인했어. 검증은 기존 `pruvc-rs/target/release/pruvc` 바이너리로 했어. 이 복사본에서 컴파일러를 다시 빌드하거나 바이너리의 소스 커밋을 독립적으로 확인하지는 않았어. 오라클의 원본 파일은 Lair `c324aeda`의 `git show` 출력과 바이트 단위로 일치했어.

## Step 0

- JS 전역 `Map`의 교체를 `Stale` 또는 `Keep` 인덱스 벡터로 표현했어. 마지막 인덱스를 맵에 기록하고 첫 등장 순서대로 읽어.
- JS `Set`의 포함 여부와 순서를 로컬 집합과 결과 벡터로 옮겼어. 접두사 검사는 UTF-8 바이트를 비교하고, 결과를 만들 때까지 ID 뒷부분을 빌려 써.
- 호스트가 스냅샷 모양과 판 번호를 검증하고, 조회한 이미지 존재 여부를 넘겨. 판 번호 테스트는 JS 정수의 정확한 표현 범위 안에서 했어.
- **의도**: 같은 판 재구성, 호스트와 이미지 필터, 중복 키의 마지막 값과 첫 위치, 확인 목록이 빈 경우 세트 정리 생략.
- **버그**: 확인된 동작 차이 없음.
- **우연**: 정리 후보는 JS 집합의 삽입 순서도 유지해. 세션과 세트의 비동기 요청 완료 순서는 호스트 쪽에 있어.

## 진단

| 실제 진단 | 반영 |
| --- | --- |
| `parse/syntax` — `expected ':' but found '<'` | enum 선언의 페이로드에 필드 이름을 붙였어. |
| `parse/small_int_unsupported` — `u32: non-i64 integer and [u16] type arguments require P11` | 결과 벡터의 Pruv 인덱스를 `i64`로 표현했어. 손 Rust는 `usize`를 사용하고 하네스가 비교 형식을 맞춰. |
| `parse/syntax` — `expected ',' but found ':'` | 이름이 붙은 enum 페이로드를 생성할 때 위치 인자 문법을 사용했어. |
| `type/borrow_signature` — `borrowed type or from-list is not allowed here` | 입력에서 빌리지 않는 리터럴 접두사를 반환하는 함수 대신 접두사 리터럴을 직접 전달했어. |
| `type/old_argument` — `the operand of old must be the name of an inout parameter of this function` | 집합 채우기 계약에 시작 길이를 명시했어. |
| `type/shadow` — `start is already defined; shadowing is not allowed` | 시작 길이 파라미터와 같은 이름의 지역 변수를 제거했어. |
| `type/type_mismatch` — `expected i64, found usize` | 시작 길이와 더하는 증명식에서 인덱스를 명시적으로 변환했어. |
| `type/foreign_owned_type` — `a Vec<String> element must be a direct borrowed text argument` | 원소를 `str` 복사 함수에 직접 넘겼어. |
| `codegen/unsupported_type` — `crate::insert_ids has an inout collection parameter, which needs the Rust backend` | 집합을 소유권으로 넘기고 다시 반환해 두 백엔드에서 같은 결정을 실행해. |

R-6e-27에 따라 공개 엔트리에서 집합을 받거나 반환하지 않아. `receive`는 벡터가 들어 있는 enum 결과를 두 백엔드에서 사용해. LMAPKG-G1 및 LMAPJE-P1 / LMAPJP-P1 관련 성능 영향은 이 실행에서 측정하지 않았어.

## 검증 범위

`cases`는 키 684, 배경 조회 686, 수신 690, ID 668, 대화 차집합 667, 세트 차집합 668건이야. rs/rust와 rs/llvm 모두 각각 4,063건에서 손 Rust와 Pruv의 차이가 0건이었어. DOM/CSS, 웹 여부 및 호스트 결정, IPC, 스냅샷 유효성 검사, 비동기 스냅샷 완전성·차분·호스트 변경 검사, 첫 수신까지 보류하는 흐름의 독립 케이스는 각각 0건이야. 차집합 오라클은 완료된 호스트 응답을 스텁으로 넣어 원본 정리 함수에 전달해.

| 성능 셀 | 시간 | 할당 횟수 | 최대 RSS |
| --- | --- | --- | --- |
| key, has (작은 입력) | 미측정 | 미측정 | 미측정 |
| receive, ids, gone, sets (0–2,000개) | 미측정 | 미측정 | 미측정 |

공통 지침에 따라 Mac에서는 성능 스모크를 실행하지 않았어. 아직 모든 셀의 성능 게이트와 1.0x 초과 비율이 미확인이야. 작업 임시 파일은 벤치 폴더 안에 뒀어. 시스템이 시도한 `/tmp/xcrun_db-*` 생성은 권한 경계에서 거부됐어.

## 변이 검증 (rs/rust)

21개 모두 원본 오라클과 비교한 케이스에서 검출됐어. 아래는 변이별 차이 건수야.

- `key_wrong_set` — 340건
- `key_wrong_session` — 344건
- `key_drops_id` — 789건
- `has_none` — 170건
- `has_empty` — 16건
- `has_ignores_image` — 163건
- `receive_rejects_equal` — 234건
- `receive_accepts_old` — 456건
- `receive_ignores_host` — 223건
- `receive_ignores_image` — 149건
- `receive_accepts_empty_host` — 196건
- `receive_first_wins` — 70건
- `receive_last_position` — 52건
- `ids_swaps_kind` — 592건
- `ids_keeps_prefix` — 527건
- `ids_drops_exact_prefix` — 161건
- `ids_ignores_last_prefix_byte` — 250건
- `gone_ignores_live` — 579건
- `sets_ignores_confirmed` — 439건
- `sets_ignores_listed` — 402건
- `sets_ignores_empty_confirmation` — 24건

## 성능 스모크 (PC Linux, 9 rounds, max RSS) — 위 "미측정" 표를 대체해
| 셀 | 백엔드 | 시간 hand/port ns | 할당 hand/port | RSS KiB hand/port | 시간비 | 할당비 | RSS비 |
|---|---|---|---|---|---|---|---|
| key | rs/rust | 2.68825e+06 / 2.63382e+06 | 200000 / 200000 | 1920 / 1920 | 0.980x | 1.000x | 1.000x |
| has | rs/rust | 737594 / 769454 | 0 / 0 | 1920 / 1920 | 1.043x | 1.000x | 1.000x |
| receive | rs/rust | 3.88996e+07 / 4.13242e+07 | 972900 / 972900 | 2880 / 2880 | 1.062x | 1.000x | 1.000x |
| ids | rs/rust | 8.36476e+06 / 8.21464e+06 | 138100 / 138100 | 2240 / 2240 | 0.982x | 1.000x | 1.000x |
| gone | rs/rust | 2.20691e+07 / 3.07018e+07 | 667000 / 669700 | 2560 / 2560 | 1.391x | 1.004x | 1.000x |
| sets | rs/rust | 2.84436e+07 / 3.55345e+07 | 865900 / 868600 | 2720 / 2720 | 1.249x | 1.003x | 1.000x |
| key | rs/llvm | 2.66272e+06 / 3.22417e+06 | 200000 / 200000 | 1920 / 1920 | 1.211x | 1.000x | 1.000x |
| has | rs/llvm | 762161 / 764006 | 0 / 0 | 1920 / 1920 | 1.002x | 1.000x | 1.000x |
| receive | rs/llvm | 3.79663e+07 / 1.56015e+09 | 972900 / 964308 | 2880 / 3064 | 41.093x | 0.991x | 1.064x |
| ids | rs/llvm | 7.99147e+06 / 1.69891e+07 | 138100 / 137204 | 2240 / 2400 | 2.126x | 0.994x | 1.071x |
| gone | rs/llvm | 2.26366e+07 / 5.11664e+07 | 667000 / 539263 | 2560 / 2876 | 2.260x | 0.808x | 1.123x |
| sets | rs/llvm | 2.87537e+07 / 5.64653e+07 | 865900 / 471435 | 2720 / 3012 | 1.964x | 0.544x | 1.107x |

rs/llvm 큰 셀의 원인은 미확정이야: receive rs/llvm 41x는 원인을 못 찾았어. LLVM 맵 해시(`pruv_u16_key_hash`/`map_home`)는 충돌 구조가 아니고 선형 프로브·적재율 7/16이라 O(n²) 설계는 아니야. 의심: 레코드 벡터 `Vec<TargetItem>` ABI/`vec_get` 경계 (LMAPJP-P1 계열). 프로파일 필요.
