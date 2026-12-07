# 하위 대화 결과 판정

LMAP-TK. Lair `03f76602a`의 `src/backend/sub-sessions.ts`를 기준으로 한다. `hand/subresult.rs`와 `root.pruv`는 앞선 답 선택, 본문 절과 공간 배정, 변경 경로 중복 제거, 결과 추가·취소, 전달 출처·승인, 부모 링크, 작업트리 원본 경로 및 자리 상속, 사슬 보류를 판정한다.

호스트는 결과 문구를 조립하고, 슬롯 순서에 따라 레코드를 배치한 뒤 보존 정책을 적용한다. 저장·복구, 승인 조회, 전송 중 여부, 재시작 요청 및 출처의 동일성, 실제 경로 조회도 호스트에서 처리한다. 프로젝트 후보 조회는 `policyProject`가 맡는다. `inherited_place`는 작업 루트 제외가 반영된 후보 인덱스를 받고 부모 프로젝트보다 깊은지 판단한다.

인덱스와 수량은 `usize`, 경로의 바이트는 `u8`이다. 손 Rust는 유니코드 스칼라를 `chars()`로 순회하고, 본문 공간은 Lair와 같은 UTF-16 단위로 센다. UTF-16 서로게이트가 절단점에서 나뉘면 UTF-8 결과에 U+FFFD를 쓴다(KD-TK1). 경로 입력은 정규화된 POSIX 절대 경로로, 제거된 작업트리는 호스트에서 걸러서 넘긴다.

## 실행

Pruv 전체 작업트리의 이 디렉터리에서 실행한다. 기본 컴파일러는 `pruvc-rs/target/release/pruvc`다. `PRUVC_RS`, `RUSTC`, `CLANG`, `LAIR_REPO`로 실행 환경을 지정할 수 있다. 판정기는 `stripTypeScriptTypes`와 `String.prototype.toWellFormed`를 지원하는 Node가 필요하다. LLVM 하네스의 링크는 `tests/llvm_lto.py`를 사용한다.

```sh
python3 run.py --only cases
python3 run.py --only mutants
python3 run.py --only structure
python3 run.py --only perf --rounds 5
```

Lair Git 저장소에 접근할 수 없는 환경에서는 `--lair-copy DIR`로 해당 커밋의 `src/backend/sub-sessions.ts`가 들어 있는 디렉터리를 지정한다. 판정기는 파일 해시를 확인하고 지정한 줄 범위를 Node로 실행한다. `work/`에 생성 Rust·LLVM, 하네스 바이너리, 스모크 수치를 기록한다. 스모크는 교대 실행한 중앙값과 할당 수·피크 힙을 기록한다.
