// Decision fields and one nested attachment field from Lair fc7754176.
pub struct Scene {
    pub ms: i64,
}
pub struct Attachment {
    pub id: String,
    pub upload_id: Option<String>,
    pub scene: Scene,
}
pub struct Batch {
    pub attachments: Vec<Attachment>,
}
pub struct Session {
    pub pending: Vec<Attachment>,
    pub queue: Vec<Batch>,
    pub turns: Vec<Batch>,
}
pub struct SessionEntry {
    pub id: String,
    pub session: Session,
}
pub struct Linked {
    pub key: String,
    pub attachments: Vec<Attachment>,
}
pub enum RawId {
    Other,
    Text(String),
}
pub enum PickError {
    Missing,
}
pub enum Lookup {
    Invalid,
    MissingSession,
    Present { attachment_id: Option<String> },
}

fn copy_attachment(file: &Attachment) -> Attachment {
    let mut upload_id = None;
    if let Some(id) = &file.upload_id {
        let copy = String::from(id);
        upload_id = Some(copy);
    }
    Attachment {
        id: String::from(&file.id),
        upload_id,
        scene: Scene { ms: file.scene.ms },
    }
}

fn copy_attachments(files: &Vec<Attachment>) -> Vec<Attachment> {
    let mut out = Vec::new();
    for index in 0..files.len() {
        out.push(copy_attachment(&files[index]));
    }
    out
}

pub fn selected_attachments(
    session: &Session,
    ids: &Vec<String>,
    request_id: &Option<String>,
    shared: &Vec<Linked>,
) -> Result<Vec<Attachment>, PickError> {
    if let Some(key) = request_id {
        for index in 0..shared.len() {
            let link = &shared[index];
            if &link.key == key {
                return Ok(copy_attachments(&link.attachments));
            }
        }
    }
    let mut out = Vec::new();
    for index in 0..ids.len() {
        let id = &ids[index];
        let mut found = false;
        for pending in 0..session.pending.len() {
            let file = &session.pending[pending];
            if &file.id == id {
                out.push(copy_attachment(file));
                found = true;
                break;
            }
        }
        if !found {
            return Err(PickError::Missing);
        }
    }
    Ok(out)
}

pub fn upload_index(files: &Vec<Attachment>, upload: &str) -> Option<usize> {
    for index in 0..files.len() {
        if let Some(id) = &files[index].upload_id {
            if id == upload {
                return Some(index);
            }
        }
    }
    None
}

pub fn uploaded_attachment<'a>(session: &'a Session, upload: &str) -> Option<&'a Attachment> {
    if let Some(index) = upload_index(&session.pending, upload) {
        return Some(&session.pending[index]);
    }
    for row in 0..session.queue.len() {
        let files = &session.queue[row].attachments;
        if let Some(index) = upload_index(files, upload) {
            return Some(&files[index]);
        }
    }
    for row in 0..session.turns.len() {
        let files = &session.turns[row].attachments;
        if let Some(index) = upload_index(files, upload) {
            return Some(&files[index]);
        }
    }
    None
}

fn uuid(id: &str) -> bool {
    if id.len() != 36 {
        return false;
    }
    for index in 0..id.len() {
        let byte = id.as_bytes()[index];
        if index == 8 || index == 13 || index == 18 || index == 23 {
            if byte != b'-' {
                return false;
            }
        } else if !((b'0' <= byte && byte <= b'9')
            || (b'a' <= byte && byte <= b'f')
            || (b'A' <= byte && byte <= b'F'))
        {
            return false;
        }
    }
    true
}

pub fn identifier(id: &RawId) -> bool {
    match id {
        RawId::Text(value) => uuid(value),
        RawId::Other => false,
    }
}

pub fn normalize_upload(id: &str) -> String {
    let mut out = String::new();
    for ch in id.chars() {
        if 'A' <= ch && ch <= 'F' {
            // The selected branch is an ASCII hex letter.
            out.push(char::from((ch as u8) + 32));
        } else {
            out.push(ch);
        }
    }
    out
}

pub fn find_upload(sessions: &Vec<SessionEntry>, session_id: &RawId, upload_id: &RawId) -> Lookup {
    if !identifier(session_id) || !identifier(upload_id) {
        return Lookup::Invalid;
    }
    let RawId::Text(session_key) = session_id else {
        unreachable!("identifier requires a string");
    };
    let RawId::Text(upload_key) = upload_id else {
        unreachable!("identifier requires a string");
    };
    for index in 0..sessions.len() {
        let entry = &sessions[index];
        if &entry.id == session_key {
            if upload_key == "00000000-0000-0000-0000-000000000000" {
                return Lookup::Present { attachment_id: None };
            }
            let upload = normalize_upload(upload_key);
            let attachment_id = match uploaded_attachment(&entry.session, &upload) {
                Some(file) => Some(String::from(&file.id)),
                None => None,
            };
            return Lookup::Present { attachment_id };
        }
    }
    Lookup::MissingSession
}
