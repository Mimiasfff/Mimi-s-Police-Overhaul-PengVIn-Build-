use std::sync::OnceLock;

use pengvin_mod::events::{EVENT_DEFERRED, EVENT_EXCLUDE_SELF, Events};
use pengvin_mod::{Host, Utf8};

use crate::game::joaat;
use crate::police::Site;

pub const ICONS: &[(&str, Option<&str>)] = &[
    ("Speed camera", None),
    ("Wanted star", Some("blip_wanted_star")),
    ("Cash", Some("blip_cash")),
    ("Target", Some("blip_npc_target")),
];
pub const ICON_NAMES: &[&str] = &["Speed camera", "Wanted star", "Cash", "Target"];

const TOPIC_CAMERAS: &str = "mimi_police:cameras";
const TOPIC_MARK: &str = "mimi_police:mark";

const TOPIC_VISE_EMIT: &str = "vise:emit_event";
const TOPIC_READY: &str = "vise:ready";
const TOPIC_REGISTER_SCRIPTS: &str = "vise:register_scripts";

const RESEND_EVERY: f32 = 5.0;

static REGISTRATION: OnceLock<(Events, String)> = OnceLock::new();

pub fn register_with_vise(host: Host) -> bool {
    let dir = std::path::Path::new(host.mod_dir()).join("scripts");
    if !dir.is_dir() {
        return false;
    }
    let payload = format!(
        "{{\"name\":\"mimi-police\",\"dir\":{}}}",
        json_string(&dir.to_string_lossy())
    );
    let events = host.events();
    if REGISTRATION.set((events, payload)).is_ok() {
        events.subscribe(TOPIC_READY, on_vise_ready, 0);
    }
    send_registration();
    true
}

fn send_registration() {
    if let Some((events, payload)) = REGISTRATION.get() {
        events.emit(TOPIC_REGISTER_SCRIPTS, payload, EVENT_EXCLUDE_SELF);
    }
}

unsafe extern "C" fn on_vise_ready(_user: usize, _name: Utf8, _payload: Utf8) {
    let _ = std::panic::catch_unwind(send_registration);
}

fn json_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out += "\\\"",
            '\\' => out += "\\\\",
            c if (c as u32) < 0x20 => out += &format!("\\u{:04x}", c as u32),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub fn payload(sites: &[Site], show: bool, icon: usize) -> String {
    let sprite = ICONS.get(icon).and_then(|(_, name)| *name).map_or(0, joaat);
    let mut cameras = Vec::new();
    if show {
        for s in sites.iter().filter(|s| s.seen) {
            cameras.push(format!("[{:.1},{:.1},{:.1}]", s.x, s.y, s.z));
        }
    }
    format!(
        "{{\"show\":{show},\"sprite\":{sprite},\"cameras\":[{}]}}",
        cameras.join(",")
    )
}

fn forwards(topic: &str, payload: &str) -> [String; 2] {
    let name = json_string(topic);
    [
        format!("{{\"name\":{name},\"payload\":{payload}}}"),
        format!("{{\"name\":{name},\"payload\":{}}}", json_string(payload)),
    ]
}

pub fn mark(events: Events, at: [f32; 3]) {
    let payload = format!("{{\"at\":[{:.1},{:.1},{:.1}]}}", at[0], at[1], at[2]);
    for wrapped in forwards(TOPIC_MARK, &payload) {
        events.emit(
            TOPIC_VISE_EMIT,
            &wrapped,
            EVENT_DEFERRED | EVENT_EXCLUDE_SELF,
        );
    }
}

#[derive(Default)]
pub struct Map {
    last: String,
    clock: f32,
}

impl Map {
    pub fn sync(&mut self, events: Events, sites: &[Site], show: bool, icon: usize, dt: f32) {
        self.clock -= dt;
        let now = payload(sites, show, icon);
        if now == self.last && self.clock > 0.0 {
            return;
        }
        self.clock = RESEND_EVERY;
        for wrapped in forwards(TOPIC_CAMERAS, &now) {
            events.emit(
                TOPIC_VISE_EMIT,
                &wrapped,
                EVENT_DEFERRED | EVENT_EXCLUDE_SELF,
            );
        }
        self.last = now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site(x: f32, seen: bool) -> Site {
        Site {
            x,
            y: 2.0,
            z: 3.0,
            fx: 1.0,
            fy: 0.0,
            px: x,
            py: 7.0,
            pz: 3.0,
            width: 6.0,
            road: 0,
            cool: 0.0,
            seen,
        }
    }

    #[test]
    fn only_seen_cameras_are_sent() {
        let sites = [site(1.0, true), site(500.0, false)];
        assert_eq!(
            payload(&sites, true, 0),
            r#"{"show":true,"sprite":0,"cameras":[[1.0,2.0,3.0]]}"#
        );
        assert_eq!(
            payload(&sites, false, 0),
            r#"{"show":false,"sprite":0,"cameras":[]}"#
        );
        assert!(
            payload(&sites, true, 1).contains(&format!("\"sprite\":{}", joaat("blip_wanted_star")))
        );
    }

    #[test]
    fn forwards_wrap_for_vise() {
        let [value, text] = forwards(TOPIC_CAMERAS, r#"{"show":true}"#);
        assert_eq!(
            value,
            r#"{"name":"mimi_police:cameras","payload":{"show":true}}"#
        );
        assert_eq!(
            text,
            r#"{"name":"mimi_police:cameras","payload":"{\"show\":true}"}"#
        );
    }

    #[test]
    fn paths_are_escaped() {
        assert_eq!(json_string(r#"a"b\c"#), r#""a\"b\\c""#);
    }
}
