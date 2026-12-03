# TIDY-HW2-2 노트 (하네스 판정기: 건너뛴 입력이 통과로 새지 않게)

작업트리 /Users/spica4345/Projects/.lair-worktrees/pruv-7bf4048d, 브랜치 lair/read-and-do-that-bundle-7bf4, 기준 52a51cd0.
근거: docs/notes/health_2026-12-04.md HW2-2 줄(90·112행).

## 고친 파일 (소유 경로)
- tests/diff_trace.py
- tests/diff_compilers.py
- tests/golden.py
- tools/perf_gate.py (perf 관문)
- ci/m3/compare_spike.py (compare_spike)
- tests/golden/*.txt 7개 (오래된 키 84줄 삭제, --update-golden 결과)

## 항목별 변경
1. diff_trace: 허용된 솔버 차이(same_query_dropped·same_query_unknown)가 Rust 시도를 Py 시도로 통째로 바꾸던 것을,
   두 시도가 result/status/reason_unknown 말고는 같을 때만 바꾸게 했다(smt2·seed·rlimit·timeout_ms·lemmas 다르면 diff).
   비교 안 한 케이스(py_recursion, 재시도 뒤 "not comparable here" 로 남은 flaky_unknown)는 "== dropped cases (N, cap 3) =="
   로 세고 나열하며, --vs-py 실행에서 3개를 넘으면 실패. --self-test.
2. diff_compilers: compilers_skip_llvm 을 {모드 라벨: 사유} 로만 받는다. true·문자열 같은 입력 전체 값이나 없는 모드 라벨은
   입력 오류. 지금 이 칸을 쓰는 spec 은 없다. --self-test.
3. perf_gate: 입력 파일마다 time 축과, 그 파일의 비례 축마다 size M·L 칸이 있어야 한다. 빠지면 "required missing" 으로 실패.
   --self-test.
4. golden: 완전 실행(--modes 없음, backend both)에서 이번에 안 나온 저장 키가 있으면 실패. 대상은 그 입력이 이번에 돌았거나
   그 그룹이 돌았던 키(fuzz·mutation 변형 입력, --only 로 좁힌 그룹 밖, input 그룹은 제외). --update-golden 은 그 키를 지운다.
   --self-test.
5. compare_spike: --list 고정 목록과 samples/*.pruv 집합이 다르면 각 차이를 error 로 찍고 실패. --self-test.

## 확인
- 자체 시험 5개 모두 PASS.
- perf_gate: tools/testdata/perf_cells_p31.json PASS, perf_cells_fail.json FAIL(전과 같음, required missing 0).
- compare_spike 평소 실행: 목록 오류 0. 단 rc=1 — 고치기 전 원본도 같은 rc=1(SMT timeout/rlimit 옵션 차이로 smt_same=0,
  verdict_same 52/58). 이번 범위 밖의 기존 실패라 따로 보고.
- m3_all --quick: 처음엔 새 golden 규칙이 지워진 must_reject 파일 11개(git 에서 D) 키와 r6o_7_lemma [--no-verify]
  (모드가 r6o_7_lemma_nv 로 옮겨감) 키를 잡아 7단계 실패. --update-golden(prune 없이)으로 84줄 삭제 뒤 22단계 모두 ok
  (Mac, main 의 release 바이너리 — main HEAD 52a51cd0 = 기준, pruvc-rs 변경 없음. PC 칸은 rc91 busy).
- run_all --list-rows 결과가 tests/run_all_rows.txt 와 같음.

## 감사
- Codex review 감사(ff8bb396, gpt-6.2-astra xhigh, Codex 2 계정): 필수 9건, 모두 반영.
  1 golden 갱신이 빌드·실행 오류로 빠진 키까지 지움 → Golden.stale(): 같은 입력의 다른 모드가 돌았거나 입력 파일이
    체크아웃에 없을 때만 지운다. 2 --only 로 고른 그룹이 0건이면 검사 안 됨 → only_groups 를 필수 그룹에 넣음.
  3 diff_compilers --b py 가 rs 키를 빠졌다고 봄 → --b 가 rs 가 아니면 규칙 끔. 4 음수·문자열 fuzz 시드 →
    fuzz·mutate 그룹을 그룹 단위 검사에서 뺌. 5 diff_trace same_except 의 False == 0 → canon() 비교.
  6 --vs-py 에서 fuzz 생성 예외가 안 셈 → 제외 수에 넣고 나열. 7 compilers_skip_llvm null 통과·{} 오류 → 반대로.
  8 compare_spike --list 중복 이름 통과 → 오류. 9 윈도 드라이브가 다르면 relpath 예외 → 절대 경로로.
  자체 시험에 lemmas False/0, 생성 예외 초과, null·빈 맵, 중복 이름, 빈 --only 그룹 경우를 더했다.
- 고친 뒤 m3_all --quick golden 단계 9개(parse·check·trace·trace_infer·llvm·rust·compilers·input_replay·standalone)
  다시 ok. abi 단계는 golden 의 --only·갱신 경로를 안 써서 다시 안 돌림(첫 실행에서 ok).
- 확인 감사(972bc0a3, 같은 모델·계정): 9건 중 4·5·7·8 FIXED. 1·6·9 NOT FIXED, 2·3 FIXED 지만 새 필수 지적 → 그 5건만 고침.
  1 bench 케이스 키(bench/pruv_agg/…)가 실제 경로(bench/solutions/…)와 달라 두 백엔드 다 실패하면 갱신이 지움 →
    Golden.planned: 이번 실행이 시도한 입력은 stale 이 아님(diff_compilers 가 채움).
  2 --only X --no-default-inputs 가 X 키를 필수로 봄 → no_default_inputs 를 from_args 전에 적용.
  3 --b py 가 검사를 통째로 끔·rs 갱신이 @py 키를 지울 수 있음 → Golden.mode_ok: rs 실행은 '@' 없는 모드,
    py 실행은 '@py' 모드만 필수.
  6 생성 예외가 합계만 나옴 → fuzz:<seed>:<idx> 마다 한 줄. 9 다른 드라이브의 상대 --golden → abspath 로 출력.
  golden 자체 시험에 모드 거르기·시도한 입력 경우를 더함. 자체 시험 3개 PASS, m3_all --quick --only
  compilers,trace,trace_infer 모두 ok(compilers 8276 일치, 0 saved keys not run). 감사는 여기서 끝(brief: 확인 1회).

## 지운 임시 파일
- /tmp/hw22_spike.log, /tmp/hw22_spike_orig.log, /tmp/hw22_m3.log, /tmp/hw22_m3b.log, /tmp/hw22_m3c.log,
  /tmp/hw22_upd.log, /tmp/hw22_keys.txt, /tmp/hw22_rows.txt
- 감사 뒤 다시 돌린 것: /tmp/hw22_m3d.log, /tmp/hw22_m3e.log, /tmp/hw22_logs1/, /tmp/hw22_logs2/,
  /tmp/hw22_m3f.log, /tmp/hw22_logs3/
- work/tidyhw22/audit.diff (감사용 diff, 커밋 전에 지움)
- $TMPDIR/m3_all_zw2uqhnw, m3_all_q2n2rb8p, m3_all_o2sedi3d (내 m3_all 로그 폴더)
- ci/m3/_hw22_orig.py (원본 비교용 사본, 바로 지움)
- PC 칸 사본은 따로 만들지 않음(linuxrun 공용 슬롯 5 사용).
