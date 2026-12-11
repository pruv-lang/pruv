pub fn is_boundary(units: &[u16]) -> bool {
    if units.len() < 3 {
        return false;
    }
    let first = units[0];
    if !(first == 0x002d
        || first == 0x2013
        || first == 0x2014
        || first == 0x002a
        || first == 0x003d
        || first == 0x005f)
    {
        return false;
    }
    units.iter().all(|&unit| unit == first)
}
