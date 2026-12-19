use std::time::{Duration, Instant};

use pengvin_mod::input::{
    PAD_A, PAD_B, PAD_DPAD_DOWN, PAD_DPAD_LEFT, PAD_DPAD_RIGHT, PAD_DPAD_UP, VK_BACK, VK_DOWN,
    VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT, VK_SPACE, VK_UP,
};
use pengvin_mod::overlay::Overlay;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setting {
    Enabled,
    SpeedMode,
    Margin,
    Fixed,
    Distance,
    Delay,
    Height,
    Cameras,
    Meter,
    Gun,
    Debug,
    Fines,
    Fine,
    Map,
    MapIcon,

    Scanner,
}

impl Setting {
    pub const ALL: [Self; 16] = [
        Self::Enabled,
        Self::SpeedMode,
        Self::Margin,
        Self::Fixed,
        Self::Distance,
        Self::Delay,
        Self::Height,
        Self::Cameras,
        Self::Meter,
        Self::Gun,
        Self::Debug,
        Self::Fines,
        Self::Fine,
        Self::Map,
        Self::MapIcon,
        Self::Scanner,
    ];

    fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct View {
    pub values: [i64; Setting::ALL.len()],
    pub best: u32,
    pub cameras: u32,

    pub nearest: Option<(u32, u8)>,

    pub scan: Option<u32>,
}

const COMPASS: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];

pub fn distance_text(metres: u32, dir: u8) -> String {
    let point = COMPASS[usize::from(dir) % 8];
    if metres < 1000 {
        format!("{} m {point}", metres / 10 * 10)
    } else {
        format!("{:.1} km {point}", f64::from(metres) / 1000.0)
    }
}

impl View {
    pub fn get(&self, s: Setting) -> i64 {
        self.values[s.index()]
    }

