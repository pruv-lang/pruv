# tshostrun · LMAP-OI

Lair `33d3e35c`의 Tailscale 호스트 분기와 설정 변경 계획을 검증한다. Phase 인코딩은 `tsserve`와 같다.

| 파일 | 역할 | Lair 위치 (`src/desktop/remote-routes/tailscale-host.ts`) |
| --- | --- | --- |
| `lair-copy/src/desktop/remote-routes/tailscale-host.ts` | 고정 커밋의 파일 전체 | 1–143 |
| `hand/tshostrun.rs`, `root.pruv` | 같은 순서와 공개 범위의 순수 엔트리 | 40–43, 48–58, 69–141 |
| `harness.rs` | 스크립트 응답을 받는 Rust 호스트 모델 및 두 실행 경로 | 48–58, 60–143 |
| `judge.mjs` | 원본 파일 전체의 SHA-256과 일치하는 줄을 발췌하고 타입을 제거해 실행 | 40–58, 60–143, 직접 바인딩 케이스 136–138 |
| `run.py`, `pruv.json` | 입력 생성, 빌드, 비교, 변이 검사 및 smoke 실행 | 해당 없음 |

## Redesign

- 모든 `await`, 모듈의 `running` Promise와 `.finally`, `t(...)`, `new URL(origin).host`, 바인딩 객체는 호스트가 처리한다. 순수 엔트리는 계산이 끝난 입력으로 코드를 반환한다.
- 문자열 phase는 정수 코드로, origin의 유무는 플래그로 표현한다. 목록 스캔에서는 호스트가 같은 문자열에 같은 정수 ID를 부여한다.
- `includes`는 호스트 플래그로 전달하고, `filter` 및 `map`·`indexOf`는 정수 목록 스캔으로 옮긴다. 주소는 누적 출력에서 중복을 찾아 첫 항목을 유지한다. 패치 키 유무는 비트셋으로 계산한다.
- `{ ...peek, phase: 'error', detail }` 같은 객체 전개는 판정 코드로 바꾸고 호스트에서 객체를 조립한다.
- 이동 중의 조기 반환과 `detail` 교체는 호스트가 판정 코드를 받아 수행한다.
- 이전 포트의 `readState`는 `moving_stage`가 허용할 때 호출하고, 이전 포트의 `serveOn`은 `reopen_needed`가 허용할 때 호출한다.

## 인코딩

Phase는 0 missing, 1 error, 2 needs-login, 3 needs-machine-auth, 4 stopped, 5 conflict, 6 on, 7 ready, 8 needs-approval, 9 denied다. 실제 포트는 호스트가 보관한다. 스크립트에서 음수 포트는 생략을 나타낸다.

| 엔트리 | Lair 줄 | 입력 | 출력 |
| --- | --- | --- | --- |
| `serve_gate` | 48–58 | 실행 중, on 일치, 포트 일치(양쪽 생략 포함) | 0 시작, 1 Promise 공유, 2 busy |
| `off_save` | 67–72 | origin 유무, ready 여부, 목록 포함 | 1이면 origin을 제거하고 저장, 0이면 생략 |
| `moving_stage` | 77–79 | 포트 지정, 표식 존재, 포트 차이 | 1이면 이전 포트 조회, 0이면 생략 |
| `moving_verdict` | 80–84 | 이전 phase, 소유 여부 | 1 이동, 2 이전 상태 반환, 3 계속 |
| `peek_verdict` | 88–96 | 이동 여부, peek phase, origin 유무, 목록 포함, 기존 주소 교체 가능, 개수, 한도 | 1 peek 반환, 2 목록 한도 오류, 0 계속 |
| `close_verdict` | 100–104 | 닫기 phase | 0 계속, 1 closeOldFailed 상세로 반환, 2 받은 상태 반환 |
| `reopen_needed` | 107–110 | 이동 여부, 열기 phase | 1 이전 포트 재열기, 0 계속 |
| `reopen_verdict` | 111–115 | 재열기 phase, 이전 origin의 목록 포함 | 2 제거 및 저장, 1 저장 생략. 둘 다 새 포트 열기 결과를 반환 |
| `open_ok` | 117–118 | 열기 phase, origin 유무 | 1 패치 준비, 0 받은 상태 반환 |
| `patch_plan` | 120–141 | 이전 origin 포함, 새 origin 포함, 개수, 한도, 활성화, 포트 차이, 바인딩 일치 | 1 교체, 2 추가, 4 목록 한도 상세, 8 활성화, 16 포트 기록, 32 웹 바인딩 변경, 64 저장 |
| `replace_origin` | 40–43, 125 | ID 목록, 이전 ID, 새 ID | 매핑 후 첫 등장 순서로 중복을 제거한 ID 목록 |
| `bindings_rebind` | 135–138 | Tailscale 플래그 목록(0 또는 비영), origin ID 목록, 이전 ID, 새 ID | 입력 바인딩별 0 제거, 1 유지, 2 재바인딩. 중복은 매핑된 Tailscale origin을 기준으로 판정 |

`patch_plan`의 포트 차이는 요청 포트가 지정되고 현재 포트(생략 시 443)와 다를 때 참이다. 비트 4는 상태 상세에만 적용된다. 주소·활성화·포트·바인딩 변경이 하나라도 있으면 비트 64를 설정한다.

## 호스트 호출 순서

