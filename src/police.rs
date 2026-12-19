use std::collections::HashMap;
use std::f32::consts::PI;
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use pengvin_mod::{Host, LogLevel};

use crate::Rules;
use crate::game::{Game, Handle, NONE};
use crate::hud::{Clocked, Hud, Meter, Reading, Ticket};
use crate::wallet;

const MPH: f32 = 0.44704;
const SITE_CAP: usize = 70;
const SPACING: f32 = 1500.0;

const SEEN_WITHIN: f32 = 250.0;
const JASON: u32 = 0x072B_3FF4;
const LUCIA: u32 = 0xD058_819F;

#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub fx: f32,
    pub fy: f32,
    pub px: f32,
    pub py: f32,
    pub pz: f32,
    pub width: f32,
    pub road: u32,
    pub cool: f32,

    pub seen: bool,
}

impl Site {
    pub fn id(&self) -> u32 {
        ((self.x * 17.0 + self.y * 37.0).abs().floor() as u32) % 10_000
    }

    fn distance_to(&self, x: f32, y: f32) -> f32 {
        (self.x - x).hypot(self.y - y)
    }

    fn sane(&self) -> bool {
        let numbers = [
            self.x, self.y, self.z, self.fx, self.fy, self.px, self.py, self.pz, self.width,
        ];
        numbers.iter().all(|v| v.is_finite() && v.abs() < 100_000.0)
            && (self.fx * self.fx + self.fy * self.fy - 1.0).abs() <= 0.01
            && (5.0..=13.0).contains(&self.width)
            && (self.px - self.x).powi(2) + (self.py - self.y).powi(2) <= 24.0 * 24.0
            && (self.pz - self.z).abs() <= 3.0
    }
}

struct Track {
    x: f32,
    y: f32,
    ax: f32,
    ay: f32,
    fast: bool,
}

struct Previous {
    x: f32,
    y: f32,
    z: f32,
    over: bool,
}

const SCAN_X: (f32, f32) = (-10_000.0, 3_400.0);
const SCAN_Y: (f32, f32) = (-8_200.0, 9_200.0);
const SCAN_STEP: f32 = 400.0;
const SCAN_PER_CHECK: u32 = 10;

struct Scan {
    next: u32,

    near: u32,
    before: usize,
}

fn scan_columns() -> u32 {
    ((SCAN_X.1 - SCAN_X.0) / SCAN_STEP) as u32 + 1
}

fn scan_points() -> u32 {
    scan_columns() * (((SCAN_Y.1 - SCAN_Y.0) / SCAN_STEP) as u32 + 1)
}

fn scan_point(i: u32) -> (f32, f32) {
    let cols = scan_columns();
    (
        SCAN_X.0 + (i % cols) as f32 * SCAN_STEP,
        SCAN_Y.0 + (i / cols) as f32 * SCAN_STEP,
    )
}

#[derive(Default)]
struct Sweep {
    center: Option<[f32; 3]>,
    near: u32,
    refresh: f32,
}

fn limit_mph(value: f32) -> Option<u32> {
    (4.5..=150.0)
        .contains(&value)
        .then(|| (value + 0.5).floor() as u32)
}

pub struct Police {
    host: Host,
    file: PathBuf,
    pub hud: Hud,
    driver: Handle,
    car: Handle,
    tracked: HashMap<Handle, Track>,
    elapsed: Option<f32>,
    last_limit: Option<u32>,
    previous: Option<Previous>,
    next_probe: f32,
    active_pole: Option<usize>,
    sites: Vec<Site>,
    sweep: Sweep,
    pub best: u32,
    dirty: bool,
    save_clock: f32,
    interval: f32,
    slow: f32,
    game_time: Option<i32>,
    scanning: bool,

    player_at: Option<[f32; 3]>,
    scan: Option<Scan>,
}

impl Police {
    pub fn new(host: Host) -> Self {
        let file = PathBuf::from(host.data_dir()).join("police.txt");
        let mut police = Self {
            host,
            file,
            hud: Hud::default(),
            driver: NONE,
            car: NONE,
            tracked: HashMap::new(),
            elapsed: None,
            last_limit: None,
            previous: None,
            next_probe: 0.0,
            active_pole: None,
            sites: Vec::new(),
            sweep: Sweep::default(),
            best: 0,
            dirty: false,
            save_clock: 0.0,
            interval: 0.0,
            slow: 0.0,
            game_time: None,
            scanning: false,
            player_at: None,
            scan: None,
        };
        police.load();
        police
    }

