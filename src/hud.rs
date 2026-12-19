use std::time::Instant;

use pengvin_mod::overlay::Overlay;

pub const DIAL_KEY: u64 = 0x4D49_4D49_5043_0001;
pub const SLAPPER_KEY: u64 = 0x4D49_4D49_5043_0002;

#[derive(Clone, Copy)]
pub struct Meter {
    pub limit: u32,
    pub threshold: u32,
    pub over: bool,
}

#[derive(Clone, Copy)]
pub enum Reading {
    Search,
    Unavailable,
    Lock { speed: u32, detail: u32 },
}

#[derive(Clone, Copy)]
pub struct Clocked {
    pub speed: u32,
    pub threshold: u32,
    pub over: bool,
}

#[derive(Clone)]
pub struct Ticket {
    pub id: u32,
    pub stamp: String,
    pub driver: String,
    pub vehicle: String,
    pub road: String,
    pub speed: u32,
    pub limit: u32,
    pub trigger: u32,

    pub fine: u32,
    pub status: String,
}

#[derive(Clone, Default)]
pub struct Hud {
    pub ticked: Option<Instant>,
    pub paused: bool,
    pub dial: Option<f32>,
    pub needle: f32,
    pub pole: Option<[f32; 4]>,
    pub meter: Option<(Instant, Meter)>,
    pub scan: Option<(Instant, Reading)>,
    pub clocked: Option<(Instant, Clocked)>,
    pub ticket: Option<(Instant, Ticket)>,
}

fn rgb(c: u32) -> [f32; 4] {
    [
        ((c >> 16) & 255) as f32 / 255.0,
        ((c >> 8) & 255) as f32 / 255.0,
        (c & 255) as f32 / 255.0,
        1.0,
    ]
}

fn younger(now: Instant, at: Instant, ms: u128) -> bool {
    now.saturating_duration_since(at).as_millis() < ms
}

fn fit(o: &Overlay, x: f32, y: f32, msg: &str, size: f32, span: f32, color: [f32; 4]) {
    let (w, h) = o.measure(msg, 1.0);
    let scale = (size / h.max(1.0)).min(span / w.max(1.0));
    o.text(x, y, msg, scale, color, 0);
}

pub fn draw(o: &Overlay, hud: &Hud, now: Instant) -> bool {
    let stale = hud.ticked.is_none_or(|t| !younger(now, t, 400));
    let (w, h) = (o.width, o.height);
    if hud.paused || stale || w <= 0.0 || h <= 0.0 {
        return true;
    }
    let s = (w / 1400.0).min(h / 960.0);
    if let Some(p) = hud.pole {
        pole(o, p, w, h);
    }
    let mut art = true;
    if let Some(speed) = hud.dial {
        art = dial(o, speed, hud.needle, w, h, s);
    }
    if let Some((at, ticket)) = &hud.ticket
        && younger(now, *at, 8_500)
    {
        draw_ticket(o, ticket, s);
    }
    if let Some((at, meter)) = hud.meter
        && younger(now, at, 800)
    {
        draw_meter(o, &meter, w, h, s);
    }
    if let Some((at, reading)) = hud.scan
        && younger(now, at, 650)
    {
        card(o, Card::Scan(reading), w, h, s);
    }
    if let Some((at, clocked)) = hud.clocked
        && younger(now, at, 4_000)
    {
        card(o, Card::Police(clocked), w, h, s);
    }
    art
}

