use pengvin_mod::Host;

pub type Handle = [u64; 2];
pub const NONE: Handle = [0, 0];

const PLAYER_PED_ID: u64 = 0x6471F11FF69D8A77;
const DOES_ENTITY_EXIST: u64 = 0xD1F0E9882BD42914;
const GET_PED_NEARBY_VEHICLES: u64 = 0x05DEF27D30079634;
const GET_PED_NEARBY_PEDS: u64 = 0x8173B594DC070A03;
const GET_ENTITY_MODEL: u64 = 0x6DEF2C9A2589560C;
const IS_THIS_MODEL_A_CAR: u64 = 0x53852E42645E00E9;
const IS_THIS_MODEL_A_BIKE: u64 = 0xDEDA33888CCE42E0;
const IS_THIS_MODEL_A_QUADBIKE: u64 = 0xEAFCEB0E8164EABF;
const GET_FINAL_RENDERED_CAM_COORD: u64 = 0x13D4BE90ACAD1FDA;
const GET_FINAL_RENDERED_CAM_ROT: u64 = 0x7A22D9359FD97A42;
const GET_ENTITY_COORDS: u64 = 0x6C660BB25792A0F9;
const HAS_ENTITY_CLEAR_LOS_TO_ENTITY: u64 = 0xD2DC5E5303200848;
const GET_ENTITY_SPEED: u64 = 0x5ACC207E04945AEF;
const GET_ENTITY_VELOCITY: u64 = 0x27306B56B7FA2D4E;
const IS_ENTITY_DEAD: u64 = 0x18AFB44582A4E077;
const IS_POINT_ON_ROAD: u64 = 0x03AC94F6EDA40B54;
const GET_NTH_CLOSEST_VEHICLE_NODE_ID_WITH_HEADING: u64 = 0x58088992BEEB1557;
const IS_VEHICLE_NODE_ID_VALID: u64 = 0x0B0F4C34A7D65FD5;
const GET_VEHICLE_NODE_POSITION: u64 = 0xDB211E0471728D00;
const GET_ROAD_NODE_SPEED_LIMIT: u64 = 0x59394921903842F9;
const GET_SEGMENT_SPEED_LIMIT_FOR_VEHICLE: u64 = 0x0E2EAF351DD42328;
const GET_VEHICLE_NODE_TYPE: u64 = 0xFBB64A2F78B3A94C;
const GET_STREET_NAME_AT_COORD: u64 = 0x4B3E1B3FD14BEF8D;
const GET_POSITION_BY_SIDE_OF_ROAD_USING_HEADING: u64 = 0xDDEDEFC91E014B73;
const GET_SCREEN_COORD_FROM_WORLD_COORD: u64 = 0x3374F13934AF2850;
const GET_GAME_TIMER: u64 = 0x582C0998B0981713;
const GET_PLAYER_CHARACTER_HASH: u64 = 0x6BB683FC651CCE47;
const GET_CLOCK_HOURS: u64 = 0x3D4E6E6637D30DF7;
const GET_CLOCK_MINUTES: u64 = 0x47DC2440B1E9DDCE;
const IS_PED_A_COP: u64 = 0xCC532654BF7AE433;
const GET_MAX_WANTED_LEVEL: u64 = 0x1D4867B52FB3052E;
const IS_WANTED_LEVEL_DISABLED: u64 = 0x607BEC74A4846816;
const GET_PLAYER_WANTED_LEVEL: u64 = 0xF6740262543ACD06;
const SET_PLAYER_WANTED_LEVEL: u64 = 0x88C97E5E37D82C5F;
const GET_VEHICLE_PED_IS_USING: u64 = 0xE5D157829F6B52FE;
const GET_DRIVER_SEAT_INDEX: u64 = 0x6CAB093019D8AB2F;
const GET_PED_IN_VEHICLE_SEAT: u64 = 0x8F49AC9944BF22DD;

pub fn joaat(name: &str) -> u32 {
    let mut h: u32 = 0;
    for b in name.bytes() {
        h = h.wrapping_add(u32::from(b.to_ascii_lowercase()));
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
    }
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h.wrapping_add(h << 15)
}

#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct Out([u8; 64]);

