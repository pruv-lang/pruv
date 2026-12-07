# Budget wiring 결정 포트

Lair `03f76602a`의 `src/backend/budget-wiring.ts`에서 예산 연결 결정만 이식했다. `judge.mjs`는 아래 범위에 해당하는 연속 원문을 SHA-256으로 확인하고 TypeScript 메서드를 실행한다. 호스트 응답과 wire 문구는 스텁으로 공급한다. Rust와 각 Pruv 백엔드의 결과를 각각 같은 오라클에 대조한다.

## 매개변수와 판정 범위

| 진입점 | Lair 줄 | 호스트가 공급하는 입력과 반환값 |
| --- | --- | --- |
| `largest_size`, `start_size` | 103–110, 300–303 | 크기 슬롯, 명시 크기, 요청 또는 대기열의 AI 발신 여부 → 최대 크기 또는 없음 |
| `is_quiet` | 250–260 | 본인 ID, 실행·복구 여부, 본인 대기열, 예산 ID, 다른 대화의 대기·준비 레코드 → 조용함 |
| `session_halted`, `turn_halted` | 265–272 | 예산 또는 참조의 존재, `isHalted` 응답 → 차단 여부 |
| `delivery_hold` | 278–286 | 참조 존재, 현재 상태, 종료 원인, 소유 대화 일치 여부, 후속 참조 여부 → 전달·한도 보류·종료 보류 |
| `pick_ref` | 328–340 | `StartSpec`의 명시 참조 존재, 현재 상태, 같은 대화 여부, 후속 참조 존재, 복구·계속 실행 여부, 대기열 존재 및 전부 전달 여부 → 참조 선택 또는 연결 방식 |
| `sender_ref`, `segment_ended` | 343–347, 364–366 | AI 발신 및 턴 참조 존재, `segments.over` 응답 → 참조 전달 여부 또는 세그먼트 종료 여부 |
| `schedule_start` | 445–455 | 예산 발견, 종료 원인, 상태, 재개 및 위임 1건 차감 결과 → 진행 또는 차단 원인 |
| `schedule_fresh`, `schedule_fresh_busy` | 462–471 | 닫기 시도 뒤 상태 → 교체 또는 차단, 혹은 열려 있는지 여부 |
| `maybe_close` | 486–491 | 본인 ID와 마지막 턴의 예산 소유자 → 다른 소유자도 닫기 판정을 받을지 여부 |
| `card_gate` | 496–501 | 사람 발신, 참조 존재, 예산 발견, 정지 여부, 카드 존재 → 허용 또는 카드 필요 |
| `charge_step`, `count_segment` | 507–517 | 사람 발신, 위임 수, 세그먼트 한도, 참조 존재 또는 거절 여부 → 세그먼트 거절·예산 차감·예산 없음 및 차감 경로의 세그먼트 집계 여부 |
| `charge_budget`, `charge_ref` | 520–524, 541–548 | 사람 발신과 턴 참조, 차감 결과와 차감 후 예산 조회 → 직접 연결·턴 참조·예산 없음 및 차감 결과 종류 |
| `ref_of_delegation` | 581–585 | 대화·위임 레코드 발견 여부 및 참조 해석 결과의 존재 → 참조 전달 여부 |
| `carry_item` | 199–217 | 소유자, 기존 예산 ID, 대기 항목 → 유지·이동·이동 후 보류 해제 |

호스트는 `pick_ref`에 넘길 명시 참조를 스펙 참조, 발신 턴 참조, 대기열의 첫 발신 턴 참조, 대기열의 첫 자체 참조 순으로 해석한다. `has_queue`에는 빈 대기열의 존재도 반영한다. `schedule_start`의 재개와 차감은 해당 단계에 도달했을 때만 수행하며, `count_segment`는 세그먼트 선차단을 통과한 뒤의 차감 경로에서 사용한다. `maybe_close`는 자기 대화의 닫기 시도 뒤에 적용한다.

## 구조와 의미

