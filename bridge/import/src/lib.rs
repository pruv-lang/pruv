//! Node-API jobs for Claude import and JPEG preprocessing.
use napi::{bindgen_prelude::{AsyncTask, Buffer, TypeName, ToNapiValue, Uint8Array}, Env, Error, Result, Task};
use std::panic::{catch_unwind, AssertUnwindSafe};
use napi_derive::napi;

#[allow(dead_code, unused_imports, clippy::all)]
#[path = "../target/claude.rs"]
mod claude;

#[napi]
pub const API_VERSION: u32 = 3;

#[napi(object)]
pub struct Edge {
    pub data: Uint8Array,
    pub cut: bool,
}

#[napi(object)]
pub struct Tail {
    pub title: Option<String>,
    pub last_at: Option<String>,
}

#[napi(object)]
pub struct Turn {
    pub prompt: String,
    pub reply: String,
    pub created_at: Option<String>,
    pub completed_at: Option<String>,
    pub tools: u32,
    pub clipped: Option<bool>,
}

#[napi(object)]
pub struct Record {
    pub turns: Vec<Turn>,
    pub omitted_before: bool,
    pub title: Option<String>,
    pub model: Option<String>,
}

fn invalid() -> Error {
    Error::from_reason("Unsupported Claude import packet")
}

struct Packet {
    slots: Vec<i64>,
    text: Vec<u8>,
}

impl Packet {
    // Schema in docs/CLAUDE_IMPORT_SPEC.md. Reject failure packets,
    // unknown versions and inconsistent lengths before indexing.
    fn decode(mut slots: Vec<i64>, mode: i64) -> Result<Self> {
        if slots.len() < 18 || slots[0] != 0 || slots[1] != 14 || slots[4] != 1
            || slots[5] != mode || !matches!(slots[6], 0 | 1)
            || !(0..=200).contains(&slots[7]) || (mode == 1 && slots[7] != 0)
            || slots[2] != 10 * slots[7] || !(0..=5_646_080).contains(&slots[3])
            || slots.len() != (18 + slots[2] + slots[3]) as usize {
            return Err(invalid());
        }
        let start = 18 + slots[2] as usize;
        let text = slots.drain(start..).map(u8::try_from).collect::<std::result::Result<_, _>>().map_err(|_| invalid())?;
        Ok(Self { slots, text })
    }

    // C1 owns calendar conversion. Check the wire shape before publishing.
    fn timestamp(&self, index: usize) -> Result<Option<String>> {
        let value = self.field(index)?;
        if let Some(stamp) = &value {
            const FORMAT: &[u8] = b"dddd-dd-ddTdd:dd:dd.dddZ";
            if stamp.len() != FORMAT.len() || !stamp.bytes().zip(FORMAT).all(|(c, &expected)| {
                if expected == b'd' { c.is_ascii_digit() } else { c == expected }
            }) {
                return Err(invalid());
            }
        }
        Ok(value)
    }

    fn field(&self, index: usize) -> Result<Option<String>> {
        let offset = self.slots[index];
        let size = self.slots[index + 1];
        if (offset, size) == (-1, 0) { return Ok(None); }
        let start = usize::try_from(offset).map_err(|_| invalid())?;
        let len = usize::try_from(size).map_err(|_| invalid())?;
        let bytes = self.text.get(start..).and_then(|s| s.get(..len)).ok_or_else(invalid)?;
        Ok(Some(std::str::from_utf8(bytes).map_err(|_| invalid())?.to_owned()))
    }
}

// The queued job owns its input. JS may retain or mutate the original
// bytes, and can replay them without waiting for a cancelled native job.
pub struct ImportTask<T>(Option<Box<dyn FnOnce() -> Result<T> + Send>>);

impl<T: Send + ToNapiValue + TypeName + 'static> Task for ImportTask<T> {
    type Output = T;
    type JsValue = T;

    fn compute(&mut self) -> Result<T> {
        let work = self.0.take().ok_or_else(invalid)?;
        catch_unwind(AssertUnwindSafe(work)).map_err(|_| invalid())?
    }

    fn resolve(&mut self, _: Env, output: T) -> Result<T> {
        Ok(output)
    }
}