impl Out {
    fn new() -> Self {
        Self([0; 64])
    }

    fn with_f32(value: f32) -> Self {
        let mut out = Self::new();
        out.0[..4].copy_from_slice(&value.to_le_bytes());
        out
    }

    fn with_i32(value: i32) -> Self {
        let mut out = Self::new();
        out.0[..4].copy_from_slice(&value.to_le_bytes());
        out
    }

    fn ptr(&mut self) -> u64 {
        self.0.as_mut_ptr() as u64
    }

    fn word(&self, at: usize) -> [u8; 4] {
        let mut bytes = [0; 4];
        bytes.copy_from_slice(&self.0[at..at + 4]);
        bytes
    }

    fn f32(&self, at: usize) -> f32 {
        f32::from_le_bytes(self.word(at))
    }

    fn i32(&self, at: usize) -> i32 {
        i32::from_le_bytes(self.word(at))
    }

    fn u32(&self, at: usize) -> u32 {
        u32::from_le_bytes(self.word(at))
    }

    fn u64(&self, at: usize) -> u64 {
        let mut bytes = [0; 8];
        bytes.copy_from_slice(&self.0[at..at + 8]);
        u64::from_le_bytes(bytes)
    }

    fn vector(&self) -> Option<[f32; 3]> {
        let v = [self.f32(0), self.f32(4), self.f32(8)];
        v.iter().all(|c| c.is_finite()).then_some(v)
    }
}

fn v3(p: [f32; 3]) -> [u64; 2] {
    [
        u64::from(p[0].to_bits()) | (u64::from(p[1].to_bits()) << 32),
        u64::from(p[2].to_bits()),
    ]
}

fn f(value: f32) -> u64 {
    u64::from(value.to_bits())
}

fn i(value: i32) -> u64 {
    u64::from(value as u32)
}

fn unpack(r: [u64; 2]) -> [f32; 3] {
    [
        f32::from_bits(r[0] as u32),
        f32::from_bits((r[0] >> 32) as u32),
        f32::from_bits(r[1] as u32),
    ]
}

#[derive(Clone, Copy)]
pub struct Node {
    pub id: i32,
    pub heading: f32,
    pub lanes: i32,
}

#[derive(Clone, Copy)]
pub struct Game {
    host: Host,
}

impl Game {
    pub fn new(host: Host) -> Self {
        Self { host }
    }

    fn call<const N: usize>(&self, hash: u64, args: &[u64]) -> Option<[u64; N]> {
        let natives = self.host.natives();
        if !natives.exists(hash) {
            return None;
        }

        unsafe { natives.call::<N>(hash, args) }
    }

    fn run(&self, hash: u64, args: &[u64]) -> bool {
        let natives = self.host.natives();
        if !natives.exists(hash) {
            return false;
        }

        unsafe { natives.call_void(hash, args) }
    }

    fn flag(&self, hash: u64, args: &[u64]) -> bool {
        self.call::<1>(hash, args).is_some_and(|r| r[0] & 0xFF != 0)
    }

    fn int(&self, hash: u64, args: &[u64]) -> Option<i32> {
        self.call::<1>(hash, args).map(|r| r[0] as u32 as i32)
    }

    fn float(&self, hash: u64, args: &[u64]) -> Option<f32> {
        self.call::<1>(hash, args)
            .map(|r| f32::from_bits(r[0] as u32))
            .filter(|v| v.is_finite())
    }

    fn handle(&self, hash: u64, args: &[u64]) -> Handle {
        self.call::<2>(hash, args).unwrap_or(NONE)
    }

    fn vector(&self, hash: u64, args: &[u64]) -> Option<[f32; 3]> {
        self.call::<2>(hash, args)
            .map(unpack)
            .filter(|v| v.iter().all(|c| c.is_finite()))
    }

    pub fn player(&self) -> Handle {
        self.handle(PLAYER_PED_ID, &[])
    }

    pub fn exists(&self, h: Handle) -> bool {
        h != NONE && self.flag(DOES_ENTITY_EXIST, &h)
    }

    pub fn dead(&self, h: Handle) -> bool {
        self.flag(IS_ENTITY_DEAD, &h)
    }

