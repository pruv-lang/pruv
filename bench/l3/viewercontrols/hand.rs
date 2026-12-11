pub enum Shown {
    None,
    Thumb,
    Original,
}

pub struct Navigation {
    pub previous_disabled: bool,
    pub next_disabled: bool,
    pub ordinal: usize,
}

pub struct Controls {
    pub multi: bool,
    pub navigation: Option<Navigation>,
    pub download_visible: bool,
    pub copy_visible: bool,
    pub copy_disabled: bool,
    pub zoom_disabled: bool,
}

pub fn controls(
    index: usize,
    total: usize,
    can_download: bool,
    can_copy: bool,
    shown: Shown,
    copying: bool,
) -> Controls {
    let multi = total > 1;
    let navigation = if multi {
        Some(Navigation {
            previous_disabled: index == 0,
            next_disabled: index == total - 1,
            ordinal: index + 1,
        })
    } else {
        None
    };
    let copy_disabled = match shown {
        Shown::Original => copying,
        Shown::None => true,
        Shown::Thumb => true,
    };
    let zoom_disabled = match shown {
        Shown::None => true,
        Shown::Thumb => false,
        Shown::Original => false,
    };
    Controls {
        multi,
        navigation,
        download_visible: can_download,
        copy_visible: can_copy,
        copy_disabled,
        zoom_disabled,
    }
}
