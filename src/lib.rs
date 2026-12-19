mod game;
mod hud;
mod map;
mod menu;
mod police;
mod wallet;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use pengvin_mod::actions::{ActionId, KeyChord, PadChord};
use pengvin_mod::config::{Config, ConfigId};
use pengvin_mod::input::{PAD_DPAD_LEFT, PAD_DPAD_RIGHT, PAD_LEFT_SHOULDER, Pad, VK_F6, VK_F7};
use pengvin_mod::overlay::Overlay;
use pengvin_mod::{Host, LogLevel, NativeMod, declare_mod};

const DIAL: &[u8] = include_bytes!("../assets/Dial.png");
const SLAPPER: &[u8] = include_bytes!("../assets/Slapper.jpg");
const BANNER: &[u8] = include_bytes!("../assets/Banner.png");

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rules {
    pub enabled: bool,
    pub dynamic: bool,
    pub margin: u32,
    pub fixed: u32,
    pub distance: f32,
    pub delay: f32,
    pub height: f32,
    pub meter: bool,
    pub gun: bool,
    pub cameras: bool,
    pub debug: bool,

    pub fines: bool,
    pub fine: u32,

    pub map: bool,
    pub icon: u32,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            enabled: true,
            dynamic: false,
            margin: 5,
            fixed: 80,
            distance: 25.0,
            delay: 5.0,
            height: 5.0,
            meter: true,
            gun: true,
            cameras: true,
            debug: false,
            fines: false,
            fine: 50,
            map: true,
            icon: 0,
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Ids {
    enabled: ConfigId,
    dynamic: ConfigId,
    margin: ConfigId,
    fixed: ConfigId,
    distance: ConfigId,
    delay: ConfigId,
    height: ConfigId,
    meter: ConfigId,
    gun: ConfigId,
    cameras: ConfigId,
    debug: ConfigId,
    fines: ConfigId,
    fine: ConfigId,
    map: ConfigId,
    icon: ConfigId,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn count(value: i64) -> u32 {
    value.clamp(0, 999) as u32
}

const REVEAL_ALL: u32 = 1;
const HIDE_ALL: u32 = 2;
const MARK_NEAREST: u32 = 3;
const SCAN_MAP: u32 = 4;

fn dollars(value: i64) -> u32 {
    value.clamp(50, 1000) as u32
}

struct MimiPolice {
    host: Host,
    rules: Mutex<Rules>,
    ids: Mutex<Ids>,
    changed: AtomicBool,
    scanning: AtomicBool,
    best: AtomicU32,
    cameras: AtomicU32,

    nearest: AtomicU32,

    scan: AtomicU32,
    police: Mutex<police::Police>,
    map: Mutex<map::Map>,

    reveal: AtomicU32,
    hud: Mutex<hud::Hud>,
    art_loaded: Mutex<Option<Instant>>,
    failed: AtomicBool,
    menu: Mutex<menu::Menu>,
    pads: Mutex<menu::PadNav>,

    pad_used: AtomicBool,
}

impl MimiPolice {
    fn log(&self, level: LogLevel, msg: &str) {
        self.host.log(level, &format!("[Mimi's Police] {msg}"));
    }

    fn set(&self, id: ConfigId, value: i64) {
        let ids = *lock(&self.ids);
        let mut r = lock(&self.rules);
        match id {
            0 => return,
            _ if id == ids.enabled => r.enabled = value != 0,
            _ if id == ids.dynamic => r.dynamic = value == 1,
            _ if id == ids.margin => r.margin = count(value),
            _ if id == ids.fixed => r.fixed = count(value),
            _ if id == ids.distance => r.distance = count(value) as f32,
            _ if id == ids.delay => r.delay = count(value) as f32,
            _ if id == ids.height => r.height = count(value) as f32,
            _ if id == ids.meter => r.meter = value != 0,
            _ if id == ids.gun => r.gun = value != 0,
            _ if id == ids.cameras => r.cameras = value != 0,
            _ if id == ids.debug => r.debug = value != 0,
            _ if id == ids.fines => r.fines = value != 0,
            _ if id == ids.fine => r.fine = dollars(value),
            _ if id == ids.map => r.map = value != 0,
            _ if id == ids.icon => r.icon = (value.max(0) as u32).min(map::ICONS.len() as u32 - 1),
            _ => return,
        }
        self.changed.store(true, Ordering::Release);
    }

    fn reload(&self, cfg: &Config) {
        let ids = *lock(&self.ids);
        *lock(&self.rules) = Rules {
            enabled: cfg.get_bool(ids.enabled),
            dynamic: cfg.get_choice(ids.dynamic) == 1,
            margin: count(cfg.get_int(ids.margin)),
            fixed: count(cfg.get_int(ids.fixed)),
            distance: count(cfg.get_int(ids.distance)) as f32,
            delay: count(cfg.get_int(ids.delay)) as f32,
            height: count(cfg.get_int(ids.height)) as f32,
            meter: cfg.get_bool(ids.meter),
            gun: cfg.get_bool(ids.gun),
            cameras: cfg.get_bool(ids.cameras),
            debug: cfg.get_bool(ids.debug),
            fines: cfg.get_bool(ids.fines),
            fine: dollars(cfg.get_int(ids.fine)),
            map: cfg.get_bool(ids.map),
            icon: cfg.get_choice(ids.icon).min(map::ICONS.len() as u32 - 1),
        };
        self.changed.store(true, Ordering::Release);
    }

    fn restore(&self) {
        let ids = *lock(&self.ids);
        let d = Rules::default();
        let cfg = self.host.config();
        cfg.set_bool(ids.enabled, d.enabled);
        cfg.set_choice(ids.dynamic, u32::from(d.dynamic));
        cfg.set_int(ids.margin, i64::from(d.margin));
        cfg.set_int(ids.fixed, i64::from(d.fixed));
        cfg.set_int(ids.distance, d.distance as i64);
        cfg.set_int(ids.delay, d.delay as i64);
        cfg.set_int(ids.height, d.height as i64);
        cfg.set_bool(ids.meter, d.meter);
        cfg.set_bool(ids.gun, d.gun);
        cfg.set_bool(ids.cameras, d.cameras);
        cfg.set_bool(ids.debug, d.debug);
        cfg.set_bool(ids.fines, d.fines);
        cfg.set_int(ids.fine, i64::from(d.fine));
        cfg.set_bool(ids.map, d.map);
        cfg.set_choice(ids.icon, d.icon);
        *lock(&self.rules) = d;
        self.changed.store(true, Ordering::Release);
        self.host.toast("Mimi's Police: rules restored", 2_500);
    }

    fn load_art(&self, surface: &Overlay) {
        let mut loaded = lock(&self.art_loaded);
        if loaded.is_some_and(|at| at.elapsed() < Duration::from_secs(3)) {
            return;
        }
        *loaded = Some(Instant::now());
        let dial = surface.image_load_memory(hud::DIAL_KEY, DIAL).is_some();
        let slapper = surface
            .image_load_memory(hud::SLAPPER_KEY, SLAPPER)
            .is_some();
        let banner = surface
            .image_load_memory(menu::BANNER_KEY, BANNER)
            .is_some();
        if !(dial && slapper && banner) {
            self.log(
                LogLevel::Warn,
                "Could not load the speedometer or menu artwork.",
            );
        }
    }

    fn view(&self) -> menu::View {
        use menu::Setting as S;
        let r = *lock(&self.rules);
        let mut v = menu::View {
            best: self.best.load(Ordering::Acquire),
            cameras: self.cameras.load(Ordering::Acquire),
            nearest: match self.nearest.load(Ordering::Acquire) {
                u32::MAX => None,
                n => Some((n >> 3, (n & 7) as u8)),
            },
            scan: match self.scan.load(Ordering::Acquire) {
                u32::MAX => None,
                p => Some(p),
            },
            ..menu::View::default()
        };
        for (s, value) in [
            (S::Enabled, i64::from(r.enabled)),
            (S::SpeedMode, i64::from(r.dynamic)),
            (S::Margin, i64::from(r.margin)),
            (S::Fixed, i64::from(r.fixed)),
            (S::Distance, r.distance as i64),
            (S::Delay, r.delay as i64),
            (S::Height, r.height as i64),
            (S::Cameras, i64::from(r.cameras)),
            (S::Meter, i64::from(r.meter)),
            (S::Gun, i64::from(r.gun)),
            (S::Debug, i64::from(r.debug)),
            (S::Fines, i64::from(r.fines)),
            (S::Fine, i64::from(r.fine)),
            (S::Map, i64::from(r.map)),
            (S::MapIcon, i64::from(r.icon)),
            (S::Scanner, i64::from(self.scanning.load(Ordering::Acquire))),
        ] {
            v.set(s, value);
        }
        v
    }

    fn apply(&self, effect: menu::Effect) {
        use menu::Setting as S;
        let (setting, value) = match effect {
            menu::Effect::Restore => return self.restore(),
            menu::Effect::Unlock => return self.reveal.store(REVEAL_ALL, Ordering::Release),
            menu::Effect::Relock => return self.reveal.store(HIDE_ALL, Ordering::Release),
            menu::Effect::Mark => return self.reveal.store(MARK_NEAREST, Ordering::Release),
            menu::Effect::Scan => return self.reveal.store(SCAN_MAP, Ordering::Release),
            menu::Effect::Put(setting, value) => (setting, value),
        };
        let ids = *lock(&self.ids);
        let cfg = self.host.config();
        let id = match setting {
            S::Scanner => {
                self.scanning.store(value != 0, Ordering::Release);
                return;
            }
            S::SpeedMode => {
                cfg.set_choice(ids.dynamic, u32::from(value != 0));
                ids.dynamic
            }
            S::MapIcon => {
                cfg.set_choice(ids.icon, value.max(0) as u32);
                ids.icon
            }
            S::Margin | S::Fixed | S::Distance | S::Delay | S::Height | S::Fine => {
                let id = match setting {
                    S::Fine => ids.fine,
                    S::Margin => ids.margin,
                    S::Fixed => ids.fixed,
                    S::Distance => ids.distance,
                    S::Delay => ids.delay,
                    _ => ids.height,
                };
                cfg.set_int(id, value);
                id
            }
            S::Enabled | S::Cameras | S::Meter | S::Gun | S::Debug | S::Fines | S::Map => {
                let id = match setting {
                    S::Fines => ids.fines,
                    S::Map => ids.map,
                    S::Enabled => ids.enabled,
                    S::Cameras => ids.cameras,
                    S::Meter => ids.meter,
                    S::Gun => ids.gun,
                    _ => ids.debug,
                };
                cfg.set_bool(id, value != 0);
                id
            }
        };
        self.set(id, value);
    }

    fn press(&self, presses: &[menu::Button]) {
        for &button in presses {
            let view = self.view();
            let effect = lock(&self.menu).press(button, &view);
            if let Some(effect) = effect {
                self.apply(effect);
            }
        }
    }

    fn report(&self, what: &str, payload: &(dyn std::any::Any + Send)) {
        if self.failed.swap(true, Ordering::AcqRel) {
            return;
        }
        let why = payload
            .downcast_ref::<&str>()
            .map(ToString::to_string)
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_default();
        self.log(LogLevel::Error, &format!("{what} stopped: {why}"));
    }
}

impl NativeMod for MimiPolice {
    const HAS_OVERLAY: bool = true;

    const HAS_KEY_LISTENER: bool = true;
    const HAS_GAMEPAD_LISTENER: bool = true;

    fn init(host: Host) -> Result<Self, String> {
        let police = police::Police::new(host);
        let me = Self {
            host,
            rules: Mutex::new(Rules::default()),
            ids: Mutex::new(Ids::default()),
            changed: AtomicBool::new(true),
            scanning: AtomicBool::new(false),
            best: AtomicU32::new(police.best),
            cameras: AtomicU32::new(police.cameras_found() as u32),
            nearest: AtomicU32::new(u32::MAX),
            scan: AtomicU32::new(u32::MAX),
            police: Mutex::new(police),
            map: Mutex::new(map::Map::default()),
            reveal: AtomicU32::new(0),
            hud: Mutex::new(hud::Hud::default()),
            art_loaded: Mutex::new(None),
            failed: AtomicBool::new(false),
            menu: Mutex::new(menu::Menu::default()),
            pads: Mutex::new(menu::PadNav::default()),
            pad_used: AtomicBool::new(false),
        };
        me.log(
            LogLevel::Info,
            &format!(
                "Loaded | personal best {} mph | {} highway cameras",
                me.best.load(Ordering::Relaxed),
                me.cameras.load(Ordering::Relaxed)
            ),
        );
        Ok(me)
    }

    fn register(&self, host: Host) -> Result<(), String> {
        if !map::register_with_vise(host) {
            self.log(
                LogLevel::Warn,
                "The scripts folder is missing: cameras stay off the map.",
            );
        }
        let user = std::ptr::from_ref(self) as usize;
        let cfg = host.config();
        let d = Rules::default();
        let need = |id: Option<ConfigId>, key: &str| {
            id.ok_or_else(|| format!("failed to register '{key}'"))
        };
        let flag = |key: &str, label: &str, help: &str, default: bool| {
            need(
                cfg.register_bool(key, label, help, default, Some(on_bool), user),
                key,
            )
        };
        #[allow(clippy::too_many_arguments)]
        let number =
            |key: &str, label: &str, help: &str, default: u32, low: i64, high: i64, step: i64| {
                need(
                    cfg.register_int(
                        key,
                        label,
                        help,
                        i64::from(default),
                        low,
                        high,
                        step,
                        Some(on_int),
                        user,
                    ),
                    key,
                )
            };
        let ids = Ids {
            enabled: flag(
                "enabled",
                "Speeding penalties",
                "Switch off to stop new penalties. Existing stars stay in place.",
                d.enabled,
            )?,
            dynamic: need(
                cfg.register_choice(
                    "speed_mode",
                    "Speed mode",
                    "Road limit follows the current road. Fixed speed uses one speed everywhere.",
                    menu::SPEED_MODES,
                    u32::from(d.dynamic),
                    Some(on_choice),
                    user,
                ),
                "speed_mode",
            )?,
            margin: number(
                "margin",
                "Margin over limit (mph)",
                "In Road limit mode, how far over the limit police react.",
                d.margin,
                0,
                30,
                1,
            )?,
            fixed: number(
                "fixed_mph",
                "Fixed speed (mph)",
                "Used in Fixed speed mode and whenever the road limit is unknown.",
                d.fixed,
                20,
                200,
                5,
            )?,
            distance: number(
                "distance",
                "Detection distance (m)",
                "An officer needs a clear view within this distance.",
                d.distance as u32,
                10,
                45,
                5,
            )?,
            delay: number(
                "second_star",
                "Second star (seconds)",
                "Keep speeding this long for a second star. 0 gives one star only.",
                d.delay as u32,
                0,
                30,
                1,
            )?,
            height: number(
                "height",
                "Height difference (m)",
                "Ignore officers on roads further above or below than this.",
                d.height as u32,
                1,
                15,
                1,
            )?,
            meter: flag(
                "speedometer",
                "Analogue speedometer",
                "Show the dial while driving, and the limit card in Road limit mode.",
                d.meter,
            )?,
            gun: flag(
                "speed_gun",
                "Police speed gun",
                "Show your recorded speed when you pass an officer. F7 or LB + Right scans traffic.",
                d.gun,
            )?,
            cameras: flag(
                "cameras",
                "Highway cameras",
                "Speed cameras beside highways catch you when you pass them speeding.",
                d.cameras,
            )?,
            debug: flag(
                "debug",
                "Debug logging",
                "Record speed checks in the PengVIn log for troubleshooting.",
                d.debug,
            )?,
            fines: flag(
                "camera_fines",
                "Camera fines",
                "Off, cameras only give a warning ticket. On, they take the fine amount from your cash.",
                d.fines,
            )?,
            fine: number(
                "fine",
                "Fine amount ($)",
                "What a camera takes from your cash when camera fines are on.",
                d.fine,
                50,
                1000,
                25,
            )?,
            map: flag(
                "map_cameras",
                "Cameras on map",
                "Show the speed cameras you have driven near on the map.",
                d.map,
            )?,
            icon: need(
                cfg.register_choice(
                    "map_icon",
                    "Map icon",
                    "The icon the cameras use on the map.",
                    map::ICON_NAMES,
                    d.icon,
                    Some(on_choice),
                    user,
                ),
                "map_icon",
            )?,
        };
        *lock(&self.ids) = ids;
        need(
            cfg.register_button(
                "best",
                "Personal best",
                "Shows your top recorded driving speed.",
                on_best,
                user,
            ),
            "best",
        )?;
        need(
            cfg.register_button(
                "defaults",
                "Restore defaults",
                "Put every rule back to how it came.",
                on_defaults,
                user,
            ),
            "defaults",
        )?;
        self.reload(&cfg);

        host.actions()
            .action("scan_traffic", "Traffic scanner")
            .description("Aim at a car to read its speed and distance. Press again to stop.")
            .default_key(KeyChord::key(VK_F7))
            .default_pad(PadChord::new(PAD_LEFT_SHOULDER | PAD_DPAD_RIGHT))
            .on_trigger(on_scan, user)
            .ok_or_else(|| "failed to register 'scan_traffic'".to_owned())?;
        host.actions()
            .action("open_menu", "Open the police menu")
            .description("Opens and closes Mimi's Police menu.")
            .default_key(KeyChord::key(VK_F6))
            .default_pad(PadChord::new(PAD_LEFT_SHOULDER | PAD_DPAD_LEFT))
            .on_trigger(on_menu, user)
            .ok_or_else(|| "failed to register 'open_menu'".to_owned())?;
        Ok(())
    }

    fn tick(&self, _frame: u32, dt: f64, player_ready: bool) {
        let result = catch_unwind(AssertUnwindSafe(|| {
            let rules = *lock(&self.rules);
            let game = game::Game::new(self.host);
            let mut police = lock(&self.police);
            if self.changed.swap(false, Ordering::AcqRel) {
                police.reset();
            }
            match self.reveal.swap(0, Ordering::AcqRel) {
                REVEAL_ALL => police.reveal_all(true),
                HIDE_ALL => police.reveal_all(false),
                SCAN_MAP => police.start_scan(),
                MARK_NEAREST => {
                    if let Some(at) = police.mark_nearest() {
                        map::mark(self.host.events(), at);
                    }
                }
                _ => {}
            }
            let scanning = self.scanning.load(Ordering::Acquire);
            police.frame(&game, &rules, dt as f32, player_ready, scanning);
            self.best.store(police.best, Ordering::Release);
            self.cameras
                .store(police.cameras_found() as u32, Ordering::Release);
            let nearest = police.nearest().map_or(u32::MAX, |(m, dir)| {
                (m.min(0x0FFF_FFFF) << 3) | u32::from(dir)
            });
            self.nearest.store(nearest, Ordering::Release);
            self.scan.store(
                police.scan_progress().unwrap_or(u32::MAX),
                Ordering::Release,
            );
            *lock(&self.hud) = police.hud.clone();
            let show = rules.map && rules.cameras && player_ready;
            lock(&self.map).sync(
                self.host.events(),
                police.sites(),
                show,
                rules.icon as usize,
                dt as f32,
            );
        }));
        if let Err(payload) = result {
            self.report("Police checks", &*payload);
        }
    }

    fn overlay(&self, surface: &Overlay) {
        let result = catch_unwind(AssertUnwindSafe(|| {
            if lock(&self.art_loaded).is_none() {
                self.load_art(surface);
            }
            let hud = lock(&self.hud).clone();
            let mut art = hud::draw(surface, &hud, Instant::now());
            let view = self.view();
            let pad = self.pad_used.load(Ordering::Relaxed);
            art &= menu::draw(surface, &lock(&self.menu), &view, pad);
            if !art {
                self.load_art(surface);
            }
        }));
        if let Err(payload) = result {
            self.report("Police HUD", &*payload);
        }
    }

    fn on_key(&self, vk: u8, down: bool, _repeats: u16, _modifiers: u8) -> bool {
        let taken = catch_unwind(AssertUnwindSafe(|| {
            if !lock(&self.menu).is_open() {
                return false;
            }
            let Some(button) = menu::key_button(vk) else {
                return false;
            };
            if down {
                self.pad_used.store(false, Ordering::Relaxed);
                self.press(&[button]);
            }
            true
        }));
        taken.unwrap_or(false)
    }

    fn on_gamepad(&self, slot: u32, connected: bool, pad: &mut Pad) -> u32 {
        let taken = catch_unwind(AssertUnwindSafe(|| {
            let open = lock(&self.menu).is_open();
            let (presses, taken) =
                lock(&self.pads).poll(slot as usize, connected, pad.buttons, open, Instant::now());
            if !presses.is_empty() {
                self.pad_used.store(true, Ordering::Relaxed);
            }
            self.press(&presses);
            pad.buttons &= !taken;
            taken
        }));
        taken.unwrap_or(0)
    }

    fn shutdown(&self) {
        lock(&self.police).save();
        self.log(LogLevel::Info, "Saved and stopped.");
    }
}

fn with(user: usize, f: impl FnOnce(&MimiPolice)) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if user == 0 {
            return;
        }

        let m = unsafe { &*(user as *const MimiPolice) };
        f(m);
    }));
}