    pub fn coords(&self, h: Handle) -> Option<[f32; 3]> {
        self.vector(GET_ENTITY_COORDS, &[h[0], h[1], 1])
    }

    pub fn velocity(&self, h: Handle) -> Option<[f32; 3]> {
        self.vector(GET_ENTITY_VELOCITY, &[h[0], h[1], i(-1)])
    }

    pub fn speed(&self, h: Handle) -> Option<f32> {
        self.float(GET_ENTITY_SPEED, &h)
    }

    pub fn vehicle_using(&self, ped: Handle) -> Handle {
        self.handle(GET_VEHICLE_PED_IS_USING, &[ped[0], ped[1], 0])
    }

    pub fn driver_of(&self, vehicle: Handle) -> Handle {
        let Some(seat) = self.int(GET_DRIVER_SEAT_INDEX, &vehicle) else {
            return NONE;
        };
        self.handle(GET_PED_IN_VEHICLE_SEAT, &[vehicle[0], vehicle[1], i(seat)])
    }

    pub fn road_vehicle(&self, vehicle: Handle) -> bool {
        let Some(model) = self.call::<1>(GET_ENTITY_MODEL, &vehicle).map(|r| r[0]) else {
            return false;
        };
        [
            IS_THIS_MODEL_A_CAR,
            IS_THIS_MODEL_A_BIKE,
            IS_THIS_MODEL_A_QUADBIKE,
        ]
        .into_iter()
        .any(|hash| self.flag(hash, &[model]))
    }

    pub fn bike(&self, vehicle: Handle) -> bool {
        self.call::<1>(GET_ENTITY_MODEL, &vehicle)
            .is_some_and(|r| self.flag(IS_THIS_MODEL_A_BIKE, &[r[0]]))
    }

    pub fn is_cop(&self, ped: Handle) -> bool {
        self.flag(IS_PED_A_COP, &ped)
    }

    pub fn clear_view(&self, from: Handle, to: Handle) -> bool {
        self.flag(
            HAS_ENTITY_CLEAR_LOS_TO_ENTITY,
            &[from[0], from[1], to[0], to[1], 1, 0],
        )
    }

    pub fn nearby(&self, ped: Handle, vehicles: bool) -> Vec<Handle> {
        let mut out = Out::new();
        let called = if vehicles {
            self.run(GET_PED_NEARBY_VEHICLES, &[ped[0], ped[1], out.ptr()])
        } else {
            self.run(GET_PED_NEARBY_PEDS, &[ped[0], ped[1], out.ptr(), i(-1)])
        };
        let address = out.u64(0);
        if !called || !(65_536..(1 << 47)).contains(&address) {
            return Vec::new();
        }
        let memory = self.host.memory();
        let mut header = [0u8; 40];
        if !memory.read(address as usize, &mut header) {
            return Vec::new();
        }
        let count = u32::from_le_bytes([header[8], header[9], header[10], header[11]]) as usize;
        let stride = u32::from_le_bytes([header[16], header[17], header[18], header[19]]);
        if count == 0 || count > 32 || stride != 16 {
            return Vec::new();
        }
        let mut data = vec![0u8; count * 16];
        if !memory.read(address as usize + 40, &mut data) {
            return Vec::new();
        }
        data.as_chunks::<16>()
            .0
            .iter()
            .map(|c| {
                let (a, b) = c.split_at(8);
                [
                    u64::from_le_bytes(a.try_into().unwrap_or_default()),
                    u64::from_le_bytes(b.try_into().unwrap_or_default()),
                ]
            })
            .collect()
    }

    pub fn camera_coord(&self) -> Option<[f32; 3]> {
        self.vector(GET_FINAL_RENDERED_CAM_COORD, &[])
    }

    pub fn camera_rot(&self) -> Option<[f32; 3]> {
        self.vector(GET_FINAL_RENDERED_CAM_ROT, &[i(2)])
    }

    pub fn on_road(&self, p: [f32; 3]) -> bool {
        self.flag(IS_POINT_ON_ROAD, &v3(p))
    }

