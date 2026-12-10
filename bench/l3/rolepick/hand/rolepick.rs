// LMAP-ACW hand Rust: Lair dc75b4738 src/shared/role-policy.ts and src/logic/role-policy-core.ts — tierOf,
// pickEffort, fillSlot, fillPreset (roles part and the preset's own rules), mergeRoleSlots, appUse, roleDefaultMode,
// with ROLE_IDS / OPTIONAL_ROLES / PRESETS and ENGINE_IDS (src/shared/contracts.ts:466) as matches over enums.
// This is the shape reference for root.pruv. `efforts?: string[]` is a Vec with empty = absent (pickEffort reads
// `!efforts?.length`, so undefined and [] behave the same). `toLowerCase()` is ASCII A..Z (KD-2).
#![allow(dead_code)]

const ROLES: usize = 9;
const MAX_ITEMS: usize = 1073741824;

// the variants of each enum are in the TS order
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RoleId { Research, Design, Implement, Verify, Review, Chores, Debate, Docs, Translate }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RoleUse { Delegate, Main, Off }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WorkerMode { Research, Generate, Write, Check }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EngineId { Codex, Claude, Agy, Grok, Opencode, Kiro, Qwen, Gemini, Copilot, Cursor }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ModelTier { Cheap, Mid, Strong }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EffortLevel { Low, Medium, High }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PresetId { Save, Balanced, Best, LairDev }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Frequency { Low, Normal, High }

// one old slot field of a layer: Inherit is `undefined`, Clear is `null`
#[derive(Clone, Copy)]
pub enum Field { Inherit, Clear, Set(i64) }

// the targets list of a layer, the same three states
pub enum ListField { Inherit, Clear, Set(Vec<i64>) }

pub struct Layer { pub targets: ListField, pub first: Field, pub second: Field }

pub struct AvailableModel { pub engine: EngineId, pub model: String, pub efforts: Vec<String>, pub modes: Vec<WorkerMode> }

// PresetSlot.example (no preset sets it; fill_slot takes it next to the slot)
pub struct Example { pub engine: EngineId, pub pattern: String }

#[derive(Clone, Copy)]
pub struct PresetSlot { pub tier: ModelTier, pub effort: Option<EffortLevel>, pub other_engine: bool }

#[derive(Clone, Copy)]
pub struct PresetRole { pub role_use: RoleUse, pub first: Option<PresetSlot>, pub second: Option<PresetSlot> }

pub struct RoleTarget { pub engine: EngineId, pub model: String, pub effort: Option<String> }

// one role of a filled preset (targets None: `null`)
pub struct RoleFill { pub role_use: RoleUse, pub targets: Option<Vec<RoleTarget>> }

// PRESETS[id].rules (allowedTargets is not part of a preset)
pub struct PresetRules { pub frequency: Frequency, pub review_rounds: usize, pub allow_write: bool, pub main_applies: bool, pub notes: String }

// ---------------------------------------------------------------- tables
// ROLE_IDS[i]
pub fn role_at(i: usize) -> RoleId {
    if i == 0 { RoleId::Research } else if i == 1 { RoleId::Design } else if i == 2 { RoleId::Implement }
    else if i == 3 { RoleId::Verify } else if i == 4 { RoleId::Review } else if i == 5 { RoleId::Chores }
    else if i == 6 { RoleId::Debate } else if i == 7 { RoleId::Docs } else { RoleId::Translate }
}

// the text of a RoleId
pub fn role_id(role: RoleId) -> String {
    match role {
        RoleId::Research => String::from("research"),
        RoleId::Design => String::from("design"),
        RoleId::Implement => String::from("implement"),
        RoleId::Verify => String::from("verify"),
        RoleId::Review => String::from("review"),
        RoleId::Chores => String::from("chores"),
        RoleId::Debate => String::from("debate"),
        RoleId::Docs => String::from("docs"),
        RoleId::Translate => String::from("translate"),
    }
}

