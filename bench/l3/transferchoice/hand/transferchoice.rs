pub struct CardDecision {
    pub choices: i64,
    pub available: usize,
}

pub fn choices_for(state: i64) -> i64 {
    if state == 0 { return 12; }
    if state == 1 || state == 3 { return 324; }
    if state == 2 { return 234; }
    if state == 4 { return 2; }
    return 0;
}

pub fn choice_ok(state: i64, choice: i64) -> bool {
    return (0 <= state && state <= 4 && choice == 2)
        || (state == 0 && choice == 1)
        || (1 <= state && state <= 3 && (choice == 3 || choice == 4));
}

pub fn item_state(origin: i64, same_update: i64, existing: i64) -> i64 {
    if origin == 1 {
        if same_update == 1 { return 2; }
        return 3;
    }
    if existing == 1 { return 1; }
    return 0;
}

pub fn card_decision(too_large: i64, existing: i64, available: usize, state: i64) -> CardDecision {
    if too_large == 1 || (existing == 0 && available <= 1024) {
        return CardDecision { choices: 2, available: available };
    }
    if existing == 0 {
        return CardDecision { choices: choices_for(state), available: available - 1 };
    }
    return CardDecision { choices: choices_for(state), available: available };
}

fn duplicate(keys: &[i64]) -> bool {
    let mut i: usize = 0;
    while i < keys.len() {
        let mut j: usize = 0;
        while j < i {
            if keys[i] == keys[j] { return true; }
            j = j + 1;
        }
        i = i + 1;
    }
    return false;
}

fn item_result(key: i64, choice: i64, item_keys: &[i64], states: &[i64]) -> i64 {
    let mut found = false;
    let mut j: usize = 0;
    while j < item_keys.len() {
        if item_keys[j] == key {
            if choice_ok(states[j], choice) { return 0; }
            found = true;
        }
        j = j + 1;
    }
    if found { return 3; }
    return 2;
}

pub fn chosen_valid(keys: &[i64], choices: &[i64], item_keys: &[i64], states: &[i64]) -> i64 {
    if duplicate(keys) { return 1; }
    let mut i: usize = 0;
    while i < keys.len() {
        let code = item_result(keys[i], choices[i], item_keys, states);
        if code != 0 { return code; }
        i = i + 1;
    }
    return 0;
}
