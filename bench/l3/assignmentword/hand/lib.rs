fn is_letter_or_underscore(unit: u16) -> bool {
    (65..=90).contains(&unit) || (97..=122).contains(&unit) || unit == 95
}

pub fn is_assignment(token: &[u16]) -> bool {
    let Some(equal) = token.iter().position(|&unit| unit == 61) else {
        return false;
    };
    let Some((&first, rest)) = token[..equal].split_first() else {
        return false;
    };
    is_letter_or_underscore(first)
        && rest
            .iter()
            .all(|&unit| is_letter_or_underscore(unit) || (48..=57).contains(&unit))
}
