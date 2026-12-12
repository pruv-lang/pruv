# Limit chip

Lair `5f14b25b`의 상태 표시줄에서 순수 판정 7개를 옮겼다. `root.pruv`와 `hand/limitchip.rs`는 동일한 타입과 엔트리 형태를 사용한다.

| 엔트리 | 판정 |
|---|---|
| `limit_level` | 80%와 100% 경계에서 위험도 변경 |
| `chip_view` | 기본 계정의 범위 없는 창으로 빈 상태와 최대 위험도 계산 |
| `acct_code` | 로그인, 조회 상태, 대표 창에 따른 계정 코드 |
| `top_window` | 초기화된 창 제외, 범위 없는 창 우선, 최대 사용률과 입력 순서 적용 |
| `running_rows` | 활성 행만 유지하고 갱신 시각 내림차순으로 안정 정렬 |
| `base_status` | 중지, 요약, 압축, 응답, 질문 및 승인 상태의 우선순위 |
| `context_view` | 자동 압축 기준과 250,000 토큰 상한에 따른 경고 및 후속 상태 |

호스트는 초기화 여부, 범위 유무, 행의 활성 여부, 유효한 epoch 밀리초를 전달한다. 입력 사용률은 유한하고 0 이상이며 내림 결과가 `u32`에 들어와야 한다. `Win.used_pct`는 내림한 값이다. `Win.pct_order`는 0을 양의 0으로 정규화한 원본 사용률의 binary64 비트 패턴을 `u64`로 읽은 값이다. 이 범위에서는 정수 비교가 원본의 소수점 이하 순서도 보존한다. `top_window`와 `running_rows`의 판정 범위는 최대 64개다.

`judge.mjs`는 `--lair-copy`의 파일을 `lair-lines.json`과 줄 단위로 비교한 뒤 고정된 TypeScript를 VM에서 실행한다. 표시 문구와 앱 상태는 테스트용 값으로 공급한다. 칩 전체 위험도와 벤치마크의 창 기준 위험도는 차이가 날 수 있다. 판정기가 양쪽 결과를 계산한다. 세부 의미와 검증 결과는 NOTES-GAPS.md (`pruv-internal/notes/bench/l3/limitchip/NOTES-GAPS.md`)에 있다.

## 실행

Pruv 작업 트리 루트에서 실행한다. Node는 `node:module.stripTypeScriptTypes`를 지원해야 한다. `PRUVC_RS`를 생략하면 작업 트리의 `pruvc-rs/target/release/pruvc`를 사용한다. `--lair-copy`의 기본값은 이 벤치마크의 `_lair` 폴더이며 그 아래에 고정 버전의 `src/` 파일이 있어야 한다. LLVM은 공용 `tests/llvm_lto.py` 헬퍼로 링크한다.

```sh
python3 bench/l3/limitchip/run.py cases --lair-copy /path/to/lair-copy
python3 bench/l3/limitchip/run.py mutants --lair-copy /path/to/lair-copy
python3 bench/l3/limitchip/run.py perf --rounds 7
/usr/bin/time -v python3 bench/l3/limitchip/run.py perf --backend llvm --cell running_rows --lane pruv
```

성능 측정은 셀별 호출 시간 중앙값과 그 회차의 할당·재할당 호출 수를 출력한다. 벡터 입력 준비와 결과 소비도 측정에 포함된다. 두 레인을 실행하면 Pruv/hand 비율과 체크섬 일치를 확인한다. Linux에서 위 명령으로 읽는 최대 RSS에는 빌드 과정도 포함된다. `running_rows`는 회차당 100,000회, 나머지는 1,000,000회 호출한다.
