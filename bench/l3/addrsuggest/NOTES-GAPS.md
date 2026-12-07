# LMAP-RV 작업 기록

Pruv 기준 커밋은 `2c2849ce`, Lair 기준은 동봉된 `c324aeda` 스냅샷이야. 원본 체크아웃 접근과 외부 PC 실행은 이번 복사본 작업 범위 밖이었어. 스냅샷의 79–80, 154–158, 171–174, 252–287행을 실행 전에 대조해.

## Step 0

- TS의 추천 객체는 `SuggestKind`와 `u32` 원본 위치를 담은 레코드로 옮겼어. 로컬 후보의 묶음과 URL은 enum과 `Vec<String>`으로 표현해.
- 호스트가 현재 탭, 최근 북마크 순서, 기록 응답 유효성, i18n 라벨을 정해. 검색어의 trim과 Unicode 소문자화도 호스트에서 해.
- 필터와 맵 체인을 순회로 펴고, 집합은 함수 안에 두고 문자열 뷰를 키로 써. 추천에서 쓰는 로컬 집합과 전체 추천 URL 집합은 별개야.
- 검색 대상 문자열의 ASCII 대문자를 바이트 단위로 비교해. 임시 소문자 문자열 할당은 없어.

## 동작 분류

- 의도. 탭·북마크·기록·로컬 순서, 각 묶음 5개와 전체 12개 한도, 원문 URL 중복 제거를 유지했어. 후보 묶음은 필터 후 비어 있으면 빠져.
- 보존한 경계 동작. 표시 제한에 밀린 로컬 URL도 첫 로컬 묶음에 귀속되므로 다음 로컬 묶음에서 다시 나오지 않아. 빈 입력에서 최근 북마크 앞 5개의 중복을 빼면 자리가 남아도 여섯 번째에서 채우지 않아. 탭의 `about:blank` 검사는 원문으로 적용해.
- 알려진 차이 LMAPRB-P2. JS Unicode 소문자화와 ASCII 명세 판정이 달라지는 6건(C 4, G 1, S 1)은 명세 결과로 채점해. 악센트, 그리스어 문맥 시그마, 점 있는 대문자 I, 켈빈 기호가 들어 있어. 버그 수정으로 분류한 항목은 없어.
- 미포팅. DOM과 선택 인덱스, 타이머, IPC, UI 유무 판정, 레이블, 북마크 저장소, 기록 응답 키·세대 비교는 직접 실행한 사례가 0건이야. 호스트 사실을 주입해 선택 결과를 검사해.

## 컴파일러 제약

| 지점 | 진단과 처리 |
|---|---|
| 바이트 루프 | `type/type_mismatch`의 `expected usize, found i64`, `expected u8, found i64`에 맞춰 비교 피연산자와 바이트 읽기의 변환을 명시했어. |
| 루프 계약 | `type/foreign_contract`의 `vec_get cannot be called in a contract` 때문에 묶음 길이를 루프 전에 읽어 계약에서 사용해. |
| 빌린 레코드 필드 | `type/foreign_borrow`의 `a borrowed Vec<String> element needs a vector place`는 먼저 레코드를 `ref`로 잡아 해결했어. `string_to_str(tab.url)`에서 나온 `type/borrow_signature`의 `borrowed type or from-list is not allowed here`는 필드를 바로 전달해 해결했어. |
| 집합 갱신 | `type/inout_context`의 `the inout call may be skipped or repeated` 때문에 단락식 안의 삽입을 문장으로 분리했어. |
| R-6p-21 LLVM ABI | 일반 Rust 벡터를 생성 바인딩에 직접 넘기면 E0308 `expected &PruvOwned<CandList>, found &Vec<CandList>`가 나와. 결과에는 E0599 `no method named iter found for struct PruvOwned<T>`가 나와. 하네스에서만 `pruv_elements`와 `PruvOwned`로 입력을 만들고 `as_slice()`로 결과를 읽어. 공개 Pruv 자료형은 유지했어. |
| 집합 크기 증명 | `verify/call_requires`의 `cannot prove precondition of set_insert (catalog) in crate::candidate_groups`와 `cannot prove precondition of set_insert (catalog) in crate::suggest_groups`가 나왔어. 후보 집합의 카탈로그 한계(2^40)는 양쪽 구현에서 검사해. 추천의 로컬 집합은 처리한 원본 위치보다 커지지 않는다는 불변식으로 증명했어. |
| LMAPKF-C1 | `contains_ci` 계약은 빈 검색어와 길이 경계를 고정해. 그룹 엔트리 계약은 결과 상한과 빈 입력의 결과를 고정해. 적격 URL의 완전성과 순서는 사례 검사로 다뤄. |

## 검증