    fn log(&self, msg: &str) {
        self.host
            .log(LogLevel::Info, &format!("[Mimi's Police] {msg}"));
    }

    pub fn cameras_found(&self) -> usize {
        self.sites.len()
    }

    pub fn sites(&self) -> &[Site] {
        &self.sites
    }

    pub fn nearest(&self) -> Option<(u32, u8)> {
        let [px, py, _] = self.player_at?;
        let s = self
            .sites
            .iter()
            .filter(|s| s.seen)
            .min_by(|a, b| a.distance_to(px, py).total_cmp(&b.distance_to(px, py)))?;
        let (dx, dy) = (s.x - px, s.y - py);
        let bearing = dx.atan2(dy).to_degrees().rem_euclid(360.0);
        let dir = ((bearing + 22.5) / 45.0) as u8 % 8;
        Some((s.distance_to(px, py) as u32, dir))
    }

    pub fn mark_nearest(&mut self) -> Option<[f32; 3]> {
        let [px, py, _] = self.player_at?;
        let Some(s) = self
            .sites
            .iter()
            .filter(|s| s.seen)
            .min_by(|a, b| a.distance_to(px, py).total_cmp(&b.distance_to(px, py)))
            .copied()
        else {
            self.log("No unlocked camera to mark");
            return None;
        };
        self.log(&format!(
            "Camera {:04} | waypoint asked | {:.0} m away",
            s.id(),
            s.distance_to(px, py)
        ));
        Some([s.x, s.y, s.z])
    }

    pub fn start_scan(&mut self) {
        self.scan = Some(Scan {
            next: 0,
            near: 0,
            before: self.sites.len(),
        });
        self.log(&format!(
            "Scanning the whole map for highway cameras ({} points)",
            scan_points()
        ));
    }

    pub fn scan_progress(&self) -> Option<u32> {
        self.scan.as_ref().map(|s| s.next * 100 / scan_points())
    }

    fn scan_step(&mut self, g: &Game) {
        let Some(mut scan) = self.scan.take() else {
            return;
        };
        let total = scan_points();
        for _ in 0..SCAN_PER_CHECK {
            if scan.next >= total || self.sites.len() >= SITE_CAP {
                scan.next = total;
                break;
            }
            let (x, y) = scan_point(scan.next);
            scan.next += 1;
            let near = g
                .node([x, y, 0.0])
                .and_then(|n| g.node_position(n.id))
                .is_some_and(|[nx, ny, _]| (nx - x).powi(2) + (ny - y).powi(2) <= 240.0 * 240.0);
            if near {
                scan.near += 1;
                self.probe_site(g, x, y, 0.0, None);
            }
        }
        if scan.next >= total {
            let found = self.sites.len() - scan.before;
            self.log(&format!(
                "Map scan done | {found} new cameras ({} in all) | roads known at {} of {total} points{}",
                self.sites.len(),
                scan.near,
                if self.sites.len() >= SITE_CAP { " | camera limit reached" } else { "" }
            ));
            self.dirty = true;
        } else {
            self.scan = Some(scan);
        }
    }

    pub fn reveal_all(&mut self, seen: bool) {
        for s in &mut self.sites {
            s.seen = seen;
        }
        self.dirty = true;
        let what = if seen { "Unlocked" } else { "Relocked" };
        self.log(&format!(
            "{what} {} camera locations on the map",
            self.sites.len()
        ));
    }

    fn see(&mut self, p: [f32; 3]) {
        for s in &mut self.sites {
            if !s.seen && (s.x - p[0]).powi(2) + (s.y - p[1]).powi(2) <= SEEN_WITHIN * SEEN_WITHIN {
                s.seen = true;
                self.dirty = true;
            }
        }
    }

