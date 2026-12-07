# LMAP-RW 작업 기록

Pruv 베이스는 `2c2849ce`이고 `aa71c72f`를 포함해. Lair 핀은 `c324aeda`로 제공된 복사본의 43–66, 90–93, 100–124, 132–150, 153–157행이야.

## Step 0

- 탭별 `Map`에서 읽고 쓰던 기록은 값으로 주고받아. 탭 닫기와 기록 저장·삭제는 호출부가 맡아.
- `Set<number>`는 삽입 순서를 유지하는 `Vec<i64>`로 바꾸고 기존 값은 선형 검색으로 확인해. 단계 수는 `u32`로 유지해.
- 소유자와 공유 세션의 선택, 세션 ID 비교, 실제 턴과 목록 조회, 날짜 파싱은 호스트 사실로 받아. 파싱 불가 값은 `Option<i64>::None`으로 넘겨. 현재 시각은 `i64` 인자야.
- 문자열 비교에서 얻은 동작 종류를 열거형으로 돌려줘. 번역과 표시 문자열 조합은 호스트에 둬(LMAPIW-P1).
- 표시 중이라는 결과와 탭 기록을 함께 돌려줘. 기록이 없는 결과는 호스트에서 탭 기록을 삭제하게 해.

## 동작 구분

| 분류 | 유지한 동작 |
| --- | --- |
| 의도 | 사람 차례, 직접 조작, 넘겨받기에서 기록을 지워. 같은 실행 중인 턴은 호출 사이에 표시와 시작 시각을 유지해. |
| 의도 | 같은 세션의 동작만 사용해. 현재 동작 단계, 완료 동작 단계, 관측한 고유 동작 수 순으로 선택해. 오래된 완료 동작의 단계는 같은 턴 기록이 있을 때 쓸 수 있어. |
| 원본의 경계 동작 | 목록만 실행 중일 때 키는 리터럴 `listed`야. 활동 중이어도 실행 중인 요청이 없으면 직전 기록을 재사용하지 않아. 60초는 초로 표시하고 61초부터 분·초를 써. |
| 버그 수정 | 의도적으로 수정한 원본 동작은 없어. |

DOM, 막대 타이머, `barHostOf`, 중지 요청, 스냅샷 조회와 실제 다중 탭 저장소는 호스트 범위이며 포트 케이스는 각각 0건이야. 판정기에 원본의 단일 탭 `Map`을 둬서 상태 전이를 검증해. 작업 결과의 세션 ID와 현재 동작 객체는 호스트 입력에서 사용하므로 별도 결과 필드로 돌려주지 않아. 시계 계약은 밀리초 각각 ±4×10¹⁵ 범위야. 작업 진입점의 이전 기록은 동작 번호 200개 이하를 받아. 판정 시퀀스는 1–200회야.

## 컴파일러 진단과 호출 경계