- `cargo build --release --offline`으로 복사본의 컴파일러를 빌드했어. `CARGO_TARGET_DIR`과 `TMPDIR`은 이 폴더의 임시 빌드 경로를 사용했어.
- `CLANG=/opt/homebrew/opt/llvm@22/bin/clang python3 bench/l3/addrsuggest/run.py cases`로 각 백엔드에서 손 Rust 3,638건과 Pruv 3,638건을 비교했어. rs/rust와 rs/llvm 모두 설명되지 않은 차이 0건이야. C 1,220건, G 1,205건, S 1,213건이고 그중 KD는 6건이야.
- 정식 컴파일러를 빌드하는 동안 개발용 코드 생성기의 `--no-verify`로 초기 3,635건도 대조했어. 두 백엔드에서 차이 0건이었어.

RUST_SHAPE_RESET §8 기록용. LMAP-RV는 enum과 레코드 벡터 형태를 유지했고, LLVM 네이티브 ABI 변환은 하네스에 뒀어. 두 백엔드 사례 통과, 성능 미측정이야.

## 변이 검사

`python3 bench/l3/addrsuggest/run.py mutants`를 rs/rust에서 실행했어. 25개 모두 검출했고, 3개는 증명 실패, 22개는 사례 결과 차이로 잡았어.

| 변이 | 검출 |
|---|---|
| `fold_never` | 증명 |
| `fold_a_missing` | 증명 |
| `fold_z_missing` | 증명 |
| `skip_last_start` | 사례 1287건 |
| `skip_first_start` | 사례 887건 |
| `candidate_all` | 사례 1089건 |
| `candidate_dedup_removed` | 사례 563건 |
| `candidate_empty_groups` | 사례 1123건 |
| `local_allow_exact` | 사례 693건 |
| `tab_no_shown_check` | 사례 116건 |
| `tab_empty_url` | 사례 43건 |
| `tab_blank_url` | 사례 64건 |
| `tab_without_url_match` | 사례 307건 |
| `tab_when_empty` | 사례 125건 |
| `tab_cap_four` | 사례 167건 |
| `bookmark_cap_four` | 사례 207건 |
| `bookmark_refill_recent` | 사례 19건 |
| `bookmark_without_title_match` | 사례 441건 |
| `history_when_empty` | 사례 100건 |
| `history_cap_four` | 사례 514건 |
| `total_eleven_history` | 사례 88건 |
| `total_eleven_local` | 사례 127건 |
| `local_cap_four` | 사례 86건 |
| `local_claim_after_cap` | 사례 36건 |
| `local_reset_source` | 사례 303건 |

## 스모크

| 셀 | rs/rust 시간·할당·최대 RSS | rs/llvm 시간·할당·최대 RSS |
|---|---|---|
| contains_ci M | 미측정 | 미측정 |
| candidate_groups M | 미측정 | 미측정 |
| suggest_groups M | 미측정 | 미측정 |

이 위임에서는 성능 스모크를 실행하지 않았어. 시간·할당·RSS의 1.0x 초과 여부도 미측정이야. LMAPHS-G1의 바이트 검색과 R-6e-27/R-6g9-22의 로컬 집합은 실제 포트에 썼고, 성능 게이트는 후속 측정 대상이야.

`/tmp`에 만든 파일은 없어. 컴파일과 하네스 임시 파일은 이 폴더 안에 만들고 검증 뒤 지웠어.

## 성능 스모크 (PC Linux, 9 rounds, max RSS) — 위 "미측정" 표를 대체해
| 셀 | 백엔드 | 시간 hand/port ns | 할당 hand/port | RSS KiB hand/port | 시간비 | 할당비 | RSS비 |
|---|---|---|---|---|---|---|---|
| contains_ci | rs/rust | 251144 / 299485 | 0 / 0 | 1920 / 1920 | 1.192x | 1.000x | 1.000x |
| candidate_groups | rs/rust | 2.70232e+07 / 2.57779e+07 | 298000 / 298000 | 2080 / 2080 | 0.954x | 1.000x | 1.000x |
| suggest_groups | rs/rust | 2.26247e+07 / 2.54727e+07 | 22000 / 22000 | 2240 / 2240 | 1.126x | 1.000x | 1.000x |
| contains_ci | rs/llvm | 238638 / 264481 | 0 / 0 | 2080 / 2080 | 1.108x | 1.000x | 1.000x |
| candidate_groups | rs/llvm | 2.68069e+07 / 1.84178e+08 | 298000 / 294003 | 2240 / 2240 | 6.871x | 0.987x | 1.000x |
| suggest_groups | rs/llvm | 2.22905e+07 / 2.69951e+10 | 22000 / 14004 | 2400 / 2400 | 1211.059x | 0.637x | 1.000x |

rs/llvm 큰 셀의 원인은 미확정이야: suggest_groups rs/llvm 1211x(27 s/라운드), candidate_groups 6.9x. 원인 미확정: ABI 래퍼에 `pruv_overlap` 102회·`owned_check` 16회(요소 쌍 검사로 O(n²) 가능성), 본문은 str_map 5곳. 프로파일 필요 (LMAPJP-P1 계열).
