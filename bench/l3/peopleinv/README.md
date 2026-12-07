# peopleinv

Lair 커밋 `512ea1d47`의 참여자·초대 화면과 원격 상태 텍스트에서 순수 결정 로직 16개를 수작업 Rust와 Pruv로 옮겼다. 판정기는 아래 원문 줄을 로컬 복사본에서 잘라 TypeScript 타입을 제거한 뒤 평가한다. `run.py`는 모든 발췌가 연속된 원문 줄인지 검사한다.

| 원본 | 진입점과 결과 |
| --- | --- |
| `people-ui.ts` 71–78, 81, 84–88 | `remaining`은 만료 또는 일·시간·분, `identity_text`는 이메일 또는 U+2026 접두사를 붙인 꼬리, `device_count`는 단순 기기 수 또는 상한을 포함한 기기 수 |
| `people-ui.ts` 179–180, 184 | `visible_people`, `here_people`, `project_invites`는 원래 순서의 ID 벡터 |
| `people-ui.ts` 239–251 | `reach`는 `ReachKind` |
| `remote-status-text.ts` 6–36 | `problem_text`는 선택적 문자열, `enable_notice`는 조각 벡터(제목, 실패들; 호스트가 " · "로 이음), `listen_failures`는 Tailscale, Cloudflare 순서의 실패 텍스트 벡터 |
| `people-ui.ts` 262–263, 288 | `candidates`는 선택 가능한 ID 벡터, `who_reset`은 선택 ID 또는 호스트의 신규 사람 값, `create_disabled`는 비활성화 여부 |
| `people-ui.ts` 305, 314 | `device_names`는 최초 일치 기기의 비어 있지 않은 이름 벡터, `open_device_invites`는 열린 기기 초대 ID 벡터 |
| `people-ui.ts` 368–376 | `device_draw`는 `DrawKind` |

`Vec<Person>`에는 `Vec<Access>`와 `Vec<String>`이 들어간다. 프로젝트 참여 여부는 접근 목록에서 계산한다. `Vec<Invite>`는 `project_id: Option<String>`과 `has_role: bool` 및 `role: Role`을 사용한다(LMAPSC-G1/7b). 기기 조회의 알려진 ID와 이름 벡터는 길이가 같다. Pruv 진입점은 저장형 레코드와 Vec·Option을 사용하고, 수작업 Rust는 읽기 전용 입력을 슬라이스와 참조로 빌린다. 수작업 Rust는 바이트를 u8, 위치를 usize로 순회하며 i64로 확장하지 않는다(LMAPHE-S1). 이름 검증에는 LMAPRB-P2의 JS trim 공백 표를 적용한다.

호스트는 Date.parse 차이 및 NaN 처리, 신원 유무, i18n 레이블, wireLocal, 실제 사용 가능한 웹 출처, 프로젝트 이름과 숨겨진 프로젝트 행, DOM, 확인 창, IPC 및 JSON seen 서명을 담당한다. 호스트는 `ReachKind::Off`와 `Failed`를 `row-remote-door`, `NoWebOrigin`을 `row-remote-address`에 연결한다. 케이스 패킷은 판정기와 하네스 사이에서만 사용한다.

## 실행

PC Linux의 저장소 루트에서 실행한다. Node의 `node:module.stripTypeScriptTypes`, 빌드된 rs 컴파일러, rustc 및 clang이 필요하다. `--lair-copy`는 `src/renderer/`를 포함하는 고정 소스 디렉터리다.

```sh
python3 bench/l3/peopleinv/run.py --only structure
python3 bench/l3/peopleinv/run.py --only cases --lair-copy .briefs/lair --seed 1 --random 4000
python3 bench/l3/peopleinv/run.py --only mutants --lair-copy .briefs/lair
python3 bench/l3/peopleinv/run.py --only perf --rounds 9
node bench/l3/peopleinv/judge.mjs .briefs/lair --print-cuts
```

기본 케이스는 경계값과 고정 시드의 무작위 입력 4,000개를 포함한다. 변이 실행기는 소스 편집 17개를 대조하고 생존 변이를 출력한다. 성능은 **smoke, PC Linux**로, `remaining-tiny`(−1 ms~30일), `reach-S`(0~32 출처), `here_people-S`(0~32명), `here_people-M`(0~256명)을 측정한다. 사람 입력은 접근 항목 0~8개를 사용한다. 각 실행은 새 자식 프로세스에서 한 셀의 한 레인만 측정하고, 라운드 시간 중앙값·할당 횟수·최대 RSS(Linux KiB)와 hand 대비 비율을 보고한다.