    pub fn set(&mut self, s: Setting, value: i64) {
        self.values[s.index()] = value;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Put(Setting, i64),
    Restore,

    Unlock,

    Relock,

    Mark,

    Scan,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Main,
    Rules,
    Display,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Info {
    Best,
    Cameras,
    Nearest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Toggle(Setting),
    Choice(Setting, &'static [&'static str]),
    Number {
        setting: Setting,
        low: i64,
        high: i64,
        step: i64,
        unit: &'static str,
        zero: Option<&'static str>,
    },
    Open(Page),
    Restore,
    Unlock,
    Relock,
    Mark,
    Scan,
    Show(Info),
}

#[derive(Clone, Copy, Debug)]
struct Item {
    label: &'static str,
    help: &'static str,
    kind: Kind,
}

pub const SPEED_MODES: &[&str] = &["Fixed speed", "Road limit"];

const MAIN: &[Item] = &[
    Item {
        label: "Speeding rules",
        help: "When police notice you speeding, and how hard they come after you.",
        kind: Kind::Open(Page::Rules),
    },
    Item {
        label: "HUD",
        help: "The speedometer, the speed gun reading and logging.",
        kind: Kind::Open(Page::Display),
    },
    Item {
        label: "Traffic scanner",
        help: "Aim at a car to read its speed and distance. F7, or LB + Right, switches it too.",
        kind: Kind::Toggle(Setting::Scanner),
    },
    Item {
        label: "Personal best",
        help: "Your top recorded driving speed.",
        kind: Kind::Show(Info::Best),
    },
    Item {
        label: "Highway cameras",
        help: "The speed cameras found beside highways so far.",
        kind: Kind::Show(Info::Cameras),
    },
    Item {
        label: "Nearest camera",
        help: "How far away the nearest camera on your map is, and which way. Unlock camera locations on the HUD page shows all of them.",
        kind: Kind::Show(Info::Nearest),
    },
    Item {
        label: "Mark nearest camera",
        help: "Put the game's waypoint on the nearest camera on your map, so the GPS takes you there.",
        kind: Kind::Mark,
    },
    Item {
        label: "Scan whole map",
        help: "Look for camera spots on highways across the whole map now, instead of as you drive. New cameras stay hidden until you unlock them or drive near.",
        kind: Kind::Scan,
    },
    Item {
        label: "Restore defaults",
        help: "Put every rule back to how it came.",
        kind: Kind::Restore,
    },
];

const RULES: &[Item] = &[
    Item {
        label: "Speeding penalties",
        help: "Switch off to stop new penalties. Stars you already have stay.",
        kind: Kind::Toggle(Setting::Enabled),
    },
    Item {
        label: "Speed mode",
        help: "Road limit follows the road you are on. Fixed speed uses one speed everywhere.",
        kind: Kind::Choice(Setting::SpeedMode, SPEED_MODES),
    },
    Item {
        label: "Margin over limit",
        help: "In Road limit mode, how far over the limit police react.",
        kind: Kind::Number {
            setting: Setting::Margin,
            low: 0,
            high: 30,
            step: 1,
            unit: "mph",
            zero: None,
        },
    },
    Item {
        label: "Fixed speed",
        help: "Used in Fixed speed mode, and whenever the road's limit is unknown.",
        kind: Kind::Number {
            setting: Setting::Fixed,
            low: 20,
            high: 200,
            step: 5,
            unit: "mph",
            zero: None,
        },
    },
    Item {
        label: "Detection distance",
        help: "An officer needs a clear view of you within this distance.",
        kind: Kind::Number {
            setting: Setting::Distance,
            low: 10,
            high: 45,
            step: 5,
            unit: "m",
            zero: None,
        },
    },
    Item {
        label: "Second star",
        help: "Keep speeding this long for a second star. Off gives one star only.",
        kind: Kind::Number {
            setting: Setting::Delay,
            low: 0,
            high: 30,
            step: 1,
            unit: "s",
            zero: Some("Off"),
        },
    },
    Item {
        label: "Height difference",
        help: "Ignore officers on roads further above or below you than this.",
        kind: Kind::Number {
            setting: Setting::Height,
            low: 1,
            high: 15,
            step: 1,
            unit: "m",
            zero: None,
        },
    },
    Item {
        label: "Highway cameras",
        help: "Speed cameras beside highways catch you when you pass them speeding.",
        kind: Kind::Toggle(Setting::Cameras),
    },
    Item {
        label: "Camera fines",
        help: "Off, a camera only gives you a warning ticket. On, it takes the fine amount from your cash.",
        kind: Kind::Toggle(Setting::Fines),
    },
    Item {
        label: "Fine amount",
        help: "What a camera takes from your cash when camera fines are on.",
        kind: Kind::Number {
            setting: Setting::Fine,
            low: 50,
            high: 1000,
            step: 25,
            unit: "$",
            zero: None,
        },
    },
];

const DISPLAY: &[Item] = &[
    Item {
        label: "Analogue speedometer",
        help: "Mimi's dial while you drive, and the limit card in Road limit mode.",
        kind: Kind::Toggle(Setting::Meter),
    },
    Item {
        label: "Police speed gun",
        help: "Show your recorded speed when you pass an officer.",
        kind: Kind::Toggle(Setting::Gun),
    },
    Item {
        label: "Cameras on map",
        help: "Show the speed cameras you have driven near on the map. Ones you haven't reached stay hidden.",
        kind: Kind::Toggle(Setting::Map),
    },
    Item {
        label: "Map icon",
        help: "The icon the cameras use on the map.",
        kind: Kind::Choice(Setting::MapIcon, crate::map::ICON_NAMES),
    },
    Item {
        label: "Unlock camera locations",
        help: "Show every speed camera found so far on the map, even ones you haven't driven near.",
        kind: Kind::Unlock,
    },
    Item {
        label: "Relock camera locations",
        help: "Hide the cameras again until you drive within 250 m of each one.",
        kind: Kind::Relock,
    },
    Item {
        label: "Debug logging",
        help: "Record speed checks in the PengVIn log, for troubleshooting.",
        kind: Kind::Toggle(Setting::Debug),
    },
];

impl Page {
    fn items(self) -> &'static [Item] {
        match self {
            Self::Main => MAIN,
            Self::Rules => RULES,
            Self::Display => DISPLAY,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Main => "Main menu",
            Self::Rules => "Speeding rules",
            Self::Display => "HUD",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Up,
    Down,
    Left,
    Right,
    Accept,
    Back,
}

#[derive(Debug)]
pub struct Menu {
    open: bool,
    stack: Vec<(Page, usize)>,
}

impl Default for Menu {
    fn default() -> Self {
        Self {
            open: false,
            stack: vec![(Page::Main, 0)],
        }
    }
}

impl Menu {
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn toggle(&mut self) {
        self.open = !self.open;
    }

