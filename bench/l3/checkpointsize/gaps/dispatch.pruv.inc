        if op.kind == 5 {
            match take_large_notice(inout s, op.key, op.value != 0) {
                Some(key) => { r = Row { kind: 5, key: move key, value: 0 }; }
                None => { r = row(5, -1); }
            }
        }