// Lair checks cwd and selects authorized files from their heads in TS.
// Batch all remaining tail work into one crossing, preserving input order.
#[napi(catch_unwind)]
pub fn list_external(files: Vec<Edge>) -> Result<AsyncTask<ImportTask<Vec<Tail>>>> {
    if files.len() > 50 || files.iter().any(|edge| edge.data.len() > 65_536) { return Err(invalid()); }
    let files: Vec<_> = files.into_iter().map(|edge| (edge.data.to_vec(), edge.cut)).collect();
    Ok(AsyncTask::new(ImportTask(Some(Box::new(move || {
        files.into_iter().map(|(data, cut)| {
            let p = Packet::decode(claude::tail_packet(&data, cut.into()), 1)?;
            Ok(Tail { title: p.field(8)?, last_at: p.timestamp(14)? })
        }).collect()
    })))))
}

#[napi(catch_unwind)]
pub fn read_external(data: Uint8Array, cut: bool) -> Result<AsyncTask<ImportTask<Record>>> {
    if data.len() > 8_388_608 { return Err(invalid()); }
    let data = data.to_vec();
    Ok(AsyncTask::new(ImportTask(Some(Box::new(move || {
        let packet = claude::window_packet(&data, cut.into());
        drop(data);
        decode_record(packet)
    })))))
}

#[napi(object)]
pub struct JpegResult {
    pub status: String,
    pub bytes: Option<Buffer>,
}

#[napi(catch_unwind)]
pub fn shrink_jpeg(data: Uint8Array) -> AsyncTask<ImportTask<JpegResult>> {
    // Match the Lair document file limit before copying into the queued task.
    const MAX_INPUT_BYTES: usize = 100 * 1024 * 1024;
    let data = (data.len() <= MAX_INPUT_BYTES).then(|| data.to_vec());
    AsyncTask::new(ImportTask(Some(Box::new(move || {
        use pruv_jpeg::Outcome;
        let outcome = data.as_deref().map_or(Outcome::Limit, pruv_jpeg::shrink_jpeg);
        let (status, bytes) = match outcome {
            Outcome::Encoded(bytes) => ("encoded", Some(bytes.into())),
            Outcome::Unchanged => ("unchanged", None),
            Outcome::NotJpeg => ("not_jpeg", None),
            Outcome::Decode => ("decode", None),
            Outcome::Encode => ("encode", None),
            Outcome::Limit => ("limit", None),
        };
        Ok(JpegResult { status: status.to_owned(), bytes })
    }))))
}

fn decode_record(packet: Vec<i64>) -> Result<Record> {
    let p = Packet::decode(packet, 2)?;
    let mut turns = Vec::with_capacity(p.slots[7] as usize);
    for i in (18..p.slots.len()).step_by(10) {
        turns.push(Turn {
            prompt: p.field(i)?.ok_or_else(invalid)?,
            reply: p.field(i + 2)?.ok_or_else(invalid)?,
            created_at: p.timestamp(i + 4)?,
            completed_at: p.timestamp(i + 6)?,
            tools: p.slots[i + 8].try_into().map_err(|_| invalid())?,
            clipped: match p.slots[i + 9] { 0 => None, 1 => Some(true), _ => return Err(invalid()) },
        });
    }
    Ok(Record { turns, omitted_before: p.slots[6] == 1, title: p.field(8)?, model: p.field(16)? })
}

#[test]
fn reject_failure_and_invalid_timestamp_packets() {
    assert!(Packet::decode(vec![2, 0], 2).is_err());
    let mut packet = Packet::decode(claude::tail_packet(b"", 0), 1).unwrap();
    assert_eq!(packet.timestamp(14).unwrap(), None);
    packet.slots[14] = 0;
    assert!(packet.timestamp(14).is_err());
    packet.slots[15] = 24;
    packet.text = vec![b'0'; 24];
    assert!(packet.timestamp(14).is_err());
    packet.text = b"2025-02-03T04:05:06.007Z".to_vec();
    assert!(packet.timestamp(14).unwrap().is_some());
}
