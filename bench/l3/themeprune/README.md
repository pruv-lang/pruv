# themeprune (LMAP-RU)

Lair `c324aeda`의 `src/renderer/theme-targets.ts`에서 대상 배경 키와 조회, 스냅샷 수신, 정리 후보 계산을 옮겼어.

- `target_key`는 `kind:id` 키를 만들어. `has_background`에는 조회할 ID와 그 키에서 찾은 이미지 유무를 넘겨.
- `receive`는 낮은 판을 버리고 같은 판도 다시 구성해. 해당 호스트에 속하고 이미지가 있는 항목을 고른 뒤 키별 마지막 인덱스를 첫 등장 순서로 반환해. 빈 호스트는 선택할 호스트가 없는 상태야.
- `ids_of`는 종류 접두사 뒤의 ID를 첫 등장 순서로 모아. `gone`은 살아 있는 대화를 빼고, `gone_sets`는 확인 목록과 현재 목록 양쪽에 없는 세트를 골라. 확인 목록이 비면 세트 정리를 건너뛰어.

손 Rust는 바이트를 u8/usize로 훑는다(LMAPHE-S1). `hand/themeprune.rs`와 `root.pruv`는 같은 입력 레코드와 결과 분기를 써. `harness.rs`가 두 백엔드의 바인딩과 검증용 패킷을 연결해. `judge.mjs`는 `lair-lines.json`에 명시한 줄을 Lair 복사본과 대조한 뒤 원본 함수 본문을 실행해.

Node 22.15 이상과 Python 3.10 이상, Rust, C 컴파일러, 빌드된 `pruvc`가 필요해. `--lair-copy`에는 해당 파일이 원래 경로에 있는 Lair 복사본을 넘겨. 이미 빌드한 컴파일러는 `PRUVC_RS`로 지정할 수 있어.

```sh
python3 bench/l3/themeprune/run.py cases --lair-copy /path/to/lair-copy
python3 bench/l3/themeprune/run.py mutants --lair-copy /path/to/lair-copy
python3 bench/l3/themeprune/run.py perf --rounds 7 --rss
```

성능 실행은 두 백엔드에서 경과 시간과 할당 횟수를 기록해. `--rss`는 Linux의 GNU `/usr/bin/time -v`로 최대 RSS도 기록해.
