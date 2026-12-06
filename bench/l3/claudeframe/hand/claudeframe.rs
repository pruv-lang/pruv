pub const MAX_LINE: usize = 8 * 1024 * 1024;

pub fn next_newline(buf: &str, from: usize) -> Option<usize> {
    let bytes = buf.as_bytes();
    let mut i = from;
    while i < bytes.len() {
        if bytes[i] == b'\n' {
            return Some(i);
        }
        i += 1;
    }
    None
}

#[derive(Debug)]
pub enum Line { Request, Resolve, Reject, Init, InitAndForward, Forward, Ignore }

pub fn classify_line(kind: &str, subtype: &str, pending: bool, sink: bool) -> Line {
    if kind == "control_request" {
        return Line::Request;
    }
    if kind == "control_response" && pending && subtype == "success" {
        return Line::Resolve;
    }
    if kind == "control_response" && pending && subtype != "success" {
        return Line::Reject;
    }
    if kind == "system" && subtype == "init" && !sink {
        return Line::Init;
    }
    if kind == "system" && subtype == "init" && sink {
        return Line::InitAndForward;
    }
    if kind != "control_response" && sink {
        return Line::Forward;
    }
    Line::Ignore
}

#[derive(Debug)]
pub enum Request { Ignore, Forward, Deny, Mcp, Unsupported }

pub fn control_request(id_units: usize, request: bool, subtype: &str, sdk: bool, app_server: bool, sink: bool) -> Request {
    if id_units == 0 || id_units > 200 || !request {
        return Request::Ignore;
    }
    if subtype == "can_use_tool" && sink {
        return Request::Forward;
    }
    if subtype == "can_use_tool" {
        return Request::Deny;
    }
    if subtype == "mcp_message" && sdk && app_server {
        return Request::Mcp;
    }
    Request::Unsupported
}

#[derive(Debug)]
pub enum Mcp { Forward, Ignore, Empty, Initialize, ToolsList, Deny, Unsupported }

pub fn mcp_reply(method: &str, has_id: bool, sink: bool, closing: bool, closed: bool) -> Mcp {
    if has_id && method == "tools/call" && sink {
        return Mcp::Forward;
    }
    if closing || closed {
        return Mcp::Ignore;
    }
    if !has_id {
        return Mcp::Empty;
    }
    if method == "initialize" {
        return Mcp::Initialize;
    }
    if method == "tools/list" {
        return Mcp::ToolsList;
    }
    if method == "tools/call" {
        return Mcp::Deny;
    }
    Mcp::Unsupported
}

pub fn reusable(closed: bool, closing: bool, broken: bool, lost: bool, sink: bool, exited: bool, signalled: bool) -> bool {
    !closed && !closing && !broken && !lost && !sink && !exited && !signalled
}
