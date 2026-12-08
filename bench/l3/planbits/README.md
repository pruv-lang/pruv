# PlanBits

Lair `6e0d8b40`의 실행 계획 카드와 동기화 설정에서 순수 결정 로직 6개를 비교한다. `run.py`는 `.lair/src/renderer/`의 TS 조각 8개를 SHA-256으로 확인하고, Node에서 원문을 실행한다. hand Rust와 Pruv의 rs/rust, rs/llvm 결과를 동일한 입력으로 대조한다.

Python 3, TypeScript 타입 제거를 지원하는 Node 22.18 이상, `rustc`, 빌드된 Rust `pruvc`, 그리고 LLVM용 `clang`이 필요하다. `PRUVC_RS`, `RUSTC`, `PRUV_CLANG`으로 실행 파일 경로를 지정할 수 있다. 링크 설정은 저장소의 `tests/llvm_lto.py`를 사용한다.

```sh
python3 run.py --lair-copy .lair
python3 run.py --lair-copy .lair --only cases
python3 run.py --lair-copy .lair --only mutants
python3 run.py --lair-copy .lair --smoke --k 3
```

기본 실행은 열거 사례 1,124개와 시드 1에서 생성한 무작위 사례 3,000개를 검사한다. 이후 rs/rust로 변이 11개를 각각 빌드하고, 동일한 사례에서 출력 차이가 발생해야 제거로 집계한다. `--mutant NAME`으로 개별 변이를 선택할 수 있다.

성능 표에서 각 셀은 지정된 입력 묶음을 128회 실행한다. 기본값은 프로세스당 3라운드다. 표에는 중앙 실행 시간, 할당·재할당 횟수, 라운드 시작 시점 대비 최대 live heap 증가분, 새 프로세스별 RSS 최댓값, hand 대비 시간 배율을 표시한다. `plan_target`의 rs/llvm 값은 GAPFIX-5c에 따라 off-gate다.

타입 경계와 알려진 표현 차이는 [NOTES.draft.md](NOTES.draft.md)에 정리했다.
- Hand Rust walks u8/usize bytes and does not widen to i64.
- `PlanCounts` payloads are `usize` in Pruv and hand Rust (PLAN90-G1 re-ported in REPORT-2). Smoke on PC Linux: `plan_counts` 1.61x (rs/rust) / 1.70x (rs/llvm); the cost is the entry's per-element string-length representation scan over `Vec<Step>` (GAPS REPORT2-P3).