fn dial(o: &Overlay, speed: f32, needle: f32, w: f32, h: f32, scale: f32) -> bool {
    let s = scale * 300.0 / 512.0;
    let (cx, cy) = (w - 190.0 * scale, h - 192.0 * scale);
    let white = [1.0; 4];
    o.image_draw_memory(
        SLAPPER_KEY,
        cx - 97.0 * s,
        cy - 97.0 * s,
        194.0 * s,
        194.0 * s,
        white,
        false,
    );
    if !o.image_draw_memory(
        DIAL_KEY,
        cx - 256.0 * s,
        cy - 256.0 * s,
        512.0 * s,
        512.0 * s,
        white,
        false,
    ) {
        return false;
    }
    let radians = (135.0 + needle * 1.35).to_radians();
    let (dx, dy) = (radians.cos() * s, radians.sin() * s);
    let pointer = |start: f32, finish: f32, thickness: f32, offset: f32, color: [f32; 4]| {
        o.line(
            cx + dx * start,
            cy + dy * start + offset * s,
            cx + dx * finish,
            cy + dy * finish + offset * s,
            color,
            thickness * s,
        );
    };
    pointer(104.0, 212.0, 13.0, 3.0, [0.0, 0.0, 0.0, 0.78]);
    pointer(104.0, 212.0, 16.0, 0.0, [1.0, 0.12, 0.02, 0.18]);
    pointer(104.0, 211.0, 7.0, 0.0, [1.0, 0.12, 0.04, 1.0]);
    pointer(104.0, 154.0, 11.0, 0.0, [1.0, 0.14, 0.04, 1.0]);
    pointer(104.0, 208.0, 2.3, 0.0, [1.0, 0.79, 0.46, 1.0]);
    const SEGMENTS: [[f32; 4]; 7] = [
        [0.0, 0.0, 17.0, 0.0],
        [18.0, 1.0, 18.0, 16.0],
        [18.0, 19.0, 18.0, 34.0],
        [0.0, 35.0, 17.0, 35.0],
        [-1.0, 19.0, -1.0, 34.0],
        [-1.0, 1.0, -1.0, 16.0],
        [0.0, 17.5, 17.0, 17.5],
    ];
    const GLYPHS: [u8; 10] = [63, 6, 91, 79, 102, 109, 125, 7, 127, 111];
    let value = speed.clamp(0.0, 999.0) as u32;
    for i in 0..3u32 {
        let place = 10u32.pow(i);
        let digit = (value / place) % 10;
        let mask = if i == 0 || value >= place {
            GLYPHS[digit as usize]
        } else {
            0
        };
        let (x, y) = (cx + (24.0 - i as f32 * 33.0) * s, cy + 126.5 * s);
        for (k, v) in SEGMENTS.iter().enumerate() {
            let on = mask & (1 << k) != 0;
            o.line(
                x + v[0] * s,
                y + v[1] * s,
                x + v[2] * s,
                y + v[3] * s,
                [1.0, 0.67, 0.25, if on { 1.0 } else { 0.095 }],
                4.1 * s,
            );
        }
    }
    true
}

fn draw_meter(o: &Overlay, m: &Meter, w: f32, h: f32, s: f32) {
    let (x, y) = (w - 472.0 * s, h - 148.0 * s);
    o.rect(
        x,
        y,
        139.0 * s,
        78.0 * s,
        [0.046, 0.047, 0.065, 0.92],
        7.0 * s,
    );
    let bar = if m.over {
        [1.0, 0.41, 0.43, 1.0]
    } else {
        [0.46, 0.94, 0.8, 1.0]
    };
    o.rect(x + 10.0 * s, y + 12.0 * s, 4.0 * s, 54.0 * s, bar, 2.0 * s);
    let limit = if m.limit > 0 {
        format!("LIMIT  {}", m.limit)
    } else {
        "NO LIMIT DATA".to_owned()
    };
    let trigger = format!(
        "{}  {}{}",
        if m.limit > 0 { "POLICE" } else { "FIXED" },
        if m.limit > 0 && m.limit == m.threshold {
            ">"
        } else {
            ""
        },
        m.threshold
    );
    fit(
        o,
        x + 24.0 * s,
        y + 16.0 * s,
        &limit,
        15.0 * s,
        104.0 * s,
        [0.82, 0.82, 1.0, 1.0],
    );
    fit(
        o,
        x + 24.0 * s,
        y + 43.0 * s,
        &trigger,
        16.0 * s,
        104.0 * s,
        [1.0; 4],
    );
}

enum Card {
    Scan(Reading),
    Police(Clocked),
}

