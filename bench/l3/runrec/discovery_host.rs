// Host adapters are shared by both ports. Only a stat call records a probe.
use std::collections::HashMap;
use std::cell::RefCell;

pub struct Observation {
    pub kind: u8,
    pub is_file: bool,
    pub mtime: f64,
    pub same: bool,
    pub within: bool,
    pub decoded: Option<String>,
}

#[derive(Default)]
struct World {
    work: String,
    observations: HashMap<String, Observation>,
    probes: Option<Vec<String>>,
    default_file: bool,
}

thread_local! {
    static WORLD: RefCell<World> = RefCell::new(World::default());
}

pub fn prepare(work: &str, observations: HashMap<String, Observation>) {
    WORLD.with(|world| *world.borrow_mut() = World { work: work.into(), observations, probes: Some(Vec::new()), default_file: false });
}

pub fn probes() -> Vec<String> {
    WORLD.with(|world| std::mem::take(world.borrow_mut().probes.as_mut().unwrap()))
}

pub fn prepare_perf(work: &str) {
    WORLD.with(|world| *world.borrow_mut() = World { work: work.into(), default_file: true, ..World::default() });
}

pub fn stat(path: &str) -> (u8, bool, u64) {
    WORLD.with(|world| {
        let mut world = world.borrow_mut();
        if let Some(probes) = &mut world.probes {
            probes.push(path.into());
        }
        let default = if world.default_file { (1, true, 1.0f64.to_bits()) } else { (3, false, 0) };
        world.observations.get(path).map_or(default, |obs| (obs.kind, obs.is_file, obs.mtime.to_bits()))
    })
}

pub fn decode(path: &str) -> String {
    WORLD.with(|world| world.borrow().observations.get(path).and_then(|obs| obs.decoded.clone()).unwrap_or_default())
}

pub fn same(path: &str, work: &str) -> bool {
    WORLD.with(|world| {
        let world = world.borrow();
        assert_eq!(world.work, work);
        world.observations.get(path).is_some_and(|obs| obs.same)
    })
}

pub fn within(work: &str, path: &str) -> bool {
    WORLD.with(|world| {
        let world = world.borrow();
        assert_eq!(world.work, work);
        world.observations.get(path).is_some_and(|obs| obs.within)
    })
}

pub fn viewable(path: &str) -> bool {
    const PRIORITY_EXTENSIONS: &[&str] = &[
        "png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "ico", "heic", "avif", "tiff", "tif", "jfif",
        "md", "txt", "pdf", "docx", "doc", "csv", "xlsx", "xls", "rtf", "odt", "ppt", "pptx",
    ];
    let ext = path.rsplit('.').next().unwrap_or_default();
    PRIORITY_EXTENSIONS.iter().any(|kind| ext.eq_ignore_ascii_case(kind))
}