    fn here(&self) -> (Page, usize) {
        self.stack.last().copied().unwrap_or((Page::Main, 0))
    }

    fn select(&mut self, row: usize) {
        if let Some(last) = self.stack.last_mut() {
            last.1 = row;
        }
    }

    pub fn press(&mut self, button: Button, view: &View) -> Option<Effect> {
        if !self.open {
            return None;
        }
        let (page, row) = self.here();
        let items = page.items();
        let count = items.len();
        let item = items.get(row).copied()?;
        match button {
            Button::Up => self.select((row + count - 1) % count),
            Button::Down => self.select((row + 1) % count),
            Button::Back => {
                if self.stack.len() > 1 {
                    self.stack.pop();
                } else {
                    self.open = false;
                }
            }
            Button::Left | Button::Right | Button::Accept => {
                let dir = if button == Button::Left { -1 } else { 1 };
                return self.change(item.kind, dir, button == Button::Accept, view);
            }
        }
        None
    }

    fn change(&mut self, kind: Kind, dir: i64, accept: bool, view: &View) -> Option<Effect> {
        match kind {
            Kind::Toggle(s) => Some(Effect::Put(s, i64::from(view.get(s) == 0))),
            Kind::Choice(s, names) => {
                let n = names.len() as i64;
                Some(Effect::Put(s, (view.get(s) + dir).rem_euclid(n)))
            }
            Kind::Number {
                setting,
                low,
                high,
                step,
                ..
            } => {
                if accept {
                    return None;
                }
                let next = (view.get(setting) + dir * step).clamp(low, high);
                (next != view.get(setting)).then_some(Effect::Put(setting, next))
            }
            Kind::Open(page) => {
                if accept || dir > 0 {
                    self.stack.push((page, 0));
                }
                None
            }
            Kind::Restore => accept.then_some(Effect::Restore),
            Kind::Unlock => accept.then_some(Effect::Unlock),
            Kind::Relock => accept.then_some(Effect::Relock),
            Kind::Mark => accept.then_some(Effect::Mark),
            Kind::Scan => (accept && view.scan.is_none()).then_some(Effect::Scan),
            Kind::Show(_) => None,
        }
    }
}

pub fn key_button(vk: u8) -> Option<Button> {
    Some(match vk {
        VK_UP => Button::Up,
        VK_DOWN => Button::Down,
        VK_LEFT => Button::Left,
        VK_RIGHT => Button::Right,
        VK_RETURN | VK_SPACE => Button::Accept,
        VK_BACK | VK_ESCAPE => Button::Back,
        _ => return None,
    })
}

pub const PAD_MENU_MASK: u32 =
    PAD_DPAD_UP | PAD_DPAD_DOWN | PAD_DPAD_LEFT | PAD_DPAD_RIGHT | PAD_A | PAD_B;
const PADS: usize = 4;
const REPEAT_AFTER: Duration = Duration::from_millis(350);
const REPEAT_EVERY: Duration = Duration::from_millis(85);

#[derive(Clone, Copy, Debug, Default)]
struct Slot {
    prev: u32,