    pub fn node(&self, p: [f32; 3]) -> Option<Node> {
        let mut heading = Out::new();
        let mut lanes = Out::new();
        let v = v3(p);
        let id = self.int(
            GET_NTH_CLOSEST_VEHICLE_NODE_ID_WITH_HEADING,
            &[v[0], v[1], i(1), heading.ptr(), lanes.ptr(), i(0)],
        )?;
        if !self.flag(IS_VEHICLE_NODE_ID_VALID, &[i(id)]) {
            return None;
        }
        Some(Node {
            id,
            heading: heading.f32(0),
            lanes: lanes.i32(0),
        })
    }

    pub fn node_position(&self, id: i32) -> Option<[f32; 3]> {
        let mut out = Out::with_f32(f32::INFINITY);
        self.run(GET_VEHICLE_NODE_POSITION, &[i(id), out.ptr()]);
        out.vector()
    }

    pub fn node_limit(&self, id: i32) -> Option<f32> {
        self.float(GET_ROAD_NODE_SPEED_LIMIT, &[i(id), 1])
    }

    pub fn segment_limit(&self, vehicle: Handle) -> Option<f32> {
        self.float(
            GET_SEGMENT_SPEED_LIMIT_FOR_VEHICLE,
            &[vehicle[0], vehicle[1], 1],
        )
    }

    pub fn highway(&self, node: &Node) -> bool {
        if node.lanes < 2 {
            return false;
        }
        let mut kind = Out::with_i32(-1);
        self.flag(GET_VEHICLE_NODE_TYPE, &[i(node.id), kind.ptr()]) && kind.i32(0) == 0
    }

    pub fn street(&self, p: [f32; 3]) -> u32 {
        let mut road = Out::new();
        let mut cross = Out::new();
        let v = v3(p);
        self.run(
            GET_STREET_NAME_AT_COORD,
            &[v[0], v[1], road.ptr(), cross.ptr()],
        );
        road.u32(0)
    }

    pub fn roadside(&self, p: [f32; 3], toward: f32, node_heading: f32) -> Option<[f32; 3]> {
        let mut out = Out::new();
        let mut heading = Out::with_f32(node_heading);
        let v = v3(p);
        self.flag(
            GET_POSITION_BY_SIDE_OF_ROAD_USING_HEADING,
            &[v[0], v[1], f(toward), out.ptr(), heading.ptr()],
        )
        .then(|| out.vector())
        .flatten()
    }

    pub fn screen(&self, p: [f32; 3]) -> Option<(f32, f32)> {
        let mut x = Out::new();
        let mut y = Out::new();
        let v = v3(p);
        if !self.flag(
            GET_SCREEN_COORD_FROM_WORLD_COORD,
            &[v[0], v[1], x.ptr(), y.ptr()],
        ) {
            return None;
        }
        let (u, v) = (x.f32(0), y.f32(0));
        ((0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v)).then_some((u, v))
    }

    pub fn game_timer(&self) -> Option<i32> {
        self.int(GET_GAME_TIMER, &[])
    }

    pub fn character(&self) -> u32 {
        self.int(GET_PLAYER_CHARACTER_HASH, &[i(0)])
            .map_or(0, |v| v as u32)
    }

    pub fn clock(&self) -> Option<(i32, i32)> {
        Some((
            self.int(GET_CLOCK_HOURS, &[])?,
            self.int(GET_CLOCK_MINUTES, &[])?,
        ))
    }

    pub fn max_wanted(&self) -> i32 {
        self.int(GET_MAX_WANTED_LEVEL, &[]).unwrap_or(0)
    }

    pub fn wanted_disabled(&self, player: Handle) -> bool {
        self.flag(IS_WANTED_LEVEL_DISABLED, &player)
    }

    pub fn wanted(&self, player: Handle) -> i32 {
        self.int(GET_PLAYER_WANTED_LEVEL, &player).unwrap_or(-1)
    }

    pub fn set_wanted(&self, player: Handle, stars: i32) {
        self.run(SET_PLAYER_WANTED_LEVEL, &[player[0], player[1], i(stars)]);
    }
}

#[cfg(test)]
mod tests {
    use super::joaat;

    #[test]
    fn joaat_matches_the_game() {
        assert_eq!(joaat("adder"), 0xB779A091);
        assert_eq!(joaat("PLAYER_ZERO"), 0xD7114C9);
    }
}
