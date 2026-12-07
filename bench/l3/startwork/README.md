# LMAP-SA 시작 화면의 작업 이어가기

Lair `13c1c163`의 `src/renderer/start-work.ts`에서 최근 순 정렬, 보이는 행과 선택 유지, 확정 엔진 갱신, 행 흡수, 스캔 지연, 화면 서명, 가져오기 결과 판정을 옮겼어. 날짜 파싱과 타이머, IPC, 렌더링, 번역 문구 생성은 호스트에 남아. 호스트는 번역 결과가 비었는지와 UI 언어·runKey를 넘겨. 판정의 항목 위치와 사유 태그로 원래 항목과 필요한 번역을 찾아.

행은 최초 도착 순서의 벡터에 유지돼. 기존 ID를 덮어쓸 때 위치는 유지해. 밀리초가 없으면 맨 뒤로 보내고 동률은 안정 삽입 정렬로 유지해. 페이지에서 다루는 수백 행에 맞춘 알고리즘이고, 누적 2,000행도 스모크로 재. Pruv의 작은 정수 벡터 제한 때문에 양쪽이 u32 위치 레코드를 써. Rust에서 문자열은 UTF-8로 빌더에 붙이고, 하네스의 바이트 순회는 u8과 usize를 써.

Node 판정기는 고정한 Lair 행을 한 줄씩 확인한 다음 해당 함수 본문을 실행해. 기본값은 손 Rust, rs/rust, rs/llvm이야. `--lair-copy`는 지정 커밋의 `src/renderer/start-work.ts`가 들어 있는 디렉터리를 받아. 생략하면 로컬 Lair 저장소의 고정 커밋을 써.

```sh
python3 run.py cases --lair-copy /path/to/lair-copy
python3 run.py mutants --lair-copy /path/to/lair-copy
python3 run.py perf --rounds 5 --lair-copy /path/to/lair-copy
```

`PRUVC_RS`로 컴파일러 경로를 지정할 수 있어. LLVM은 `llvm_lto.bench_link_args`로 링크해. 스모크는 교대 실행의 호출 시간 중앙값과 프로세스 최대 RSS를 기록해. Linux는 `/usr/bin/time -v`, macOS는 `getrusage`를 써. 범위 밖 서명과 컴파일러 제약은 [NOTES.draft.md](NOTES.draft.md)에 적었어.