    fn load(&mut self) {
        let Ok(text) = fs::read_to_string(&self.file) else {
            return;
        };
        for line in text.lines() {
            let mut parts = line.split_whitespace();
            match parts.next() {
                Some("best") => {
                    if let Some(best) = parts.next().and_then(|v| v.parse::<u32>().ok())
                        && best <= 999
                    {
                        self.best = best;
                    }
                }
                Some("site") if self.sites.len() < SITE_CAP => {
                    let words: Vec<&str> = parts.collect();
                    if !(10..=11).contains(&words.len()) {
                        continue;
                    }
                    let seen = words.get(10) == Some(&"seen");
                    let n: Vec<f32> = words[..9].iter().filter_map(|w| w.parse().ok()).collect();
                    let Ok(road) = words[9].parse::<u32>() else {
                        continue;
                    };
                    if n.len() != 9 {
                        continue;
                    }
                    let site = Site {
                        x: n[0],
                        y: n[1],
                        z: n[2],
                        fx: n[3],
                        fy: n[4],
                        px: n[5],
                        py: n[6],
                        pz: n[7],
                        width: n[8],
                        road,
                        cool: 0.0,
                        seen,
                    };
                    if site.sane() && self.spaced(site.x, site.y, site.px, site.py) {
                        self.sites.push(site);
                    }
                }
                _ => {}
            }
        }
    }