| 원문 구조 | Rust 및 Pruv 구조 |
| --- | --- |
| 선택 크기 배열과 `indexOf` | `Vec<SizeSlot>`과 순위 함수. 최대값 계약은 존재와 크기별 하한을 고정 |
| 세션별 중첩 대기열과 준비 조회 | `QItem` 및 `Prep` 벡터의 선형 검색. 본인 대기열은 예산 ID에 관계없이 검사 |
| 예산 및 종료 원인 문자열 | `Option<BState>`, `Ended` 및 결과 열거형 |
| 선택적 참조·거절 객체 | 참조 전달 가드 및 결과 열거형. 호스트가 실제 참조와 메시지를 조립 |
| 대기열 레코드 변경 | `Carry`를 입력 순서대로 적용해 새 대기열을 구성할 수 있음. 실제 변경과 저장은 호스트 담당 |

구조 검사는 선언의 종류, 공개 범위, 이름, 순서, 매개변수와 반환 타입, 레코드 필드 및 열거형 항목을 비교한다. Rust 읽기 참조와 슬라이스는 대응하는 Pruv 값 타입으로 정규화한다. LMAPHE-S1에 따라 문자열은 문자열로 비교하고, 하네스의 UTF-8 바이트와 위치에는 각각 `u8`, `usize`를 쓴다. `i64`는 원문의 부호 있는 위임 수에만 사용한다.

- 의도. 예약은 사용자 종료, 정지, 재개 실패, 차감 거절 순서로 막는다. AI 위임의 세그먼트 컷은 무제한 예산이나 참조 없는 턴에도 먼저 적용한다.
- 원문 경계. 빈 대기열은 전부 전달 조건을 충족한다. 빈 예산 ID는 `isQuiet`에서 미지정과 같은 효과를 내며, 0 이외의 부호 있는 위임 수는 JS truthiness에 따라 집계 대상이다.
- 오라클과 다르게 교정한 동작은 없다. `callerBudget`은 이 경로에서 사용하지 않는다.

호스트에는 `host`, `budgets`, `segments` 호출 전체, `RequestBudgets`의 구현, `randomUUID`, wire 문구, `cardTool`, `handlers`, `bootRestore`·`forgetSession`·`dispose`, `holdQueued`·`releaseHeld`·`carryHeld`·`dropHeld`의 레코드 변경을 남겼다. `carry_item`은 대기 항목 선택과 보류 해제 여부만 반환한다. 턴·위임 레코드 갱신과 저장·알림·재개는 MAIN-RI1 범위로 남겼다.

## 실행

Python 3, `stripTypeScriptTypes`를 지원하는 Node.js, Pruv 컴파일러, Rust, clang을 사용한다. `PRUVC_RS`, `RUSTC`, `CLANG`으로 실행 파일을 지정할 수 있다. LLVM 링크는 `tests/llvm_lto.py`의 `bench_link_args`를 사용한다.

```sh
cd bench/l3/budgetwire
python3 run.py --only structure
python3 run.py --only cases --seed 1 --random 300 --lair-copy _wk
python3 run.py --only mutants --seed 1 --random 300 --lair-copy _wk
python3 run.py --only perf --rounds 3
```

`--lair-copy DIR`는 `DIR/budget-wiring.ts`를 읽는다. 이 옵션을 생략하면 `git -C "$LAIR_REPO" show 03f76602a:src/backend/budget-wiring.ts`를 사용하며, 기본 저장소 위치는 `~/Projects/lair`다. 범위 해시가 일치해야 케이스를 생성한다.

로컬 macOS에서 구조 42개씩, 차이 0건과 각 백엔드 9,394개 케이스, 차이 0건을 확인했다. 9개 변이는 모두 계약 증명에서 검출됐다. 성능 스모크는 `is_quiet` 2,000개 대기 항목, `largest_size` 64개 슬롯, 나머지 세 진입점은 혼합 테이블로 각각 100만 호출을 측정한다. 라운드마다 레인 순서를 순환하며 각 셀의 호출 시간과 독립 프로세스의 최대 RSS를 출력한다. 로컬에서 3라운드, 45개 셀을 측정했다.