fn card(o: &Overlay, card: Card, w: f32, h: f32, s: f32) {
    let (cx, cy) = (w * 0.5, h * 0.5);
    let police = matches!(card, Card::Police(_));
    let (x, y) = if police {
        (w - 321.0 * s, h - 431.0 * s)
    } else {
        (cx - 119.0 * s, cy + 44.0 * s)
    };
    let (lock, fast, title, speed, detail) = match card {
        Card::Police(c) => (
            true,
            c.over,
            if c.over {
                "POLICE  /  SPEEDING"
            } else {
                "POLICE  /  RECORDED"
            },
            format!("{} mph", c.speed),
            format!("TRIGGER {}", c.threshold),
        ),
        Card::Scan(Reading::Lock { speed, detail }) => (
            true,
            false,
            "TRAFFIC  /  F7 TO EXIT",
            format!("{speed} mph"),
            format!("{detail} m"),
        ),
        Card::Scan(Reading::Search) => (
            false,
            false,
            "TRAFFIC  /  F7 TO EXIT",
            "Aim at a car".to_owned(),
            String::new(),
        ),
        Card::Scan(Reading::Unavailable) => (
            false,
            false,
            "TRAFFIC  /  F7 TO EXIT",
            "No reading".to_owned(),
            String::new(),
        ),
    };
    let color = if fast {
        [1.0, 0.39, 0.27, 1.0]
    } else if lock {
        [0.43, 1.0, 0.79, 1.0]
    } else {
        [1.0, 0.83, 0.53, 1.0]
    };
    if !police {
        for i in [-1.0, 1.0] {
            for j in [-1.0, 1.0] {
                for (u, v) in [(16.0, 18.0), (28.0, 7.0)] {
                    let (ax, ay) = (cx + i * 28.0 * s, cy + j * 18.0 * s);
                    let (bx, by) = (cx + i * u * s, cy + j * v * s);
                    o.line(ax, ay, bx, by, [0.0, 0.0, 0.0, 0.66], 4.0 * s);
                    o.line(ax, ay, bx, by, color, 2.0 * s);
                }
            }
        }
        o.rect(cx - 2.0 * s, cy - 2.0 * s, 4.0 * s, 4.0 * s, color, s);
    }
    o.rect(
        x,
        y,
        238.0 * s,
        69.0 * s,
        [0.035, 0.041, 0.056, 0.94],
        6.0 * s,
    );
    o.rect(
        x + 10.0 * s,
        y + 11.0 * s,
        4.0 * s,
        47.0 * s,
        color,
        2.0 * s,
    );
    fit(
        o,
        x + 24.0 * s,
        y + 9.0 * s,
        title,
        14.0 * s,
        198.0 * s,
        color,
    );
    fit(
        o,
        x + 24.0 * s,
        y + 30.0 * s,
        &speed,
        26.0 * s,
        if lock { 112.0 } else { 196.0 } * s,
        [1.0; 4],
    );
    if lock {
        fit(
            o,
            x + 148.0 * s,
            y + 37.0 * s,
            &detail,
            15.0 * s,
            80.0 * s,
            [1.0; 4],
        );
    }
}

