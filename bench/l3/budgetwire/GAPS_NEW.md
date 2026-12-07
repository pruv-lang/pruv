# 컴파일 및 ABI 대체 형태

| 시도한 형태 | 백엔드 | 코드와 진단 | 대체 |
| --- | --- | --- | --- |
| 루트 `Vec<Option<Size>>` 매개변수 | rs/rust, rs/llvm | `type/entry_signature` — `host entry crate::size_slots cannot have the type Vec<Option<crate::Size>> in parameter slots` | `Vec<SizeSlot>`, LMAPRR-G1 / LMAPSC-G1 |
| 루트 `sender_ref`의 `turn_ref: Option<BudgetRef>` 및 `ref_of_delegation`의 `resolved: Option<BudgetRef>` | rs/rust, rs/llvm | `type/entry_signature` — `host entry crate::sender_ref cannot have the type Option<crate::BudgetRef> in parameter turn_ref`, `host entry crate::ref_of_delegation cannot have the type Option<crate::BudgetRef> in parameter resolved` | 존재 여부를 입력으로 받아 전달 가드를 반환. 호스트가 원래 참조를 전달 |
| `let item: QItem = vec_get::<QItem>(own, i)` | rs/rust, rs/llvm | `type/foreign_owned_type` — `vec_get cannot copy crate::QItem` | `vec_get`에서 필요한 필드를 직접 읽음 |
| 계약 식의 `size_rank(Size)` 호출 | rs/rust, rs/llvm | `type/call_in_contract` — `function crate::size_rank cannot be expanded in a contract: its parameters are not all i64, usize, bool, arrays of i64, u8 or bool, or structs` | 열거형의 순서 조건을 계약에 직접 명시 |
| LLVM ABI 레코드에 공개 Rust `QState`·`Size`를 직접 삽입 | rs/llvm Rust 링크 하네스 | `rustc E0308` — `expected pruv_elements::QState, found port::QState` 및 `expected pruv_elements::Size, found port::Size` | 하네스가 열거형 항목별로 ABI 타입을 변환 |
