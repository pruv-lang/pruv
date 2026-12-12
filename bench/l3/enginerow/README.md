# Lair 엔진 행 판정

Lair `5f14b25b`의 `src/renderer/acp-engines-view.ts`에서 여섯 판정을 옮겼다. `root.pruv`와 `hand/enginerow.rs`의 엔트리는 `compare_of`, `path_needed`, `switch_state`, `auto_state`, `batch_summary`, `menu_state`다.

호스트는 스냅숏과 명령 문자열을 읽고 facts를 만든다. 가이드 테이블 명령은 nullish 여부와 비어 있는지 여부를 각각 넘긴다. 메뉴 결과의 `CopyKind::NoCommand`는 복사 항목 생략을 뜻한다. 배치 카운터는 updated, latest, failed, cancelled, unverified 순서로 쓰며 판단 범위는 0~32개다. 그 외 항목 상태는 Other에 해당한다.

`lair-lines.json`의 고정 소스를 `judge.mjs`가 제공된 Lair 복사본과 행 단위로 대조한 뒤 Node VM에서 실행한다. `harness.rs`가 테스트 패킷을 타입으로 변환하고 `run.py`가 Rust, LLVM, 변이, 성능을 실행한다.

## 실행

Pruv 작업 복사본의 루트에서 Python 3, `node:module.stripTypeScriptTypes`를 제공하는 Node, rustc, clang을 사용한다. `PRUVC_RS`를 생략하면 저장소의 `pruvc-rs/target/release/pruvc`를 사용한다. `--lair-copy` 기본값은 벤치마크 안의 `_lair`이며 제공한 복사본에는 고정 버전 파일이 `src/renderer/acp-engines-view.ts`에 있어야 한다.

```sh
export PRUVC_RS=/Users/spica4345/Projects/pruv/pruvc-rs/target/release/pruvc
python3 bench/l3/enginerow/run.py cases --lair-copy /path/to/pinned-lair
python3 bench/l3/enginerow/run.py mutants --lair-copy /path/to/pinned-lair
python3 bench/l3/enginerow/run.py perf --rounds 7
python3 bench/l3/enginerow/run.py perf --backend rust --cell batch_summary --lane pruv --rss
```

성능 측정은 라운드당 배치 10만 회, 스칼라 100만 회를 호출한다. 배치 측정에는 소유 벡터 준비와 해제가 포함된다. 중앙 시간 표본에 대응하는 Rust 할당 횟수를 함께 출력한다. Linux에서 `--rss`는 하네스 실행만 GNU `/usr/bin/time -v`로 감싼다. LLVM 링크는 공유 `llvm_lto.bench_link_args`를 사용한다. 배치 공개 ABI 제한과 검증 결과는 NOTES-GAPS.md (`pruv-internal/notes/bench/l3/enginerow/NOTES-GAPS.md`)에 있다.
