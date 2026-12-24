//! Errors and Windows Update results from the event logs, read with the Windows event functions.
use std::collections::HashMap;

use serde::Serialize;
use windows_sys::Win32::System::EventLog::{
    EvtClose, EvtFormatMessage, EvtFormatMessageEvent, EvtNext, EvtOpenPublisherMetadata, EvtQuery,
    EvtQueryChannelPath, EvtQueryReverseDirection, EvtRender, EvtRenderEventXml, EVT_HANDLE,
};

struct Handle(EVT_HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: returned by an Evt function and closed once.
        unsafe { EvtClose(self.0) };
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn render(event: &Handle) -> Option<String> {
    let mut buffer = vec![0u16; 16 * 1024];
    let (mut used, mut count) = (0, 0);
    // SAFETY: the buffer size in bytes is passed.
    let ok = unsafe {
        EvtRender(
            0,
            event.0,
            EvtRenderEventXml,
            (buffer.len() * 2) as u32,
            buffer.as_mut_ptr().cast(),
            &mut used,
            &mut count,
        )
    };
    (ok != 0).then(|| {
        let length = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
        String::from_utf16_lossy(&buffer[..length])
    })
}

/// The message the Event Viewer would show, when the publisher can produce it.
fn message(provider: &str, event: &Handle) -> Option<String> {
    let name = wide(provider);
    // SAFETY: NUL-terminated publisher name.
    let metadata = unsafe { EvtOpenPublisherMetadata(0, name.as_ptr(), std::ptr::null(), 0, 0) };
    if metadata == 0 {
        return None;
    }
    let metadata = Handle(metadata);
    let mut buffer = vec![0u16; 4096];
    let mut used = 0;
    // SAFETY: the buffer size in characters is passed.
    let ok = unsafe {
        EvtFormatMessage(
            metadata.0,
            event.0,
            0,
            0,
            std::ptr::null(),
            EvtFormatMessageEvent,
            buffer.len() as u32,
            buffer.as_mut_ptr(),
            &mut used,
        )
    };
    (ok != 0).then(|| {
        let length = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
        String::from_utf16_lossy(&buffer[..length])
            .trim()
            .to_string()
    })
}

/// Calls `each` with every matching event, newest first, up to `limit`.
fn query(channel: &str, filter: &str, limit: usize, mut each: impl FnMut(&Handle, &str)) {
    let (channel, filter) = (wide(channel), wide(filter));
    // SAFETY: NUL-terminated strings.
    let results = unsafe {
        EvtQuery(
            0,
            channel.as_ptr(),
            filter.as_ptr(),
            EvtQueryChannelPath | EvtQueryReverseDirection,
        )
    };
    if results == 0 {
        return;
    }
    let results = Handle(results);
    let mut seen = 0;
    while seen < limit {
        let mut handles = [0; 32];
        let mut returned = 0;
        // SAFETY: room for 32 handles.
        let ok = unsafe {
            EvtNext(
                results.0,
                handles.len() as u32,
                handles.as_mut_ptr(),
                2000,
                0,
                &mut returned,
            )
        };
        if ok == 0 {
            return;
        }
        for &raw in &handles[..returned as usize] {
            let event = Handle(raw);
            if let Some(xml) = render(&event) {
                each(&event, &xml);
            }
            seen += 1;
        }
    }
}

/// The first value of an attribute or the text of the first element with that name.
pub fn attribute<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let start = xml.find(&format!("{name}='"))? + name.len() + 2;
    xml[start..].split('\'').next()
}

pub fn element<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let start = xml.find(&format!("<{name}"))?;
    let open = start + xml[start..].find('>')? + 1;
    xml[open..].split('<').next()
}

#[derive(Debug, Clone, Serialize)]
pub struct Recurring {
    pub log: &'static str,
    pub provider: String,
    pub event: u32,
    pub critical: bool,
    pub count: u32,
    /// UTC, ISO 8601.
    pub last: String,
    pub message: String,
}

/// Critical and error events of the last 7 days, grouped, most frequent first.
pub fn errors() -> Vec<Recurring> {
    let filter =
        "*[System[(Level=1 or Level=2) and TimeCreated[timediff(@SystemTime) <= 604800000]]]";
    let mut groups: HashMap<(&str, String, u32), Recurring> = HashMap::new();
    for log in ["System", "Application"] {
        query(log, filter, 3000, |event, xml| {
            let provider = attribute(xml, "Provider Name").unwrap_or("?").to_string();
            let id = element(xml, "EventID")
                .and_then(|t| t.parse().ok())
                .unwrap_or(0);
            groups
                .entry((log, provider.clone(), id))
                .and_modify(|g| g.count += 1)
                .or_insert_with(|| Recurring {
                    log,
                    message: message(&provider, event).unwrap_or_default(),
                    provider,
                    event: id,
                    critical: element(xml, "Level") == Some("1"),
                    count: 1,
                    last: attribute(xml, "SystemTime").unwrap_or("").to_string(),
                });
        });
    }
    let mut result: Vec<_> = groups.into_values().collect();
    result.sort_by(|a, b| b.count.cmp(&a.count).then(b.last.cmp(&a.last)));
    result.truncate(100);
    result
}

#[derive(Debug, Clone, Serialize)]
pub struct Update {
    pub ok: bool,
    pub time: String,
    pub message: String,
}

/// Installations Windows Update reported in the last 30 days.
pub fn updates() -> Vec<Update> {
    let filter = "*[System[Provider[@Name='Microsoft-Windows-WindowsUpdateClient'] and \
                  (EventID=19 or EventID=20) and TimeCreated[timediff(@SystemTime) <= 2592000000]]]";
    let mut result = Vec::new();
    query("System", filter, 100, |event, xml| {
        result.push(Update {
            ok: element(xml, "EventID") == Some("19"),
            time: attribute(xml, "SystemTime").unwrap_or("").to_string(),
            message: message("Microsoft-Windows-WindowsUpdateClient", event).unwrap_or_default(),
        });
    });
    result
}