    pub fn save(&mut self) {
        self.dirty = false;
        self.save_clock = 0.0;
        let mut text = format!(
            "# Mimi's Police: personal best (mph) and highway cameras found\nbest {}\n",
            self.best
        );
        for s in &self.sites {
            text += &format!(
                "site {} {} {} {} {} {} {} {} {} {}{}\n",
                s.x,
                s.y,
                s.z,
                s.fx,
                s.fy,
                s.px,
                s.py,
                s.pz,
                s.width,
                s.road,
                if s.seen { " seen" } else { "" }
            );
        }
        let temp = self.file.with_extension("txt.tmp");
        let written = self
            .file
            .parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::write(&temp, text))
            .and_then(|()| fs::rename(&temp, &self.file));
        if let Err(why) = written {
            self.log(&format!("Could not save {}: {why}", self.file.display()));
        }
    }

    pub fn reset(&mut self) {
        self.previous = None;
        self.active_pole = None;
        self.hud.pole = None;
        self.next_probe = 0.0;
        self.driver = NONE;
        self.car = NONE;
        self.last_limit = None;
        self.hud.dial = None;
        self.hud.needle = 0.0;
        self.hud.meter = None;
        self.clear_pass();
    }

    fn clear_pass(&mut self) {
        self.elapsed = None;
        self.tracked.clear();
    }

    pub fn frame(&mut self, g: &Game, r: &Rules, dt: f32, ready: bool, scanning: bool) {
        let now = Instant::now();
        self.hud.ticked = Some(now);
        if scanning != self.scanning {
            self.scanning = scanning;
            self.hud.scan = scanning.then_some((now, Reading::Search));
        }
        if !ready {
            self.reset();
            self.hud.paused = true;
            self.game_time = None;
            return;
        }
        self.slow += dt;
        if self.slow >= 0.1 {
            let gap = self.slow.min(1.0);
            self.slow = 0.0;
            let step = self.game_step(g, gap);
            self.hud.paused = step <= 0.0;
            let player = g.player();
            if g.exists(player)
                && let Some(p) = g.coords(player)
            {
                self.player_at = Some(p);
                self.see(p);
            }
            if step > 0.0 && r.enabled && r.cameras {
                self.survey(g, step);
            }
            self.scan_step(g);
            self.save_clock += gap;
            if self.dirty && self.save_clock >= 5.0 {
                self.save();
            }
        }
        if dt <= 0.0 {
            return;
        }
        if let Some(speed) = self.hud.dial {
            self.hud.needle +=
                (speed.clamp(0.0, 200.0) - self.hud.needle) * (1.0 - (-dt * 16.0).exp());
        }
        self.hud.pole = self
            .active_pole
            .and_then(|i| self.sites.get(i).copied())
            .and_then(|s| project_pole(g, &s));
        self.interval += dt;
        if self.interval < 0.09 {
            return;
        }
        let gap = self.interval;
        self.interval = 0.0;
        if gap > 0.5 {
            self.reset();
            return;
        }
        self.sample(g, r, gap, now);
    }

    fn game_step(&mut self, g: &Game, gap: f32) -> f32 {
        let Some(now) = g.game_timer().filter(|&t| t > 0) else {
            return gap;
        };
        let before = self.game_time.replace(now);
        before.map_or(0.0, |b| {
            (now.wrapping_sub(b) as f32 / 1000.0).clamp(0.0, 1.0)
        })
    }

    fn sample(&mut self, g: &Game, r: &Rules, dt: f32, now: Instant) {
        let player = g.player();
        if !g.exists(player) || g.dead(player) {
            self.reset();
            return;
        }
        let vehicle = g.vehicle_using(player);
        if self.scanning {
            let reading = self.scan_traffic(g, player, vehicle);
            self.hud.scan = Some((now, reading));
        }
        if !g.exists(vehicle) {
            self.reset();
            return;
        }
        let Some(speed) = g.speed(vehicle) else {
            self.reset();
            return;
        };
        let mph = speed / MPH;
        if g.driver_of(vehicle) != player {
            self.reset();
            return;
        }
        if self.driver != player || self.car != vehicle {
            self.reset();
            if !g.road_vehicle(vehicle) {
                return;
            }
            self.driver = player;
            self.car = vehicle;
            if r.debug {
                self.log("Monitoring driver speed.");
            }
        }
        if mph >= self.best as f32 + 1.0 && mph < 1000.0 {
            self.best = mph as u32;
            self.dirty = true;
        }
        if !r.enabled {
            return;
        }
        self.hud.dial = r.meter.then_some(mph);
        let over = self.speeding(g, r, vehicle, mph, now);
        if r.cameras {
            self.cameras(g, r, vehicle, mph, over, dt, now);
        }
        if !over {
            self.elapsed = None;
            if !r.gun || mph < 5.0 {
                self.clear_pass();
                return;
            }
        }
        let stars = g.wanted(player);
        if !(0..2).contains(&stars) || g.wanted_disabled(player) {
            self.clear_pass();
            return;
        }
        if let Some(elapsed) = self.elapsed {
            if stars != 1 {
                self.clear_pass();
                return;
            }
            let elapsed = elapsed + dt;
            if elapsed + 0.000_01 >= r.delay {
                self.set_stars(g, player, 2, mph);
                self.clear_pass();
            } else {
                self.elapsed = Some(elapsed);
            }
            return;
        }
        let (passed, speeding_pass) = self.passed_officer(g, r, player, vehicle, over);
        if !passed {
            return;
        }
        self.tracked.clear();
        if r.gun {
            let threshold = match self.last_limit {
                Some(limit) if r.dynamic && limit > 0 => limit + r.margin,
                _ => r.fixed,
            };
            self.hud.clocked = Some((
                now,
                Clocked {
                    speed: mph.clamp(0.0, 999.0) as u32,
                    threshold,
                    over: speeding_pass,
                },
            ));
        }
        if !speeding_pass {
            return;
        }
        let wanted = stars == 1 || self.set_stars(g, player, 1, mph);
        if wanted && r.delay > 0.0 {
            self.elapsed = Some(0.0);
        }
    }

    fn nearby_road(&self, g: &Game, vehicle: Handle) -> Option<u32> {
        let p = g.coords(vehicle)?;
        if !g.on_road(p) {
            return None;
        }
        let node = g.node(p)?;
        let n = g.node_position(node.id)?;
        let (dx, dy, dz) = (n[0] - p[0], n[1] - p[1], n[2] - p[2]);
        if !(dx * dx + dy * dy <= 30.0 * 30.0 && dz.abs() <= 4.0) {
            return None;
        }
        g.node_limit(node.id).and_then(limit_mph)
    }

    fn speeding(&mut self, g: &Game, r: &Rules, vehicle: Handle, mph: f32, now: Instant) -> bool {
        if !r.dynamic {
            return mph >= r.fixed as f32;
        }
        let mut source = "segment";
        let mut limit = g.segment_limit(vehicle).and_then(limit_mph);
        if limit.is_none() {
            limit = self.nearby_road(g, vehicle);
            source = if limit.is_some() {
                "node"
            } else {
                "fixed fallback"
            };
        }
        let threshold = limit.map_or(r.fixed, |l| l + r.margin);
        let over = mph >= threshold as f32 && limit.is_none_or(|l| mph > l as f32 + 0.000_01);
        if r.debug && self.last_limit != limit {
            let road = limit.map_or_else(|| "unknown".to_owned(), |l| l.to_string());
            self.log(&format!("{source} | road {road} | trigger {threshold} mph"));
        }
        self.last_limit = limit;
        if r.meter {
            self.hud.meter = Some((
                now,
                Meter {
                    limit: limit.unwrap_or(0),
                    threshold,
                    over,
                },
            ));
        }
        over
    }

    fn passed_officer(
        &mut self,
        g: &Game,
        r: &Rules,
        player: Handle,
        vehicle: Handle,
        over: bool,
    ) -> (bool, bool) {
        let (Some(p), Some(v)) = (g.coords(vehicle), g.velocity(vehicle)) else {
            return (false, false);
        };
        let horizontal = v[0].hypot(v[1]);
        if horizontal < 1.0 {
            self.tracked.clear();
            return (false, false);
        }
        let (vx, vy) = (v[0] / horizontal, v[1] / horizontal);
        let mut ahead = HashMap::new();
        let (mut passed, mut speeding_pass) = (false, false);
        for ped in g.nearby(player, false) {
            if ped == player || !g.exists(ped) || !g.is_cop(ped) || g.dead(ped) {
                continue;
            }
            let Some(c) = g.coords(ped) else { continue };
            let (dx, dy) = (c[0] - p[0], c[1] - p[1]);
            if (c[2] - p[2]).abs() > r.height || dx * dx + dy * dy > r.distance * r.distance {
                continue;
            }
            if dx * vx + dy * vy > 0.0 {
                ahead.insert(
                    ped,
                    Track {
                        x: p[0],
                        y: p[1],
                        ax: vx,
                        ay: vy,
                        fast: over,
                    },
                );
            } else if let Some(prev) = self.tracked.get(&ped) {
                let travel = (p[0] - prev.x) * prev.ax + (p[1] - prev.y) * prev.ay;
                if travel > 0.0
                    && travel < 45.0
                    && vx * prev.ax + vy * prev.ay > 0.7
                    && g.clear_view(ped, vehicle)
                {
                    passed = true;
                    speeding_pass = prev.fast && over;
                    if speeding_pass {
                        break;
                    }
                }
            }
        }
        self.tracked = ahead;
        (passed, speeding_pass)
    }

    fn set_stars(&self, g: &Game, player: Handle, stars: i32, mph: f32) -> bool {
        if g.max_wanted() < stars || g.wanted_disabled(player) || g.wanted(player) != stars - 1 {
            return false;
        }
        g.set_wanted(player, stars);
        self.log(&format!(
            "Pass at {mph:.0} mph | requested wanted level {stars}"
        ));
        true
    }

    fn scan_traffic(&self, g: &Game, player: Handle, own: Handle) -> Reading {
        let (Some(c), Some(rot)) = (g.camera_coord(), g.camera_rot()) else {
            return Reading::Unavailable;
        };
        let (pitch, yaw) = (rot[0], rot[2]);
        let flat = pitch.cos();
        let f = [-yaw.sin() * flat, yaw.cos() * flat, pitch.sin()];
        let mut best = None;
        let mut distance = 0.0;
        let mut score = f32::INFINITY;
        for v in g.nearby(player, true) {
            if v == own || !g.exists(v) {
                continue;
            }
            let Some(p) = g.coords(v) else { continue };
            let d = [p[0] - c[0], p[1] - c[1], p[2] + 0.55 - c[2]];
            let along = d[0] * f[0] + d[1] * f[1] + d[2] * f[2];
            if !(2.0..=70.0).contains(&along) {
                continue;
            }
            let len2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
            let miss = (len2 - along * along).max(0.0).sqrt();
            let radius = 0.85 + along * 0.022;
            let rank = miss / radius + along / 110.0;
            if miss > radius || rank >= score || !g.road_vehicle(v) || !g.clear_view(player, v) {
                continue;
            }
            best = Some(v);
            distance = len2.sqrt();
            score = rank;
        }
        let Some(best) = best else {
            return Reading::Search;
        };
        let Some(speed) = g.speed(best) else {
            return Reading::Unavailable;
        };
        Reading::Lock {
            speed: (speed / MPH + 0.5).floor().clamp(0.0, 999.0) as u32,
            detail: (distance + 0.5).floor() as u32,
        }
    }

    fn spaced(&self, x: f32, y: f32, px: f32, py: f32) -> bool {
        self.sites.iter().all(|s| {
            (s.x - x).powi(2) + (s.y - y).powi(2) >= SPACING * SPACING
                && (s.px - px).powi(2) + (s.py - py).powi(2) >= SPACING * SPACING
        })
    }

    fn same_highway(&self, g: &Game, s: &Site, p: [f32; 3]) -> bool {
        let Some(node) = g.node(p) else { return false };
        if !g.highway(&node) {
            return false;
        }
        let road = g.street(p);
        s.road == 0 || road == 0 || road == s.road
    }

    fn probe_site(&mut self, g: &Game, x: f32, y: f32, z: f32, travel: Option<(f32, f32)>) {
        if self.sites.len() >= SITE_CAP {
            return;
        }
        let radius = if travel.is_some() { 24.0 } else { 240.0 };
        if self
            .sites
            .iter()
            .any(|s| (s.x - x).powi(2) + (s.y - y).powi(2) < (SPACING - radius).powi(2))
        {
            return;
        }
        let Some(node) = g.node([x, y, z]) else {
            return;
        };
        let Some(limit) = g.node_limit(node.id).and_then(limit_mph) else {
            return;
        };
        if limit < 60 || !g.highway(&node) {
            return;
        }
        let Some([nx, ny, nz]) = g.node_position(node.id) else {
            return;
        };
        let reach = if travel.is_some() { 9.0 } else { 400.0 };
        if !((nx - x).powi(2) + (ny - y).powi(2) <= radius * radius && (nz - z).abs() < reach) {
            return;
        }
        let road = g.street([nx, ny, nz]);
        let angle = node.heading;
        if !angle.is_finite() || angle.abs() > PI + 0.001 {
            return;
        }
        let (mut fx, mut fy) = (-angle.sin(), angle.cos());
        if let Some((vx, vy)) = travel {
            if fx * vx + fy * vy < 0.0 {
                (fx, fy) = (-fx, -fy);
            }
            let along = fx * vx + fy * vy;
            if along.is_nan() || along <= 0.88 {
                return;
            }
        }
        let lanes = node.lanes.clamp(1, 5) as f32;
        let [mut sx, mut sy, mut sz] = g
            .roadside([nx, ny, nz], (-fx).atan2(fy), angle)
            .unwrap_or([nx, ny, nz]);
        let mut offset = (sx - nx) * fy - (sy - ny) * fx;
        if !(offset > 2.0
            && offset < 21.0
            && (nz - sz).abs() < 2.5
            && ((sx - nx) * fx + (sy - ny) * fy).abs() < 5.0)
        {
            offset = 3.0;
            while offset <= 20.0 && g.on_road([nx + fy * offset, ny - fx * offset, nz]) {
                offset += 2.0;
            }
            if offset > 20.0 {
                return;
            }
            (sx, sy, sz) = (nx + fy * offset, ny - fx * offset, nz);
        }
        let (px, py) = (sx + fy, sy - fx);
        if !self.spaced(nx, ny, px, py) {
            return;
        }
        let site = Site {
            road,
            x: nx,
            y: ny,
            z: nz,
            fx,
            fy,
            px,
            py,
            pz: sz,
            width: offset.max(lanes * 1.95).clamp(5.0, 13.0),
            cool: 0.0,
            seen: false,
        };
        self.sites.push(site);
        self.dirty = true;
        self.log(&format!(
            "Camera {:04} | placed at {nx:.0} {ny:.0} | {limit} mph | {lanes} lanes",
            site.id()
        ));
    }

    fn survey(&mut self, g: &Game, dt: f32) {
        if self.sites.len() >= SITE_CAP {
            return;
        }
        let player = g.player();
        if !g.exists(player) {
            return;
        }
        let Some(p) = g.coords(player) else { return };
        self.sweep.refresh -= dt;
        let moved = self
            .sweep
            .center
            .is_none_or(|c| (p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2) > 250.0 * 250.0);
        if moved || self.sweep.refresh <= 0.0 {
            self.sweep = Sweep {
                center: Some(p),
                near: 0,
                refresh: 15.0,
            };
        }
        let Some([cx, cy, cz]) = self.sweep.center else {
            return;
        };
        for _ in 0..3 {
            if self.sweep.near >= 81 {
                break;
            }
            let i = self.sweep.near as f32;
            self.sweep.near += 1;
            let r = 75.0 * i.sqrt();
            self.probe_site(
                g,
                cx + r * (i * 2.4).cos(),
                cy + r * (i * 2.4).sin(),
                cz,
                None,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn cameras(
        &mut self,
        g: &Game,
        r: &Rules,
        vehicle: Handle,
        mph: f32,
        over: bool,
        dt: f32,
        now: Instant,
    ) {
        let (Some([x, y, z]), Some(v)) = (g.coords(vehicle), g.velocity(vehicle)) else {
            return;
        };
        let speed = v[0].hypot(v[1]);
        let (vx, vy) = (v[0] / speed.max(1.0), v[1] / speed.max(1.0));
        let prev = self.previous.replace(Previous { x, y, z, over });
        self.next_probe -= dt;
        if self.next_probe <= 0.0 && speed > 5.0 {
            self.next_probe = 0.75;
            if g.on_road([x, y, z]) {
                self.probe_site(g, x + vx * 120.0, y + vy * 120.0, z, Some((vx, vy)));
            }
        }
        self.active_pole = None;
        for i in 0..self.sites.len() {
            let s = &mut self.sites[i];
            s.cool = (s.cool - dt).max(0.0);
            let s = *s;
            let (a, b) = (s.x - x, s.y - y);
            if a * a + b * b > 165.0 * 165.0 || (z - s.z).abs() > 12.0 {
                continue;
            }
            let along = a * s.fx + b * s.fy;
            let lateral = a * s.fy - b * s.fx;
            if along >= -4.0 && lateral.abs() < 23.0 {
                self.active_pole = Some(i);
            }
            let Some(prev) = &prev else { continue };
            let reach = (3.0 + speed * dt * 1.6).min(28.0);
            if s.cool > 0.0
                || !over
                || !prev.over
                || along > 0.0
                || along < -24.0
                || (s.x - prev.x) * s.fx + (s.y - prev.y) * s.fy <= 0.0
                || vx * s.fx + vy * s.fy < 0.83
                || lateral.abs() > s.width
                || (z - s.z).abs() > 3.5
                || (prev.z - s.z).abs() > 4.0
                || (x - prev.x).powi(2) + (y - prev.y).powi(2) > reach * reach
                || !g.on_road([x, y, z])
            {
                continue;
            }
            let limit = if r.dynamic {
                self.last_limit
            } else {
                g.segment_limit(vehicle)
                    .and_then(limit_mph)
                    .or_else(|| self.nearby_road(g, vehicle))
            };
            let Some(limit) = limit.filter(|&l| l >= 60) else {
                continue;
            };
            if !self.same_highway(g, &s, [x, y, z]) {
                continue;
            }
            self.sites[i].cool = 20.0;
            self.ticket(g, r, vehicle, &s, mph, limit, now);
            return;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn ticket(
        &mut self,
        g: &Game,
        r: &Rules,
        vehicle: Handle,
        s: &Site,
        mph: f32,
        limit: u32,
        now: Instant,
    ) {
        let driver = match g.character() {
            JASON => "Jason",
            LUCIA => "Lucia",
            _ => "Driver",
        };
        let what = if g.bike(vehicle) { "Motorbike" } else { "Car" };
        let stamp = g
            .clock()
            .map_or_else(|| "--:--".to_owned(), |(h, m)| format!("{h:02}:{m:02}"));
        let trigger = if r.dynamic { limit + r.margin } else { r.fixed };
        let fine = if r.fines { r.fine } else { 0 };
        let status = if fine > 0 {
            self.collect_fine(i64::from(fine))
        } else {
            "WARNING ONLY".to_owned()
        };
        self.log(&format!(
            "Camera {:04} | {mph:.0} mph | ${fine} | {status}",
            s.id()
        ));
        self.hud.ticket = Some((
            now,
            Ticket {
                id: s.id(),
                stamp,
                driver: driver.to_owned(),
                vehicle: what.to_owned(),
                road: format!("Map  {:.0} / {:.0}", s.x, s.y),
                speed: mph.clamp(0.0, 999.0) as u32,
                limit,
                trigger,
                fine,
                status,
            },
        ));
    }

    fn collect_fine(&self, fine: i64) -> String {
        match wallet::balance(self.host) {
            Err(why) => {
                self.log(&format!("Fine not taken: {why}"));
                "CASH UNAVAILABLE".to_owned()
            }
            Ok(cash) if cash < fine => "INSUFFICIENT FUNDS".to_owned(),
            Ok(_) => match wallet::remove(self.host, fine) {
                Ok((before, after)) if after == before - fine => "PAID BY CASH".to_owned(),
                Ok(_) => "CASH UNCONFIRMED".to_owned(),
                Err(why) => {
                    self.log(&format!("Fine not taken: {why}"));
                    "CASH UNAVAILABLE".to_owned()
                }
            },
        }
    }
}

fn project_pole(g: &Game, s: &Site) -> Option<[f32; 4]> {
    let (x, y) = g.screen([s.px, s.py, s.pz - 0.16])?;
    let (u, v) = g.screen([s.px, s.py, s.pz + 4.1])?;
    Some([x, y, u, v])
}