| 진단 | 반영 |
| --- | --- |
| `parse/syntax` · `` `ref` takes an array, str or struct type `` | `contains`의 벡터는 기본 읽기 인자로 빌려. |
| `type/small_int_unsupported` · `non-i64 integer enum payloads other than u64 require P11` | 단계 값의 존재 여부는 `bool` 필드에, 값은 `u32` 필드에 둬. |
| `type/entry_signature` · `host entry crate::agent_work cannot have the type Option<crate::AgentRun> in parameter prev` | 진입점은 이전 기록과 존재 여부를 받아. Rust의 `Option<AgentRun>` 변환은 하네스에서 해. |
| `type/entry_signature` · `host entry crate::agent_work cannot have the type crate::WorkStep in the result` 및 `host entry crate::agent_work cannot have the type crate::WorkOut in the result` | R-6p-21 경계에서 소유 레코드가 든 열거형과 직접 중첩 레코드를 거부했어. `WorkOut.run: Option<AgentRun>`으로 표시와 기록의 유무를 표현해. |
| LLVM · `'%t31' defined with type '%pruv_t_AgentRun = type { { ptr, i64, i64 }, i64, { ptr, i64, i64 } }' but expected 'ptr'` | `PriorRun.run: Option<AgentRun>`을 매치해 소유 바인더를 이동할 때 잘못된 IR을 생성했어. 이전 기록을 `take previous: AgentRun`과 `has_prev: bool`로 받는 형태를 사용해. 반환된 LLVM 기록은 LLVM 소유 형식 그대로 다음 호출에 넘겨. |
| `type/foreign_move` · `a field moved out must be reassigned by the next statement` 및 `type/type_mismatch` · `expected str, found String` | 입력 레코드의 문자열 필드를 빌려 비교해. 새 기록이 필요할 때 `str` 인자로 빌려 소유 문자열을 만들어. |
| `verify/ensures` · `cannot prove postcondition (line 86) in crate::agent_work` | 꺼짐 결과를 만드는 함수에 기록이 없다는 후조건을 추가했어. |
| `verify/call_requires` · `cannot prove precondition of vec_push (catalog) in crate::agent_work` | 판정 범위에 맞춰 직전 기록의 동작 번호 개수를 제한했어. |

단계 우선순위와 시퀀스 전체의 중복 제거는 판정기에서 확인해. 작업 계약은 차단 조건과 활성 조건의 기록 유무를 다뤄. 각 동작 열거형의 일부 분류 경계는 계약에서 확인하고 전체 테이블은 원문 오라클과 비교해(LMAPKF-C1).

## 성능 스모크

| 셀 | 호출 수/라운드 | rs/rust 시간·할당·최대 RSS | rs/llvm 시간·할당·최대 RSS |
| --- | --- | --- | --- |
| agent_work S | 길이 1·10·50·100·200의 시퀀스 | 미측정 | 미측정 |
| done_op M | 100,000 | 미측정 | 미측정 |
| now_op M | 100,000 | 미측정 | 미측정 |
| clock tiny | 200 | 미측정 | 미측정 |

Mac에서 perf를 실행하지 않았어. 비율이 있는 셀은 아직 없어. LLVM 소유 레코드 호출(LMAPJP-P1)과 작은 시계 호출(LMAPJE-P1)의 비용을 포함해 성능 게이트는 PC 측정 전까지 보류야. 벤치 임시 파일에는 폴더 안의 스크래치 디렉터리를 썼어. `/tmp`에 생성된 파일은 없어.

RUST_SHAPE_RESET §8 기록용 · agentbar의 순수 계산을 포트했고, 탭별 순차 호출을 두 백엔드에서 판정해. 소유 기록의 입출력 ABI 차이는 하네스에서 변환해.

## 검증 결과

- 복사본에서 `cargo build --offline --release --manifest-path pruvc-rs/Cargo.toml`로 컴파일러를 빌드했어. 산출물과 임시 파일은 이 벤치 폴더 안에 뒀어. `rust-objcopy`는 `Library not loaded: @rpath/libLLVM.dylib`로 디버그 정보 제거에 실패했지만 컴파일러 빌드와 실행은 성공했어.
- 벤치 폴더에서 `python3 run.py cases --lair-copy .build/lair`를 실행했어. `PRUVC_RS`는 `.build/release/pruvc`의 절대 경로, `RUSTC`는 `~/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc`, `CLANG`은 `/opt/homebrew/opt/llvm@22/bin/clang`을 줬어. `.build/lair`는 제공된 원문을 `--lair-copy` 구조에 맞춰 넣은 임시 복사본이야.
- rs/rust와 rs/llvm 각각 손 Rust 6,535건과 Pruv 6,535건을 비교해 차이 0건이었어. 작업 시퀀스 412개에 4,390회 호출이 있고 나머지는 완료 동작 512건, 현재 동작 534건, 세션 범위 레이블 37건, 시계 1,062건이야. rs/llvm은 `llvm_lto.bench_link_args`로 LLVM 23 ThinLTO를 썼어.
- Lair 원본 체크아웃의 Git 객체와 독립 대조는 하지 않았어. 제공된 핀 원문과 JSON의 줄 대조는 판정기에서 통과했어.

