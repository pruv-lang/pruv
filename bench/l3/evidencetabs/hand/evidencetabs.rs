use std::collections::HashMap;

pub struct Step {
    pub tab_id: Option<String>,
    pub url: Option<String>,
    #[allow(dead_code)]
    pub human: bool,
}

pub struct Browser {
    pub steps: Option<Vec<Step>>,
}

pub struct Tab<'a> {
    pub tab_id: &'a str,
    pub url: &'a str,
}

/// Project tabs in first-seen order, using the last nonempty URL for each tab.
pub fn used_tabs(browser: Option<&Browser>) -> Vec<Tab<'_>> {
    let Some(steps) = browser.and_then(|browser| browser.steps.as_deref()) else {
        return Vec::new();
    };
    let mut tabs: Vec<Tab<'_>> = Vec::new();
    let mut slots: HashMap<&str, usize> = HashMap::new();
    for step in steps {
        let Some(id) = step.tab_id.as_deref().filter(|id| !id.is_empty()) else {
            continue;
        };
        let url = step.url.as_deref().filter(|url| !url.is_empty());
        if let Some(&index) = slots.get(id) {
            if let Some(url) = url {
                tabs[index].url = url;
            }
        } else {
            slots.insert(id, tabs.len());
            tabs.push(Tab { tab_id: id, url: url.unwrap_or("") });
        }
    }
    tabs
}