    latched: u32,
    was_open: bool,
    repeat: Option<(u32, Instant)>,
}

#[derive(Debug, Default)]
pub struct PadNav {
    slots: [Slot; PADS],
}

impl PadNav {
    pub fn poll(
        &mut self,
        slot: usize,
        connected: bool,
        buttons: u32,
        open: bool,
        now: Instant,
    ) -> (Vec<Button>, u32) {
        let Some(s) = self.slots.get_mut(slot) else {
            return (Vec::new(), 0);
        };
        if !connected {
            *s = Slot::default();
            return (Vec::new(), 0);
        }
        if open != s.was_open {
            s.latched = buttons & PAD_MENU_MASK;
            s.repeat = None;
            s.was_open = open;
        }
        s.latched &= buttons;
        let mut presses = Vec::new();
        if open {
            let fresh = buttons & !s.prev & !s.latched;
            for (bit, button) in [
                (PAD_DPAD_UP, Button::Up),
                (PAD_DPAD_DOWN, Button::Down),
                (PAD_DPAD_LEFT, Button::Left),
                (PAD_DPAD_RIGHT, Button::Right),
                (PAD_A, Button::Accept),
                (PAD_B, Button::Back),
            ] {
                if fresh & bit != 0 {
                    presses.push(button);
                    if bit & (PAD_DPAD_UP | PAD_DPAD_DOWN | PAD_DPAD_LEFT | PAD_DPAD_RIGHT) != 0 {
                        s.repeat = Some((bit, now + REPEAT_AFTER));
                    }
                }
            }
            match s.repeat {
                Some((bit, _)) if buttons & bit == 0 => s.repeat = None,
                Some((bit, at)) if fresh & bit == 0 && now >= at => {
                    presses.extend(dpad_button(bit));
                    s.repeat = Some((bit, now + REPEAT_EVERY));
                }
                _ => {}
            }
        }
        s.prev = buttons;
        let taken = if open { PAD_MENU_MASK } else { s.latched };
        (presses, taken)
    }
}

fn dpad_button(bit: u32) -> Option<Button> {
    Some(match bit {
        PAD_DPAD_UP => Button::Up,
        PAD_DPAD_DOWN => Button::Down,
        PAD_DPAD_LEFT => Button::Left,
        PAD_DPAD_RIGHT => Button::Right,
        _ => return None,
    })
}

type Rgba = [f32; 4];

const fn rgba(hex: u32) -> Rgba {
    [
        ((hex >> 24) & 0xFF) as f32 / 255.0,
        ((hex >> 16) & 0xFF) as f32 / 255.0,
        ((hex >> 8) & 0xFF) as f32 / 255.0,
        (hex & 0xFF) as f32 / 255.0,
    ]
}

fn alpha(c: Rgba, a: f32) -> Rgba {
    [c[0], c[1], c[2], a]
}

const BLUE: Rgba = rgba(0x5BCEFAFF);
const PINK: Rgba = rgba(0xF5A9B8FF);
const WHITE: Rgba = rgba(0xFFFFFFFF);

const PANEL: Rgba = rgba(0x100C17EB);
const HAIRLINE: Rgba = rgba(0xFFFFFF12);
const TEXT: Rgba = rgba(0xE9E5F0FF);
const TEXT_DIM: Rgba = rgba(0xA9A3B8FF);
const TEXT_MUTED: Rgba = rgba(0x756F86FF);
const TRACK_OFF: Rgba = rgba(0x2A2534FF);
const KNOB_OFF: Rgba = rgba(0x8C869CFF);

pub const BANNER_KEY: u64 = 0x4D49_4D49_5043_0003;

const BANNER_ASPECT: f32 = 960.0 / 453.0;

const WIDTH: f32 = 420.0;
const TITLE_H: f32 = 32.0;
const ROW_H: f32 = 38.0;
const FOOTER_H: f32 = 28.0;
const VISIBLE_ROWS: usize = 10;

fn label(o: &Overlay, x: f32, mid: f32, size: f32, text: &str, color: Rgba, align: i32) {
    let (_, h) = o.measure("Ag", 1.0);
    let scale = size / h.max(1.0);
    o.text(x, mid - size * 0.5, text, scale, color, align);
}

fn text_width(o: &Overlay, size: f32, text: &str) -> f32 {
    let (_, h) = o.measure("Ag", 1.0);
    o.measure(text, size / h.max(1.0)).0
}

fn wrap(o: &Overlay, size: f32, text: &str, span: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let next = if line.is_empty() {
            word.to_owned()
        } else {
            format!("{line} {word}")
        };
        if !line.is_empty() && text_width(o, size, &next) > span {
            lines.push(std::mem::replace(&mut line, word.to_owned()));
        } else {
            line = next;
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

fn value_text(kind: Kind, view: &View) -> Option<String> {
    Some(match kind {
        Kind::Choice(s, names) => names
            .get(view.get(s) as usize)
            .copied()
            .unwrap_or("?")
            .to_owned(),
        Kind::Number {
            setting,
            unit,
            zero,
            ..
        } => match (view.get(setting), zero) {
            (0, Some(word)) => word.to_owned(),
            (v, _) if unit == "$" => format!("${v}"),
            (v, _) => format!("{v} {unit}"),
        },
        Kind::Show(Info::Best) => format!("{} mph", view.best),
        Kind::Show(Info::Cameras) => view.cameras.to_string(),
        Kind::Show(Info::Nearest) => match view.nearest {
            Some((metres, dir)) => distance_text(metres, dir),
            None if view.cameras == 0 => "None found".to_owned(),
            None => "Locked".to_owned(),
        },
        _ => return None,
    })
}

fn hairline(o: &Overlay, x: f32, y: f32, w: f32, u: f32) {
    o.rect(x, y, w, u.max(1.0), HAIRLINE, 0.0);
}

pub fn draw(o: &Overlay, menu: &Menu, view: &View, pad: bool) -> bool {
    if !menu.open || o.width <= 0.0 || o.height <= 0.0 {
        return true;
    }
    let u = (o.height / 1080.0).max(0.5);
    let x = 48.0 * u;
    let w = WIDTH * u;
    let mut y = 64.0 * u;
    let (page, row) = menu.here();
    let items = page.items();

    let bh = w / BANNER_ASPECT;
    let pictured = o.image_draw_memory(BANNER_KEY, x, y, w, bh, WHITE, false);
    if !pictured {
        o.rect_gradient(
            x,
            y,
            w,
            bh,
            &[
                alpha(BLUE, 0.9),
                alpha(PINK, 0.9),
                alpha(PINK, 0.9),
                alpha(BLUE, 0.9),
            ],
        );
    }
    y += bh;
    o.rect_gradient(x, y, w, 3.0 * u, &[BLUE, PINK, PINK, BLUE]);
    y += 3.0 * u;

    let rh = ROW_H * u;
    let shown = items.len().min(VISIBLE_ROWS);
    let first = row
        .saturating_sub(VISIBLE_ROWS - 1)
        .min(items.len() - shown);
    let help_size = 14.0 * u;
    let help_pad = 12.0 * u;
    let help_line = help_size * 1.4;
    let help = items
        .get(row)
        .map(|item| wrap(o, help_size, item.help, w - help_pad * 2.0))
        .unwrap_or_default();
    let help_h = help_pad * 2.0 + help_line * help.len().clamp(1, 3) as f32;
    let th = TITLE_H * u;
    let fh = FOOTER_H * u;
    o.rect(x, y, w, th + rh * shown as f32 + help_h + fh, PANEL, 0.0);

    label(
        o,
        x + 18.0 * u,
        y + th * 0.5,
        13.0 * u,
        &page.title().to_uppercase(),
        BLUE,
        0,
    );
    label(
        o,
        x + w - 18.0 * u,
        y + th * 0.5,
        13.0 * u,
        &format!("{} / {}", row + 1, items.len()),
        TEXT_MUTED,
        2,
    );
    y += th;
    hairline(o, x, y - u, w, u);

    for (i, item) in items.iter().enumerate().skip(first).take(shown) {
        let ry = y + rh * (i - first) as f32;
        let mid = ry + rh * 0.5;
        let selected = i == row;
        if selected {
            o.rect(x, ry, w, rh, alpha(PINK, 0.16), 0.0);
            o.rect(x, ry, 3.0 * u, rh, PINK, 0.0);
        }
        let color = if selected { WHITE } else { TEXT };
        label(o, x + 18.0 * u, mid, 16.0 * u, item.label, color, 0);
        let right = x + w - 18.0 * u;
        match item.kind {
            Kind::Toggle(s) => toggle(o, right, mid, u, view.get(s) != 0),
            Kind::Open(_) => label(
                o,
                right,
                mid,
                15.0 * u,
                ">",
                if selected { PINK } else { TEXT_MUTED },
                2,
            ),
            Kind::Restore | Kind::Unlock | Kind::Relock | Kind::Mark => {}
            Kind::Scan => {
                if let Some(percent) = view.scan {
                    label(
                        o,
                        right,
                        mid,
                        15.0 * u,
                        &format!("{percent}%"),
                        if selected { PINK } else { TEXT_DIM },
                        2,
                    );
                }
            }
            kind => {
                let text = value_text(kind, view).unwrap_or_default();
                let changeable = matches!(kind, Kind::Choice(..) | Kind::Number { .. });
                if selected && changeable {
                    let size = 15.0 * u;
                    let gap = 10.0 * u;
                    let arrow = text_width(o, size, ">");
                    label(o, right, mid, size, ">", PINK, 2);
                    let value_right = right - arrow - gap;
                    label(o, value_right, mid, size, &text, WHITE, 2);
                    let left = value_right - text_width(o, size, &text) - gap;
                    label(o, left, mid, size, "<", PINK, 2);
                } else {
                    let tint = TEXT_DIM;
                    label(o, right, mid, 15.0 * u, &text, tint, 2);
                }
            }
        }
    }
    if items.len() > shown {
        let track = rh * shown as f32;
        let thumb = track * shown as f32 / items.len() as f32;
        let at = track * first as f32 / items.len() as f32;
        o.rect(
            x + w - 2.0 * u,
            y + at,
            2.0 * u,
            thumb,
            alpha(BLUE, 0.8),
            0.0,
        );
    }
    y += rh * shown as f32;

    hairline(o, x, y, w, u);
    for (n, line) in help.iter().take(3).enumerate() {
        label(
            o,
            x + help_pad,
            y + help_pad + help_line * (n as f32 + 0.5),
            help_size,
            line,
            TEXT_DIM,
            0,
        );
    }
    y += help_h;

    hairline(o, x, y, w, u);
    let keys = if pad {
        "D-pad  move     A  select     B  back"
    } else {
        "Arrows  move     Enter  select     Backspace  back"
    };
    label(o, x + w * 0.5, y + fh * 0.5, 12.0 * u, keys, TEXT_MUTED, 1);
    pictured
}

fn toggle(o: &Overlay, right: f32, mid: f32, u: f32, on: bool) {
    let (tw, th) = (34.0 * u, 18.0 * u);
    let tx = right - tw;
    let ty = mid - th * 0.5;
    o.rect(tx, ty, tw, th, if on { BLUE } else { TRACK_OFF }, th * 0.5);
    let r = th * 0.5 - 3.0 * u;
    let cx = if on {
        tx + tw - th * 0.5
    } else {
        tx + th * 0.5
    };
    o.circle(cx, mid, r, if on { WHITE } else { KNOB_OFF }, 0.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> View {
        let mut v = View::default();
        v.set(Setting::Fixed, 80);
        v.set(Setting::Distance, 25);
        v.set(Setting::Enabled, 1);
        v
    }

    fn opened() -> Menu {
        let mut m = Menu::default();
        m.toggle();
        m
    }

    #[test]
    fn rows_wrap_and_pages_open_and_close() {
        let v = view();
        let mut m = opened();
        assert_eq!(m.press(Button::Up, &v), None);
        assert_eq!(m.here(), (Page::Main, MAIN.len() - 1));
        m.press(Button::Down, &v);
        assert_eq!(m.here(), (Page::Main, 0));
        m.press(Button::Accept, &v);
        assert_eq!(m.here(), (Page::Rules, 0));
        m.press(Button::Back, &v);
        assert_eq!(m.here(), (Page::Main, 0));
        m.press(Button::Back, &v);
        assert!(!m.is_open());
        m.toggle();
        assert_eq!(m.here(), (Page::Main, 0), "it opens where it was left");
    }

    #[test]
    fn values_change_within_their_limits() {
        let mut v = view();
        let mut m = opened();
        m.press(Button::Accept, &v);
        assert_eq!(
            m.press(Button::Accept, &v),
            Some(Effect::Put(Setting::Enabled, 0))
        );
        m.press(Button::Down, &v);
        assert_eq!(
            m.press(Button::Left, &v),
            Some(Effect::Put(Setting::SpeedMode, 1))
        );
        m.press(Button::Down, &v);
        m.press(Button::Down, &v);
        assert_eq!(
            m.press(Button::Right, &v),
            Some(Effect::Put(Setting::Fixed, 85))
        );
        v.set(Setting::Fixed, 200);
        assert_eq!(m.press(Button::Right, &v), None, "no change past the top");
        assert_eq!(m.press(Button::Accept, &v), None);
    }

    #[test]
    fn restore_asks_only_on_select() {
        let v = view();
        let mut m = opened();
        m.press(Button::Up, &v);
        assert_eq!(m.press(Button::Right, &v), None);
        assert_eq!(m.press(Button::Accept, &v), Some(Effect::Restore));
    }

    #[test]
    fn keys_map_to_buttons() {
        assert_eq!(key_button(VK_ESCAPE), Some(Button::Back));
        assert_eq!(key_button(VK_RETURN), Some(Button::Accept));
        assert_eq!(key_button(0x41), None);
    }

    #[test]
    fn the_pad_presses_once_repeats_when_held_and_keeps_the_opening_chord() {
        let t = Instant::now();
        let mut p = PadNav::default();
        let (presses, taken) = p.poll(0, true, PAD_DPAD_LEFT, true, t);
        assert!(
            presses.is_empty(),
            "the button that opened it is not a press"
        );
        assert_eq!(taken, PAD_MENU_MASK);
        p.poll(0, true, 0, true, t);
        assert_eq!(p.poll(0, true, PAD_DPAD_DOWN, true, t).0, [Button::Down]);
        assert!(
            p.poll(0, true, PAD_DPAD_DOWN, true, t + Duration::from_millis(100))
                .0
                .is_empty()
        );
        assert_eq!(
            p.poll(0, true, PAD_DPAD_DOWN, true, t + Duration::from_millis(400))
                .0,
            [Button::Down]
        );

        p.poll(0, true, PAD_B, true, t);
        let (_, taken) = p.poll(0, true, PAD_B, false, t);
        assert_eq!(taken, PAD_B);
        let (_, taken) = p.poll(0, true, 0, false, t);
        assert_eq!(taken, 0);
        assert_eq!(p.poll(9, true, PAD_A, true, t), (Vec::new(), 0));
    }

    #[test]
    fn distances_read_plainly() {
        assert_eq!(distance_text(857, 1), "850 m NE");
        assert_eq!(distance_text(2349, 6), "2.3 km W");
        assert_eq!(distance_text(5, 0), "0 m N");
    }
}