### 변이

같은 컴파일러로 `python3 run.py mutants`를 실행해 25개 모두 검출했어. 후조건 증명 10개, 원문 판정과의 차이 15개야. 판정 차이 수는 호출 단위야.

| 변이 | 검출 |
| --- | --- |
| `done_network_other` | 후조건 증명 실패 |
| `now_console_read` | 후조건 증명 실패 |
| `now_open_other` | 판정 차이 13건 |
| `label_accepts_foreign_session` | 후조건 증명 실패 |
| `ignore_no_session` | 후조건 증명 실패 |
| `ignore_handoff` | 후조건 증명 실패 |
| `ignore_user_turn` | 후조건 증명 실패 |
| `ignore_takeover` | 후조건 증명 실패 |
| `ignore_listed_status` | 판정 차이 118건 |
| `listed_has_empty_key` | 판정 차이 126건 |
| `reuse_other_turn` | 판정 차이 894건 |
| `reuse_when_stopped` | 판정 차이 12건 |
| `discard_old_start` | 판정 차이 523건 |
| `discard_parsed_start` | 판정 차이 1123건 |
| `strict_since_start` | 판정 차이 371건 |
| `accept_foreign_op` | 판정 차이 495건 |
| `accept_foreign_now` | 판정 차이 434건 |
| `flicker_between_calls` | 판정 차이 163건 |
| `duplicate_seqs` | 판정 차이 20건 |
| `ignore_stale_op_step` | 판정 차이 17건 |
| `ignore_now_step` | 판정 차이 289건 |
| `ignore_now_fallback` | 판정 차이 78건 |
| `minutes_at_sixty` | 후조건 증명 실패 |
| `round_clock_up` | 후조건 증명 실패 |
| `zero_minute_remainder` | 후조건 증명 실패 |

## 성능 스모크 (PC Linux, 9 rounds, max RSS) — 위 "미측정" 표를 대체해
| 셀 | 백엔드 | 시간 hand/port ns | 할당 hand/port | RSS KiB hand/port | 시간비 | 할당비 | RSS비 |
|---|---|---|---|---|---|---|---|
| agent_work | rs/rust | 126403 / 164133 | 3447 / 3492 | 1920 / 1920 | 1.298490x | 1.013055x | 1.000000x |
| done_op | rs/rust | 2389783 / 2290297 | 0 / 0 | 1920 / 1920 | 0.958370x | 1.000000x | 1.000000x |
| now_op | rs/rust | 2189571 / 1575491 | 0 / 0 | 1920 / 1920 | 0.719543x | 1.000000x | 1.000000x |
| clock | rs/rust | 4326 / 3847 | 0 / 0 | 1920 / 1920 | 0.889274x | 1.000000x | 1.000000x |
| agent_work | rs/llvm | 124612 / 374635 | 3447 / 3492 | 1920 / 1920 | 3.006412x | 1.013055x | 1.000000x |
| done_op | rs/llvm | 1838586 / 1561943 | 0 / 0 | 1920 / 1920 | 0.849535x | 1.000000x | 1.000000x |
| now_op | rs/llvm | 2493401 / 1560002 | 0 / 0 | 1920 / 1920 | 0.625652x | 1.000000x | 1.000000x |
| clock | rs/llvm | 5702 / 4025 | 0 / 0 | 1920 / 1920 | 0.705893x | 1.000000x | 1.000000x |

rs/llvm 큰 셀의 원인은 미확정이야: agent_work rs/llvm 3.0x(시간), rs/rust 1.30x. 할당 +45건(1.013x)은 양 백엔드 같아. 원인 미확정 (LMAPJP-P1 소유 레코드 ABI 계열).
