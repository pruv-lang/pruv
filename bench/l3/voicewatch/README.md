# LMAP-SB · 음성 대화 판정

Lair `13c1c163`의 `src/renderer/voice-chat.ts`에서 반복 문장·자동 보내기 차단·마이크 상태·탭·요청 지켜보기의 다섯 판정을 옮겼어. 원본의 카드를 비롯한 세션 조회, 마이크·읽기·타이머와 화면 갱신은 호스트가 맡아.

- `repeated`는 문장 끝에서 키를 끊고 ECMAScript 공백과 지정된 문장 부호를 빼. 손 Rust에서 바이트를 다루는 곳은 하네스의 UTF-8 입출력이고 `u8`과 `usize`를 써. 판정은 양쪽 모두 `for c in s.chars()`로 순회하면서 보충 평면 문자를 UTF-16 두 단위로 세. `char_indices`가 필요한 바이트 위치 순회의 언어 갭은 LMAPRB-P2에 있어.
- `auto_block`은 미완료, 반복, 카드 대기, 첨부 대기 순서로 처음 해당하는 이유를 돌려줘. `mic_state`와 `tap_step`은 같은 Phase를 받고 각자의 우선순위를 적용해.
- `watch_step`은 호스트가 선택한 turn과 원래 순서의 승인 목록을 받아. `unknown_steer`는 요청 ID가 turn 자체의 ID와 다르고, 그 요청의 추가 지시 전송 상태가 불명일 때만 참이야. `fallback_noticed`는 호스트가 `turn.id + ":waiting"`을 이미 읽었는지 나타내. `Wait`는 큐에 남은 요청, `Missing`은 타이머를 다시 걸어야 하는 요청이야. 호스트는 `Missing`의 남은 시간에 50ms를 더해. `Notice`는 필터링 전 승인 위치를, `NoticeWaiting`은 가상 승인 안내를 뜻해. turn 선택·지켜보기 ID 갱신·종료는 호스트가 적용해.
- 벤치 범위는 글 UTF-8 16,000바이트 이하, 승인·읽은 ID 목록 각각 64개 이하, 경과 시간 ±86,400,000ms야. R-6p-21의 `WatchLists` 레코드에 두 벡터를 담아 전달해. 승인 인덱스는 양쪽에서 `usize`로 순회하고 Pruv의 enum 반환에서 `i64`로 전달해.

Pruv 저장소의 `pruvc-rs/target/release/pruvc`가 기본이야. 다른 빌드는 `PRUVC_RS`로 지정해. Node는 `stripTypeScriptTypes`를 지원하는 버전을 써. 이 디렉터리에서 다음을 실행하면 돼.

```sh
python3 run.py cases --lair-copy /path/to/lair-copy
python3 run.py mutants --lair-copy /path/to/lair-copy
python3 run.py perf --lair-copy /path/to/lair-copy
```

`--lair-copy`에는 고정 커밋의 `src/renderer/voice-chat.ts`가 들어 있어야 해. 생략하면 `_lair` 또는 로컬 Lair Git에서 원본을 찾아. judge가 고정 줄을 대조한 뒤 그 줄을 실행해. `cases`는 손 Rust와 두 백엔드를 비교하고, `mutants`는 rs/rust에서 증명 실패나 출력 차이로 변형을 잡아. 두 KD 행은 UTF-16과 스칼라 단위의 차이를 별도 사양과 대조해.

`perf`는 교대 실행한 시간 중앙값과 프로세스 max RSS를 비교하는 스모크야. Rust 할당·재할당 호출 수는 계측한 별도 빌드에서 세며, LLVM의 C 런타임 직접 할당은 RSS로 봐. 승인 레코드 벡터의 rs/llvm 성능은 GAPFIX-3C 때문에 게이트에서 제외해.
