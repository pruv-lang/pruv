# 새로고침 복구 벤치마크 (LMAP-TC)

Lair `6fc47362c`의 `src/renderer/reload-intent.ts`와 `reload-snapshot.ts`에서
유효 시간, 중복 보존 입력 차감, 칸 키와 배치 서명, 저장·읽기 판정,
저장 칸 필터, 새 대화·터미널·세션 복구 순서, 칸 밖 글과 선택 복구 판정을 포팅했다.
손작성 Rust는 UTF-8을 `u8`과 `usize`로 순회한다 (LMAPHE-S1).

호스트는 sessionStorage, 스냅숏 JSON 파싱·직렬화, 시계, 레이아웃 일치 판정,
스냅숏 전체의 truthiness, UI 호출과 페이로드, 스크롤 재시도 및 토스트를 맡는다.
복구 계획의 `pane`은 현재 칸 배열 인덱스이며 `Lost`에서는 저장 터미널 배열 인덱스다.
임시 세션을 열 때는 열린 칸의 turn limit를 `LivePane.turn_limit`에 전달한다.
계획은 전달된 상태를 기준으로 하며, 기록 스텁은 계획 실행에 따른 상태 변경을 재현하지 않는다.

## 비교 방식

판정기는 두 소스의 고정 줄 범위를 추출한다. `run.py`는 각 범위를 원본의
연속 줄과 대조하며, 판정기는 `stripTypeScriptTypes`로 타입을 제거한 코드를 실행한다.
보존 입력, 배치 서명, 칸 키, 읽기 필터와 복구 루프는 원문을 사용한다.
저장 판정은 원문 99–100행 및 101행에 길이와 저장소 스텁을 제공하고, 관찰한
축소 시도와 종료 경로를 열거형으로 바꾼다. 읽기 필터의 결과는 유지 플래그로 바꾼다.
복구 호출은 발생 순서대로 기록하며, 터미널 루프에서 `lost`가 증가한 위치도 기록한다.
명세 쪽은 중복 개수, 문자열 이스케이프, 판정식과 호출 순서를 JavaScript로 따로 구성한다.

| 태그 | 호스트 경계 |
| --- | --- |
| KD-1 | JSON.stringify는 단독 서로게이트를 이스케이프한다. 유효한 UTF-8 입력에는 단독 서로게이트가 없어서 생성하지 않는다. |
| KD-2 | 저장 한도 4,000,000은 JavaScript `.length`의 UTF-16 코드 단위이며 호스트가 계산한다. |
| KD-3 | 호스트는 유효 시간 판정 전에 비유한 `at`을 0으로 바꾼다. `Number(null)`도 0이다. |
| KD-4 | 호스트는 소수 `savedAt`을 정수로 변환한다. 판정기 예시는 변환 전후 모두 유효 시간 범위 안에 있다. |

## 실행

이 폴더에서 Node 22.13 이상과 Python 3을 사용한다.

```sh
node judge.mjs --seed 1 --random 24
python3 run.py --only structure
python3 run.py --only cases --seed 1 --random 4000
python3 run.py --only mutants
python3 run.py --only perf --rounds 9
```

`LAIR_REPO`를 설정하거나 두 고정 소스가 `src/renderer/` 아래에 있는 디렉터리를
`--lair-copy DIR`로 지정할 수 있다. 빌드와 사례 파일은 `work/` 아래에 둔다.
기본 실행은 구조, 두 백엔드 사례, rs/rust 변이를 검사한다. 변이는 사례 불일치나
컴파일러의 구문·타입·소유권·검증 거부로 판정한다. 성능 모드는 두 백엔드에서 셀별
중앙 시간, Rust 할당 횟수 및 최대 활성 바이트를 기록하며, Linux에서는 실행별 RSS도 기록한다.

- rs/rust 사례 4392건, 설명되지 않은 차이 0 (알려진 차이 KD-1~KD-4는 판정기에 태그로 남음)
- rs/llvm 사례 4392건, 설명되지 않은 차이 0
- 변이 44/44 검출 (43개는 사례 불일치, 1개는 컴파일러 `contract_only` 거부)
- 성능 (PC Linux, --release, 9 rounds, 중앙값 pruv/hand): rs/rust 1M 호출 셀은 모두 0.43x–0.96x이고 10k 호출 셀(6–15 µs)은 잡음으로 최대 2.45x가 나왔다 (1M에서는 사라짐).
  rs/llvm은 restore_plan_S_changed가 1.59x / 1.50x, restore_plan_S_same이 1.02x, 나머지는 0.75x–1.00x다.
  할당 수와 최대 활성 바이트는 모든 셀에서 hand와 같고, 최대 RSS는 같거나 낮다 (GAPS LMAPTC-P1).
- `layout_signature`는 id와 key가 1 MB를 넘으면 서명을 거기서 끝낸다 (검증기 길이 증명용 영역 상한이며 hand도 같다).