1. `serve_gate`가 새 요청, 동일 Promise 또는 busy를 결정한다. 새 요청의 포트 검증은 호스트에서 수행한다.
2. 끄기 경로는 `current`로 옵션을 만든 뒤 `serveOff` 결과를 읽는다. origin이 있고 phase가 ready면 `current`에서 포함 여부를 읽어 `off_save`로 전달한다. 저장을 지시하면 다시 `current`를 읽어 제거한다.
3. 켜기 경로는 지정 포트가 있을 때만 `readOwnedMark`를 호출한다. `moving_stage`가 허용하면 `current`로 옵션을 만든 뒤 이전 포트를 조회해 `moving_verdict`를 적용한다.
4. `current`로 옵션을 만든 뒤 새 포트를 조회한다. 첫 `peek_verdict`에는 주소 관련 플래그를 거짓으로 전달해 조기 반환을 판정한다. 계속할 때 `current`의 주소 목록에서 포함 여부와 이전 origin 교체 가능 여부를 구해 두 번째 `peek_verdict`를 호출한다.
5. 이동 중에는 `current`로 옵션을 만든 뒤 이전 포트를 닫고 `close_verdict`를 적용한다. 진행할 수 있으면 `current`로 옵션을 만든 뒤 새 포트를 열고 `reopen_needed`를 호출한다.
6. 재열기가 필요하면 `current`로 옵션을 만든 뒤 이전 포트를 연다. 재열기에 실패했고 이전 origin이 있으면 `current`에서 목록 포함 여부를 확인해 `reopen_verdict`에 전달한다. 저장할 때 `current`를 다시 읽는다.
7. 재열기 경로에 진입하지 않았으면 `open_ok`를 확인한다. 성공 시 `current`를 읽고 `patch_plan`을 호출한다. 해당 비트가 있으면 `replace_origin`과 `bindings_rebind`로 패치를 구성한 뒤 상세를 적용하고 한 번 저장한다.

## 실행 및 검증 범위

```sh
PRUVC_RS=/Users/spica4345/Projects/pruv/pruvc-rs/target/release/pruvc python3 bench/l3/tshostrun/run.py --perf --rounds 3
```

Node는 `stripTypeScriptTypes`가 필요하다. Rust 및 LLVM 두 백엔드를 빌드하며 LLVM은 clang도 사용한다. 기본값은 `--seed 2026 --random 200`이다. 내장 `lair-copy`가 기본이며 `--lair-copy DIR`로 고정 커밋의 다른 복사본을 지정할 수 있다. 내장 사본이 없고 옵션도 생략하면 Lair 체크아웃에 `git show`를 사용한다.

G는 동시 요청과 Promise 공유 여부, F는 끄기 분기, M은 이동과 단계별 분기, L은 원본 목록 연산을 직접 비교한다. 경계 입력을 먼저 실행한다. 이벤트는 호출 포트·옵션·`current` 순번·정렬한 저장 패치로, 결과는 phase·detail·address 또는 거절 메시지로 비교한다. Rust는 비동기 실행 자체를 모델링하는 대신 직렬화 판정과 관측 가능한 결과를 구성한다. 가짜 진단 문구와 주소는 고정 형식이고 실제 Tailscale 명령, 설정 파일, 로캘, 외부 서비스는 검증 범위 밖이다.

hand Rust는 배열을 `usize`로 순회하며 인덱스를 `i64`로 넓히지 않는다(LMAPHE-S1). 엔트리의 유일한 `requires`는 두 바인딩 목록의 길이 일치다. 작은 판정 및 패치 비트의 정확한 조건과, 바인딩별 결과 코드를 증명한다. 주소 목록은 길이, 비어 있지 않은 입력의 첫 매핑 값, 유일성 및 매핑된 입력의 부분집합을 증명한다. 모든 매핑 값의 보존과 전체 순서는 Node 비교로 검사한다(LMAPKF-C1).
 
LMAPKJ-P1의 borrowed-key set 대신 정수 스캔을 사용한다. ID 목록은 LMAPIZ-P1 및 LMAPGI-G1에 해당하지 않으며, 텍스트는 호스트에서 처리한다(LMAPIW-P1). LMAPJE-P1, LMAPKR-P1, LMAPLG-P1과 관련된 작은 bool 판정에서도 결과 계약을 약화하지 않았다. 성능 셀은 LMAPJE-P1의 smoke 측정으로만 해석한다. 같은 프로세스의 각 실행 경로에서 `patch_plan M` 20,000개 튜플, `replace_origin L` 중복이 많은 1,000개 ID 목록 500회, `serve_gate + moving_verdict` 500,000회를 실행한다.

## Perf (PC Linux, REMEAS-11, K=5)

Measured 2026-12-06 on main 2437b2e7, perf mode of run.py (15 rounds); WSL 1-min load 2.2-3.7 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | patch_plan M | 0.992 (0.958-1.006) | noise band (under median) |
| rs/rust | replace_origin L | 1.008 (0.961-1.033) | noise band (over median) |
| rs/rust | serve_gate+moving_verdict tiny | 1.000 (0.918-1.042) | noise band (under median) |
| rs/llvm | patch_plan M | 0.984 (0.931-1.401) | noise band (under median) |
| rs/llvm | replace_origin L | 0.874 (0.856-0.969) | at or under hand |
| rs/llvm | serve_gate+moving_verdict tiny | 2.086 (2.070-2.206) | over hand in every run |
