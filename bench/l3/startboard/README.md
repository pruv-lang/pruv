# LMAP-SI · 시작 보드 판정

Lair `ba0065e5`의 `src/renderer/start-board.ts`에서 계정과 폴더를 판정하는 순수 로직을 옮겼다.

| 파일 | 역할 |
| --- | --- |
| `hand/startboard.rs` | 손으로 작성한 Rust 기준 구현 |
| `root.pruv`, `pruv.json` | 같은 흐름의 Pruv 구현, 검증 계약, 프로젝트 매니페스트 |
| `lair-lines.json`, `judge.mjs` | 고정 원문의 줄 대조, VM에서의 TS 판정, 경계 입력과 시드 입력 생성 |
| `harness.rs`, `run.py` | 타입별 입력 패킷 변환, 차등 검사, 변이 검사, 성능 스모크 |
| `work/lmapsi/NOTES.md` | 재설계, 출력 차이, 컴파일러 제약, 검증 기록 |

호스트는 `targetOf`를 해석해 `target_available`, `none`, `removed`, 기본 앱 계정 ID를 넘긴다. 선택 값이 `undefined`면 엔진 로그인, `null`이면 기본 대상 없음, 문자열이면 앱 계정이다. 앱 계정이 존재하고 엔진 전체 차단 상태가 아닐 때 계정의 가용성을 사용한다. 호스트는 `visibleEngineIds`가 반환한 순서와 `isEngineOn`의 결과도 전달한다. 고정 순서의 엔진은 설치 정보가 없어도 `on` 값을 담을 수 있게 `present=false` 행으로 표현한다. 그 밖에 엔진 전체 차단 여부, 계정과 엔진 상태, 모델 문자열, 명명용 라벨, 장면과 링크, 폴더 경로와 신뢰 플래그를 전달한다.

손 Rust는 바이트를 `u8`과 `usize`로 순회하고 `i64`로 넓히지 않는다(LMAPHE-S1). 계정 이름 충돌 비교는 ASCII 대소문자를 접는다. 판정 범위는 엔진과 표시 ID 각각 최대 40개, 이름과 생성 전후 계정 목록 각각 최대 400개, 라벨 최대 4,096 UTF-8 바이트다.

저장소 루트에서 Node.js의 `stripTypeScriptTypes`를 지원하는 버전과 Rust 및 Clang을 사용한다. 컴파일러가 없으면 저장소 루트에서 아래처럼 로컬 빌드를 만든다. 실행기는 `PRUVC_RS`, `RUSTC`, `CLANG` 환경 변수로 도구 경로를 받는다. `--lair-copy`를 생략하면 브리프의 고정 소스를 임시 디렉터리에 복사한다.

```sh
CARGO_TARGET_DIR="$PWD/bench/l3/startboard/.scratch/target" cargo build --release --locked --manifest-path pruvc-rs/Cargo.toml
python3 bench/l3/startboard/run.py cases --lair-copy .lmap-briefs/si-lair
python3 bench/l3/startboard/run.py mutants --lair-copy .lmap-briefs/si-lair
python3 bench/l3/startboard/run.py perf --backend all --rounds 5
```

`cases`의 기본 시드는 1이며 무작위 시나리오 500개를 추가한다. `--seed`와 `--random`으로 바꿀 수 있다. `--backend`는 `all`, `hand`, `rust`, `llvm`을 받는다. `mutants`는 rs/rust에서 실행한다. 성능 스모크는 셀별 호출 시간 중앙값과 최대 RSS, 손 Rust 대비 비율을 출력한다. rs/llvm의 `account_view`, `created_id`, `default_account_name`은 성능 게이트 제외 셀이다(GAPFIX-3C, LMAPRV-P1, GAPFIX3C-N1).