unsafe extern "C" fn on_bool(user: usize, id: ConfigId, value: bool) {
    with(user, |m| m.set(id, i64::from(value)));
}

unsafe extern "C" fn on_int(user: usize, id: ConfigId, value: i64) {
    with(user, |m| m.set(id, value));
}

unsafe extern "C" fn on_choice(user: usize, id: ConfigId, index: u32) {
    with(user, |m| m.set(id, i64::from(index)));
}

unsafe extern "C" fn on_best(user: usize, _id: ConfigId) {
    with(user, |m| {
        let best = m.best.load(Ordering::Acquire);
        let cameras = m.cameras.load(Ordering::Acquire);
        m.host.toast(
            &format!("Personal best: {best} mph  |  {cameras} highway cameras found"),
            3_500,
        );
    });
}

unsafe extern "C" fn on_defaults(user: usize, _id: ConfigId) {
    with(user, MimiPolice::restore);
}

unsafe extern "C" fn on_menu(user: usize, _id: ActionId) {
    with(user, |m| {
        let pad = m
            .host
            .input()
            .pad_state(0)
            .is_some_and(|p| p.buttons & PAD_LEFT_SHOULDER != 0);
        m.pad_used.store(pad, Ordering::Relaxed);
        lock(&m.menu).toggle();
    });
}

unsafe extern "C" fn on_scan(user: usize, _id: ActionId) {
    with(user, |m| {
        let on = !m.scanning.fetch_xor(true, Ordering::AcqRel);
        m.host.toast(
            if on {
                "Traffic scanner on"
            } else {
                "Traffic scanner off"
            },
            1_500,
        );
    });
}

declare_mod!(MimiPolice);