// OPTIONAL_ROLES.has(role)
pub fn is_optional_role(role: RoleId) -> bool {
    role == RoleId::Debate || role == RoleId::Docs || role == RoleId::Translate
}

// the text of an EngineId (ENGINE_IDS)
pub fn engine_id(engine: EngineId) -> String {
    match engine {
        EngineId::Codex => String::from("codex"),
        EngineId::Claude => String::from("claude"),
        EngineId::Agy => String::from("agy"),
        EngineId::Grok => String::from("grok"),
        EngineId::Opencode => String::from("opencode"),
        EngineId::Kiro => String::from("kiro"),
        EngineId::Qwen => String::from("qwen"),
        EngineId::Gemini => String::from("gemini"),
        EngineId::Copilot => String::from("copilot"),
        EngineId::Cursor => String::from("cursor"),
    }
}

// ---------------------------------------------------------------- mergeRoleSlots
// The slots are one source (base, or the targets of the last layer that wrote targets) plus the layer that last wrote
// slot 0 / slot 1 after it; a slot past the source end that only slot 1 fills is a hole (`slots[1] = x` on an empty
// array), dropped like null.
pub fn merge_role_slots(base: &[i64], layers: &[Layer]) -> Vec<i64> {
    let mut source: Option<usize> = None;
    let mut first: Option<usize> = None;
    let mut second: Option<usize> = None;
    let mut n: usize = base.len();
    let mut k: usize = 0;
    while k < layers.len() {
        let layer: &Layer = &layers[k];
        match &layer.targets {
            ListField::Inherit => {
                match layer.first {
                    Field::Inherit => {}
                    _ => { first = Some(k); }
                }
                match layer.second {
                    Field::Inherit => {}
                    _ => { second = Some(k); }
                }
            }
            ListField::Clear => {
                source = Some(k);
                n = 0;
                first = None;
                second = None;
            }
            ListField::Set(items) => {
                source = Some(k);
                n = items.len();
                // a list size bound (the same as the Pruv proof's); it never fires
                if n > MAX_ITEMS {
                    n = MAX_ITEMS;
                }
                first = None;
                second = None;
            }
        }
        k += 1;
    }
    let mut size = n;
    if first.is_some() && size < 1 {
        size = 1;
    }
    if second.is_some() && size < 2 {
        size = 2;
    }
    let mut out: Vec<i64> = Vec::with_capacity(size);
    let mut i: usize = 0;
    while i < size {
        let mut written: Option<Field> = None;
        if i == 0 {
            match first {
                Some(w) => { written = Some(layers[w].first); }
                None => {}
            }
        } else if i == 1 {
            match second {
                Some(w) => { written = Some(layers[w].second); }
                None => {}
            }
        }
        match written {
            Some(field) => {
                match field {
                    Field::Set(v) => { out.push(v); }
                    _ => {}
                }
            }
            None => {
                if i < n {
                    match source {
                        None => { out.push(base[i]); }
                        Some(s) => {
                            match &layers[s].targets {
                                ListField::Set(items) => {
                                    if i < items.len() {
                                        out.push(items[i]);
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
        }
        i += 1;
    }
    out
}

// ---------------------------------------------------------------- appUse / roleDefaultMode
pub fn app_use(role: RoleId) -> RoleUse {
    if is_optional_role(role) {
        return RoleUse::Off;
    }
    if role == RoleId::Design || role == RoleId::Verify { RoleUse::Main } else { RoleUse::Delegate }
}

pub fn role_default_mode(role: RoleId) -> WorkerMode {
    if role == RoleId::Implement {
        return WorkerMode::Write;
    }
    if role == RoleId::Chores || role == RoleId::Docs || role == RoleId::Translate {
        return WorkerMode::Generate;
    }
    WorkerMode::Research
}

// ---------------------------------------------------------------- tierOf
fn lower(b: u8) -> u8 {
    if b >= 65 && b <= 90 { b + 32 } else { b }
}

// t.toLowerCase().includes(pat), byte-wise on UTF-8 (a code point match is a byte match)
fn contains_fold(t: &str, pat: &str) -> bool {
    let (t, p) = (t.as_bytes(), pat.as_bytes());
    let n = t.len();
    let m = p.len();
    if m > n {
        return false;
    }
    let mut i: usize = 0;
    while i <= n - m {
        let mut j: usize = 0;
        while j < m && lower(t[i + j]) == p[j] {
            j += 1;
        }
        if j == m {
            return true;
        }
        i += 1;
    }
    false
}

pub fn tier_of(model: &str) -> ModelTier {
    let cheap: [&str; 8] = ["haiku", "luna", "mini", "flash", "fast", "terra", "small", "lite"];
    let strong: [&str; 5] = ["opus", "fable", "astra", "ultra", "max"];
    let mut k: usize = 0;
    while k < 8 {
        if contains_fold(model, cheap[k]) {
            return ModelTier::Cheap;
        }
        k += 1;
    }
    k = 0;
    while k < 5 {
        if contains_fold(model, strong[k]) {
            return ModelTier::Strong;
        }
        k += 1;
    }
    ModelTier::Mid
}

// ---------------------------------------------------------------- pickEffort
// w is the word of the level (low / medium / high)
fn is_level(w: &str, level: EffortLevel) -> bool {
    match level {
        EffortLevel::Low => w == "low",
        EffortLevel::Medium => w == "medium",
        EffortLevel::High => w == "high",
    }
}

// an owned copy of a text
fn own(w: &str) -> String {
    String::from(w)
}

pub fn pick_effort(level: Option<EffortLevel>, efforts: &[String]) -> Option<String> {
    let n = efforts.len();
    let want: EffortLevel = match level {
        Some(l) => l,
        None => return None,
    };
    if n == 0 {
        return None;
    }
    let mut i: usize = 0;
    while i < n {
        if is_level(&efforts[i], want) {
            return Some(own(&efforts[i]));
        }
        i += 1;
    }
    match want {
        EffortLevel::Low => Some(own(&efforts[0])),
        EffortLevel::High => Some(own(&efforts[n - 1])),
        EffortLevel::Medium => Some(own(&efforts[n / 2])),
    }
}

// ---------------------------------------------------------------- fillSlot
fn has_mode(m: &AvailableModel, mode: WorkerMode) -> bool {
    let n = m.modes.len();
    let mut i: usize = 0;
    while i < n {
        if m.modes[i] == mode {
            return true;
        }
        i += 1;
    }
    false
}

// the item is in `usable`: it has the mode and, for otherEngine, another engine than avoid
fn usable(m: &AvailableModel, mode: WorkerMode, other: bool, avoid: Option<EngineId>) -> bool {
    if !has_mode(m, mode) {
        return false;
    }
    if !other {
        return true;
    }
    match avoid {
        Some(e) => m.engine != e,
        None => true,
    }
}

// usable.find(item => tierOf(item.model) === tier)
fn find_tier(tier: ModelTier, mode: WorkerMode, other: bool, avoid: Option<EngineId>, models: &[AvailableModel]) -> Option<usize> {
    let n = models.len();
    let mut i: usize = 0;
    while i < n {
        let m: &AvailableModel = &models[i];
        if usable(m, mode, other, avoid) && tier_of(&m.model) == tier {
            return Some(i);
        }
        i += 1;
    }
    None
}

// usable.find(item => item.engine === example.engine && item.model.toLowerCase().includes(example.pattern))
fn find_example(example: &Example, mode: WorkerMode, other: bool, avoid: Option<EngineId>, models: &[AvailableModel]) -> Option<usize> {
    let n = models.len();
    let mut i: usize = 0;
    while i < n {
        let m: &AvailableModel = &models[i];
        if usable(m, mode, other, avoid) && m.engine == example.engine && contains_fold(&m.model, &example.pattern) {
            return Some(i);
        }
        i += 1;
    }
    None
}

// the index of `chosen`: the example, else the slot tier, else (cheap / strong) mid
fn choose_slot(slot: PresetSlot, example: &Option<Example>, mode: WorkerMode, models: &[AvailableModel],
               avoid: Option<EngineId>) -> Option<usize> {
    let mut chosen: Option<usize> = None;
    match example {
        Some(x) => { chosen = find_example(x, mode, slot.other_engine, avoid, models); }
        None => {}
    }
    match chosen {
        Some(c) => return Some(c),
        None => {}
    }
    chosen = find_tier(slot.tier, mode, slot.other_engine, avoid, models);
    match chosen {
        Some(c) => return Some(c),
        None => {}
    }
    if slot.tier == ModelTier::Cheap || slot.tier == ModelTier::Strong {
        return find_tier(ModelTier::Mid, mode, slot.other_engine, avoid, models);
    }
    None
}

// the target built from the chosen model; an empty effort word is dropped (`effort ? { effort } : {}`)
fn target_of(m: &AvailableModel, level: Option<EffortLevel>) -> RoleTarget {
    let mut effort: Option<String> = None;
    match pick_effort(level, &m.efforts) {
        Some(e) => {
            if e.len() > 0 {
                effort = Some(e);
            }
        }
        None => {}
    }
    RoleTarget { engine: m.engine, model: own(&m.model), effort }
}

pub fn fill_slot(slot: PresetSlot, example: &Option<Example>, mode: WorkerMode, models: &[AvailableModel],
                 avoid: Option<EngineId>) -> Option<RoleTarget> {
    match choose_slot(slot, example, mode, models, avoid) {
        Some(c) => Some(target_of(&models[c], slot.effort)),
        None => None,
    }
}

// ---------------------------------------------------------------- PRESETS
fn slot_of(tier: ModelTier, effort: EffortLevel) -> PresetSlot {
    PresetSlot { tier, effort: Some(effort), other_engine: false }
}

fn other_slot(tier: ModelTier, effort: EffortLevel) -> PresetSlot {
    PresetSlot { tier, effort: Some(effort), other_engine: true }
}

fn cheap_low() -> PresetSlot {
    slot_of(ModelTier::Cheap, EffortLevel::Low)
}

fn mid_medium() -> PresetSlot {
    slot_of(ModelTier::Mid, EffortLevel::Medium)
}

fn strong_high() -> PresetSlot {
    slot_of(ModelTier::Strong, EffortLevel::High)
}

fn one(first: PresetSlot) -> PresetRole {
    PresetRole { role_use: RoleUse::Delegate, first: Some(first), second: None }
}

fn two(first: PresetSlot, second: PresetSlot) -> PresetRole {
    PresetRole { role_use: RoleUse::Delegate, first: Some(first), second: Some(second) }
}

fn main_role() -> PresetRole {
    PresetRole { role_use: RoleUse::Main, first: None, second: None }
}

fn off_role() -> PresetRole {
    PresetRole { role_use: RoleUse::Off, first: None, second: None }
}

// PRESETS.save.roles[role]
fn save_role(role: RoleId) -> PresetRole {
    match role {
        RoleId::Research => two(cheap_low(), other_slot(ModelTier::Cheap, EffortLevel::Low)),
        RoleId::Design => main_role(),
        RoleId::Implement => one(mid_medium()),
        RoleId::Verify => one(cheap_low()),
        RoleId::Review => main_role(),
        RoleId::Chores => one(cheap_low()),
        _ => off_role(),
    }
}

// PRESETS.balanced.roles[role]
fn balanced_role(role: RoleId) -> PresetRole {
    match role {
        RoleId::Research => two(cheap_low(), other_slot(ModelTier::Mid, EffortLevel::Medium)),
        RoleId::Design => main_role(),
        RoleId::Implement => one(mid_medium()),
        RoleId::Verify => one(mid_medium()),
        RoleId::Review => one(strong_high()),
        RoleId::Chores => one(cheap_low()),
        _ => off_role(),
    }
}

// PRESETS.best.roles[role]
fn best_role(role: RoleId) -> PresetRole {
    match role {
        RoleId::Research => one(mid_medium()),
        RoleId::Design => main_role(),
        RoleId::Implement => one(strong_high()),
        RoleId::Verify => one(slot_of(ModelTier::Mid, EffortLevel::High)),
        RoleId::Review => two(strong_high(), other_slot(ModelTier::Strong, EffortLevel::High)),
        RoleId::Chores => one(cheap_low()),
        RoleId::Debate => two(strong_high(), other_slot(ModelTier::Strong, EffortLevel::High)),
        _ => off_role(),
    }
}

// PRESETS['lair-dev'].roles[role]
fn lair_dev_role(role: RoleId) -> PresetRole {
    match role {
        RoleId::Research => one(PresetSlot { tier: ModelTier::Cheap, effort: None, other_engine: false }),
        RoleId::Design => main_role(),
        RoleId::Implement => one(mid_medium()),
        RoleId::Verify => one(mid_medium()),
        RoleId::Review => one(strong_high()),
        RoleId::Chores => one(cheap_low()),
        RoleId::Debate => one(strong_high()),
        _ => off_role(),
    }
}

fn preset_role(id: PresetId, role: RoleId) -> PresetRole {
    match id {
        PresetId::Save => save_role(role),
        PresetId::Balanced => balanced_role(role),
        PresetId::Best => best_role(role),
        PresetId::LairDev => lair_dev_role(role),
    }
}

// PRESETS[id].rules (notes: DEV_RULES_MARKER for lair-dev)
pub fn preset_rules(id: PresetId) -> PresetRules {
    match id {
        PresetId::Save => PresetRules { frequency: Frequency::Low, review_rounds: 0, allow_write: true, main_applies: false, notes: String::new() },
        PresetId::Balanced => PresetRules { frequency: Frequency::Normal, review_rounds: 1, allow_write: true, main_applies: false, notes: String::new() },
        PresetId::Best => PresetRules { frequency: Frequency::Normal, review_rounds: 2, allow_write: true, main_applies: false, notes: String::new() },
        PresetId::LairDev => PresetRules { frequency: Frequency::Normal, review_rounds: 2, allow_write: true, main_applies: false, notes: String::from("dev-rules") },
    }
}

// ---------------------------------------------------------------- fillPreset (roles part)
fn fill_role(def: PresetRole, mode: WorkerMode, models: &[AvailableModel]) -> RoleFill {
    let none: Option<Example> = None;
    let mut targets: Vec<RoleTarget> = Vec::new();
    let mut avoid: Option<EngineId> = None;
    match def.first {
        Some(s) => {
            match fill_slot(s, &none, mode, models, None) {
                Some(t) => {
                    avoid = Some(t.engine);
                    targets.push(t);
                }
                None => {}
            }
        }
        None => {}
    }
    match def.second {
        Some(s) => {
            match fill_slot(s, &none, mode, models, avoid) {
                Some(t) => { targets.push(t); }
                None => {}
            }
        }
        None => {}
    }
    if def.role_use == RoleUse::Delegate && targets.len() > 0 {
        return RoleFill { role_use: def.role_use, targets: Some(targets) };
    }
    RoleFill { role_use: def.role_use, targets: None }
}

pub fn fill_preset(id: PresetId, models: &[AvailableModel]) -> Vec<RoleFill> {
    let mut roles: Vec<RoleFill> = Vec::with_capacity(ROLES);
    let mut i: usize = 0;
    while i < ROLES {
        let role = role_at(i);
        roles.push(fill_role(preset_role(id, role), role_default_mode(role), models));
        i += 1;
    }
    roles
}