fn draw_ticket(o: &Overlay, t: &Ticket, s: f32) {
    const PAPER: u32 = 0xf2eee5;
    const INK: u32 = 0x141a23;
    const RED: u32 = 0xb72e26;
    const MUTED: u32 = 0x505761;
    let (left, top) = (38.0 * s, 78.0 * s);
    let bx = |x: f32, y: f32, w: f32, h: f32, c: u32| {
        o.rect(left + s * x, top + s * y, s * w, s * h, rgb(c), 0.0)
    };
    let label = |x: f32, y: f32, msg: &str, size: f32, span: f32, c: u32| {
        fit(
            o,
            left + x * s,
            top + y * s,
            msg,
            size * s,
            span * s,
            rgb(c),
        );
    };
    bx(4.0, 5.0, 366.0, 280.0, 0x101419);
    bx(0.0, 0.0, 366.0, 280.0, PAPER);
    bx(0.0, 0.0, 366.0, 38.0, INK);
    bx(0.0, 0.0, 6.0, 38.0, 0xff653f);
    label(
        16.0,
        11.0,
        &format!("SPEED CAMERA   /   {:04}", t.id),
        17.0,
        250.0,
        PAPER,
    );
    label(296.0, 11.0, &t.stamp, 17.0, 56.0, PAPER);
    bx(14.0, 51.0, 192.0, 108.0, 0x272c31);
    label(31.0, 97.0, "NO PHOTO", 16.0, 152.0, PAPER);
    label(222.0, 53.0, "RECORDED", 14.0, 124.0, MUTED);
    label(221.0, 73.0, &format!("{} mph", t.speed), 27.0, 130.0, RED);
    label(
        222.0,
        113.0,
        &format!("Limit   {} mph", t.limit),
        16.0,
        130.0,
        INK,
    );
    label(
        222.0,
        136.0,
        &format!("Trigger  {}", t.trigger),
        16.0,
        130.0,
        INK,
    );
    label(14.0, 173.0, "DRIVER", 14.0, 66.0, MUTED);
    label(
        88.0,
        171.0,
        &format!("{}   /   {}", t.driver, t.vehicle),
        18.0,
        264.0,
        INK,
    );
    label(14.0, 200.0, "ROAD", 14.0, 66.0, MUTED);
    label(88.0, 198.0, &t.road, 18.0, 264.0, INK);
    bx(14.0, 229.0, 338.0, 1.0, 0xb8b6ae);
    let fine = if t.fine > 0 {
        format!("${} FINE", t.fine)
    } else {
        "WARNING".to_owned()
    };
    label(14.0, 244.0, &fine, 22.0, 139.0, RED);
    label(162.0, 247.0, &t.status, 16.0, 190.0, INK);
}

fn pole(o: &Overlay, p: [f32; 4], w: f32, h: f32) {
    let (x, y) = (p[0] * w, p[1] * h);
    let (dx, dy) = (p[2] * w - x, p[3] * h - y);
    let length = dx.hypot(dy);
    if length < 6.0 || length > h * 0.94 {
        return;
    }
    let s = length / 426.0;
    let at = |r: f32, t: f32| (x + (dx * t - dy * r) / 426.0, y + (dy * t + dx * r) / 426.0);
    let stroke = |a: f32, b: f32, c: f32, d: f32, thick: f32, color: u32| {
        let (ax, ay) = at(a, b);
        let (bx, by) = at(c, d);
        o.line(ax, ay, bx, by, rgb(color), (thick * s).max(1.0));
    };
    stroke(0.0, 0.0, 0.0, 374.0, 16.0, 0x343b42);
    stroke(-2.0, 0.0, -2.0, 370.0, 9.0, 0x8c979c);
    stroke(-4.0, 0.0, -4.0, 370.0, 3.0, 0xdfe6e5);
    stroke(0.0, 0.0, 0.0, 20.0, 27.0, 0x555d62);
    stroke(0.0, 101.0, 0.0, 121.0, 17.0, 0xfaf6df);
    stroke(0.0, 121.0, 0.0, 141.0, 17.0, 0xdf4129);
    stroke(0.0, 342.0, 0.0, 424.0, 78.0, 0x2f3439);
    stroke(3.0, 348.0, 3.0, 420.0, 69.0, 0xbc7208);
    stroke(-5.0, 349.0, -5.0, 422.0, 61.0, 0xffcc24);
    stroke(-5.0, 422.0, -5.0, 426.0, 72.0, 0xffed94);
    stroke(-5.0, 375.0, -5.0, 411.0, 45.0, 0x242932);
    stroke(-5.0, 382.0, -5.0, 404.0, 24.0, 0x515d67);
    stroke(-5.0, 385.0, -5.0, 401.0, 17.0, 0x0d1620);
    stroke(-9.0, 395.0, -9.0, 399.0, 6.0, 0xa2d2df);
    stroke(-5.0, 355.0, -5.0, 366.0, 37.0, 0xfff8dc);
}
