//! Create: Loconautics by Lycoris (MIT code/data, ARR art loaded from the original jar).
//! Standalone Horizon native mod connecting to `physblock::api`.

mod joined;
mod palette;
mod picker;
mod sprites;
mod transmission;
mod variant_data;

use glamx::IVec3;
use mod_api::{
    self, BlockPart, BlockUpdateFlags, ClientHost, Flow, Hooks, InteractionResult, LevelRef,
    Registrar, RegistrationContext, ServerHost, SoundSource,
};
use physblock::api as pb;

pub(crate) struct Addon;
impl Addon { pub(crate) fn on(&self) -> bool { true } }
pub(crate) const ADDON: Addon = Addon;

pub(crate) mod glamx {
    use std::ops::{Add, Neg, Sub};
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub struct IVec3 { pub x: i32, pub y: i32, pub z: i32 }
    impl IVec3 {
        pub const ZERO: Self = Self::new(0, 0, 0);
        pub const X: Self = Self::new(1, 0, 0);
        pub const NEG_X: Self = Self::new(-1, 0, 0);
        pub const Y: Self = Self::new(0, 1, 0);
        pub const NEG_Y: Self = Self::new(0, -1, 0);
        pub const Z: Self = Self::new(0, 0, 1);
        pub const NEG_Z: Self = Self::new(0, 0, -1);
        pub const fn new(x: i32, y: i32, z: i32) -> Self { Self { x, y, z } }
        pub const fn from_array(a: [i32; 3]) -> Self { Self { x: a[0], y: a[1], z: a[2] } }
        pub const fn to_array(self) -> [i32; 3] { [self.x, self.y, self.z] }
        pub const fn max_element(self) -> i32 {
            let m = if self.x > self.y { self.x } else { self.y };
            if m > self.z { m } else { self.z }
        }
    }
    impl Add for IVec3 { type Output = Self; fn add(self, r: Self) -> Self { Self::new(self.x + r.x, self.y + r.y, self.z + r.z) } }
    impl Sub for IVec3 { type Output = Self; fn sub(self, r: Self) -> Self { Self::new(self.x - r.x, self.y - r.y, self.z - r.z) } }
    impl Neg for IVec3 { type Output = Self; fn neg(self) -> Self { Self::new(-self.x, -self.y, -self.z) } }
}

pub(crate) mod api {
    use crate::glamx::IVec3;
    pub(crate) fn vec_of(d: mod_api::Direction) -> IVec3 {
        match d {
            mod_api::Direction::Down => IVec3::NEG_Y,
            mod_api::Direction::Up => IVec3::Y,
            mod_api::Direction::North => IVec3::NEG_Z,
            mod_api::Direction::South => IVec3::Z,
            mod_api::Direction::West => IVec3::NEG_X,
            mod_api::Direction::East => IVec3::X,
        }
    }
}

pub(crate) mod balloon {
    use crate::glamx::IVec3;
    use mod_api::{BlockUpdateFlags, LevelRef, ServerHost};
    pub(crate) fn rgba(bytes: &[u8]) -> Option<(usize, usize, Vec<u8>)> {
        physblock::api::decode_png(bytes)
    }
    pub(crate) fn set(host: &mut dyn ServerHost, level: LevelRef, pos: IVec3, state: &str) {
        if let Some(b) = host.block_state_id(state) {
            let _ = level.set_block(host, pos.to_array(), b, BlockUpdateFlags::CLIENTS | BlockUpdateFlags::NEIGHBORS);
        }
    }
}

pub(crate) mod fluids {
    use crate::glamx::IVec3;
    pub(crate) fn dir_name(d: IVec3) -> &'static str {
        match (d.x, d.y, d.z) {
            (0, -1, 0) => "down",
            (0, 1, 0) => "up",
            (0, 0, -1) => "north",
            (0, 0, 1) => "south",
            (-1, 0, 0) => "west",
            _ => "east",
        }
    }
}

pub(crate) mod sawing {
    use mod_api::{Host, Identifier, ItemStack};
    pub(crate) fn stack_of(host: &dyn Host, id: &str, count: u32) -> Option<ItemStack> {
        let ident = Identifier::parse(id).ok()?;
        let key = host.item_key(&ident)?;
        ItemStack::new(key, count)
    }
}

const DYES: [&str; 16] = [
    "white", "light_gray", "gray", "black", "brown", "red", "orange", "yellow",
    "lime", "green", "cyan", "light_blue", "blue", "purple", "magenta", "pink",
];
const PLAIN: &str = "industrial";
const GRATES: [&str; 8] = ["plain", "brace", "net", "mesh", "frame", "scaffold", "lattice", "grille"];
const WRAPS: [&str; 8] = ["amethyst", "copper", "diamond", "emerald", "gold", "obsidian", "redstone", "zinc"];
const COLORS: usize = DYES.len() + 1;

fn color(i: usize) -> &'static str {
    DYES.get(i).copied().unwrap_or(PLAIN)
}

fn bolted(name: &str) -> Option<usize> {
    let name = name.strip_prefix("loconautics:")?.strip_suffix("_bolted")?;
    (0..COLORS).find(|i| color(*i) == name)
}

fn bolted_name(i: usize) -> String {
    format!("loconautics:{}_bolted", color(i))
}

fn is_dye(held: &str) -> bool {
    held.starts_with("minecraft:") && held.ends_with("_dye")
}

fn filled(casing: &str, held: &str, axis: usize) -> Option<String> {
    let name = casing.strip_suffix("_casing").filter(|n| bolted(n).is_some())?;
    let a = ["x", "y", "z"][axis];
    Some(match held {
        "create:shaft" => format!("{name}_encased_shaft[axis={a}]"),
        "create:cogwheel" | "create:large_cogwheel" => format!("{name}_encased_{}[axis={a},bottom_shaft=false,top_shaft=false]", &held["create:".len()..]),
        "create:fluid_pipe" => {
            let open = |i: usize| i == axis;
            format!("{name}_encased_fluid_pipe[down={y},east={x},north={z},south={z},up={y},west={x}]", x = open(0), y = open(1), z = open(2))
        }
        _ => return None,
    })
}

fn painted(state: &str, dye: &str) -> Option<String> {
    let rest = state.strip_prefix("loconautics:")?;
    let old = DYES.into_iter().chain([PLAIN]).filter(|c| rest.strip_prefix(c).is_some_and(|r| r.starts_with('_'))).max_by_key(|c| c.len())?;
    (old != dye && DYES.contains(&dye)).then(|| format!("loconautics:{dye}{}", &rest[old.len()..]))
}

fn look_axis(yaw: f32, pitch: f32) -> usize {
    let (yr, pr) = (yaw.to_radians(), pitch.to_radians());
    let (vx, vy, vz) = ((-yr.sin() * pr.cos()).abs(), (-pr.sin()).abs(), (yr.cos() * pr.cos()).abs());
    if vy >= vx && vy >= vz { 1 } else if vx >= vz { 0 } else { 2 }
}

struct Dyed;

#[mod_api::horizon_part]
impl BlockPart for Dyed {
    fn use_item_on(&self, host: &mut dyn ServerHost, e: &mut mod_api::UseItemOnEvent<'_>) -> Option<InteractionResult> {
        let c = e.click;
        let id = c.stack?.item().id(&*host).to_string();
        let state = host.block_state_string(e.state)?;
        let dye = id.strip_prefix("minecraft:").and_then(|d| d.strip_suffix("_dye"));
        let [yaw, pitch] = host.player(c.player)?.entity().rotation(&*host)?;
        let look = look_axis(yaw, pitch);
        let (new, sound) = match dye {
            Some(dye) => (painted(&state, dye)?, None),
            None => (filled(pb::State::new(&state).id(), &id, look)?, Some("minecraft:block.netherite_block.place")),
        };
        let player = host.player(c.player)?;
        if player.may_build(&*host) != Some(true) {
            return Some(InteractionResult::Fail);
        }
        let level: LevelRef = player.entity().level(&*host)?;
        let pos = IVec3::from_array(c.pos);
        if let Some(b) = host.block_state_id(&new) {
            let _ = level.set_block(host, pos.to_array(), b, BlockUpdateFlags::CLIENTS | BlockUpdateFlags::NEIGHBORS);
        }
        if !player.has_infinite_materials(&*host).unwrap_or(false) {
            let living = mod_api::LivingRef::new(player.entity());
            let left = living.hand_item(&*host, c.hand).and_then(|s| s.shrink(1));
            let _ = living.set_hand_item(host, c.hand, left);
        }
        let pitch = if sound.is_some() { 0.8 } else { 1.0 };
        let at = [pos.x as f64 + 0.5, pos.y as f64 + 0.5, pos.z as f64 + 0.5];
        pb::play_sound(host, level, sound.unwrap_or("minecraft:item.dye.use"), at, SoundSource::Blocks, 1.0, pitch);
        Some(InteractionResult::Success)
    }
}

struct ToggleProp(&'static str);

#[mod_api::horizon_part]
impl BlockPart for ToggleProp {
    fn use_without_item(&self, host: &mut dyn ServerHost, e: &mut mod_api::UseWithoutItemEvent<'_>) -> Option<InteractionResult> {
        let player = host.player(e.click.player)?;
        if player.may_build(&*host) != Some(true) {
            return Some(InteractionResult::Fail);
        }
        let level = player.entity().level(&*host)?;
        let state = host.block_state_string(e.state)?;
        let st = pb::State::new(&state);
        let cur = st.is(self.0);
        let next = st.with(self.0, if cur { "false" } else { "true" });
        let id = host.block_state_id(&next)?;
        let _ = level.set_block(host, e.click.pos, id, BlockUpdateFlags::CLIENTS | BlockUpdateFlags::NEIGHBORS);
        let at = [e.click.pos[0] as f64 + 0.5, e.click.pos[1] as f64 + 0.5, e.click.pos[2] as f64 + 0.5];
        pb::play_sound(host, level, "minecraft:block.lever.click", at, SoundSource::Blocks, 0.5, if cur { 0.5 } else { 0.6 });
        Some(InteractionResult::Success)
    }
}

struct FacingBlock {
    horizontal: bool,
    dyeable: bool,
    toggle_prop: Option<&'static str>,
}

#[mod_api::horizon_part]
impl BlockPart for FacingBlock {
    fn state_for_placement(&self, level: &dyn mod_api::LevelHost, e: &mut mod_api::StateForPlacementEvent<'_>) -> Option<Option<mod_api::BlockState>> {
        let base = level.state_string(e.state)?;
        let dir = if self.horizontal {
            let y = e.context.yaw.rem_euclid(360.0);
            if !(45.0..315.0).contains(&y) { "north" }
            else if y < 135.0 { "east" }
            else if y < 225.0 { "south" }
            else { "west" }
        } else {
            match e.context.face {
                mod_api::Direction::Down => "down",
                mod_api::Direction::Up => "up",
                mod_api::Direction::North => "north",
                mod_api::Direction::South => "south",
                mod_api::Direction::West => "west",
                mod_api::Direction::East => "east",
            }
        };
        let next = pb::State::new(&base).with("facing", dir);
        level.block_state_id(&next).map(Some)
    }

    fn use_item_on(&self, host: &mut dyn ServerHost, e: &mut mod_api::UseItemOnEvent<'_>) -> Option<InteractionResult> {
        if !self.dyeable {
            return None;
        }
        let c = e.click;
        let id = c.stack?.item().id(&*host).to_string();
        let dye = id.strip_prefix("minecraft:").and_then(|d| d.strip_suffix("_dye"))?;
        let state = host.block_state_string(e.state)?;
        let new = painted(&state, dye)?;
        let player = host.player(c.player)?;
        if player.may_build(&*host) != Some(true) {
            return Some(InteractionResult::Fail);
        }
        let level = player.entity().level(&*host)?;
        if let Some(b) = host.block_state_id(&new) {
            let _ = level.set_block(host, c.pos, b, BlockUpdateFlags::CLIENTS | BlockUpdateFlags::NEIGHBORS);
        }
        if !player.has_infinite_materials(&*host).unwrap_or(false) {
            let living = mod_api::LivingRef::new(player.entity());
            let left = living.hand_item(&*host, c.hand).and_then(|s| s.shrink(1));
            let _ = living.set_hand_item(host, c.hand, left);
        }
        let at = [c.pos[0] as f64 + 0.5, c.pos[1] as f64 + 0.5, c.pos[2] as f64 + 0.5];
        pb::play_sound(host, level, "minecraft:item.dye.use", at, SoundSource::Blocks, 1.0, 1.0);
        Some(InteractionResult::Success)
    }

    fn use_without_item(&self, host: &mut dyn ServerHost, e: &mut mod_api::UseWithoutItemEvent<'_>) -> Option<InteractionResult> {
        let prop = self.toggle_prop?;
        let player = host.player(e.click.player)?;
        if player.may_build(&*host) != Some(true) {
            return Some(InteractionResult::Fail);
        }
        let level = player.entity().level(&*host)?;
        let state = host.block_state_string(e.state)?;
        let st = pb::State::new(&state);
        let cur = st.is(prop);
        let next = st.with(prop, if cur { "false" } else { "true" });
        let id = host.block_state_id(&next)?;
        let _ = level.set_block(host, e.click.pos, id, BlockUpdateFlags::CLIENTS | BlockUpdateFlags::NEIGHBORS);
        let at = [e.click.pos[0] as f64 + 0.5, e.click.pos[1] as f64 + 0.5, e.click.pos[2] as f64 + 0.5];
        pb::play_sound(host, level, "minecraft:block.lever.click", at, SoundSource::Blocks, 0.5, if cur { 0.5 } else { 0.6 });
        Some(InteractionResult::Success)
    }
}

#[derive(Default)]
struct Loconautics;

#[mod_api::horizon_mod]
impl Hooks for Loconautics {
    fn register(&self, r: &mut dyn Registrar, _cx: &RegistrationContext) {
        picker::register(r);
        transmission::register(r);
        for i in 0..COLORS {
            let base = bolted_name(i);
            let casing = format!("{base}_casing");
            let shaft = format!("{base}_encased_shaft");
            let cog = format!("{base}_encased_cogwheel");
            let large_cog = format!("{base}_encased_large_cogwheel");
            let key = r.block_key(&casing);
            r.block_part(key, Dyed);
            pb::wrench::allow(&casing);
            pb::encasing::shaft(&casing, &shaft, Some(&casing));
            pb::fluids::register_encased_pipe(&format!("{base}_encased_fluid_pipe"));
            pb::kinetics::KineticBlock::new(&shaft).register(r);
            pb::kinetics::KineticBlock::new(&cog)
                .cog(pb::kinetics::Cog::Small)
                .register(r);
            pb::kinetics::KineticBlock::new(&large_cog)
                .cog(pb::kinetics::Cog::Large)
                .register(r);
            let block = casing.clone();
            pb::clicks::takes(&casing, move |_, held| is_dye(held) || filled(&block, held, 0).is_some());
        }
        for c in DYES.into_iter().chain([PLAIN]) {
            for kind in GRATES {
                let id = format!("loconautics:{c}_{kind}_grate");
                let key = r.block_key(&id);
                r.block_part(key, Dyed);
                pb::clicks::takes(&id, |_, held| is_dye(held));
            }
            let ns = format!("loconautics:{c}_nozzle_socket");
            let key = r.block_key(&ns);
            r.block_part(key, FacingBlock { horizontal: false, dyeable: true, toggle_prop: None });
            pb::wrench::allow(&ns);
            pb::clicks::takes(&ns, |_, held| is_dye(held));
        }
        for c in DYES {
            for suffix in ["analog_controller", "buffer", "dashboard"] {
                let id = format!("loconautics:{c}_{suffix}");
                let key = r.block_key(&id);
                r.block_part(key, FacingBlock { horizontal: true, dyeable: true, toggle_prop: None });
                pb::wrench::allow(&id);
                pb::clicks::takes(&id, |_, held| is_dye(held));
            }
            for size in ["small", "medium", "big", "double"] {
                let id = format!("loconautics:{c}_{size}_headlight");
                let key = r.block_key(&id);
                r.block_part(key, FacingBlock { horizontal: false, dyeable: true, toggle_prop: Some("powered") });
                pb::wrench::allow(&id);
                pb::clicks::takes(&id, |_, held| is_dye(held));
            }
        }
        // Kinetic single blocks
        pb::kinetics::KineticBlock::new("loconautics:turntable_bearing")
            .stress_impact(4.0)
            .register(r);
        pb::wrench::allow("loconautics:turntable_bearing");
        pb::kinetics::KineticBlock::new("loconautics:hose_winch")
            .stress_impact(4.0)
            .register(r);
        pb::wrench::allow("loconautics:hose_winch");

        // Non-kinetic single blocks
        for (id, horiz, toggle) in [
            ("loconautics:bearing_axle", true, None),
            ("loconautics:turntable_plate", false, None),
            ("loconautics:knuckle", true, Some("connected")),
            ("loconautics:copycat_headstock", false, None),
            ("loconautics:locomotive_gauge", true, None),
            ("loconautics:hose_connector", false, None),
        ] {
            let key = r.block_key(id);
            r.block_part(key, FacingBlock { horizontal: horiz, dyeable: false, toggle_prop: toggle });
            pb::wrench::allow(id);
        }
        let hn_key = r.block_key("loconautics:hose_nozzle");
        r.block_part(hn_key, ToggleProp("powered"));
        pb::wrench::allow("loconautics:hose_nozzle");
        pb::wrench::allow("loconautics:copycat_light");
    }

    fn register_sprite_sources(&self, _cx: &RegistrationContext, e: &mut mod_api::RegisterSpriteSourcesEvent<'_>) {
        e.sources.push(sprites::SOURCE.into());
    }

    fn sprite_source_read(&self, _cx: &RegistrationContext, e: &mut mod_api::SpriteSourceReadEvent<'_>) {
        sprites::answer(e);
    }

    fn register_face_sprite_pickers(&self, _cx: &RegistrationContext, e: &mut mod_api::RegisterFaceSpritePickersEvent<'_>) {
        joined::register(e);
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _e: &mut mod_api::ClientTickPostEvent) {
        picker::tick(host);
    }

    fn interaction_key_mapping_triggered(&self, host: &mut dyn ClientHost, e: &mut mod_api::InteractionKeyMappingTriggeredEvent) -> Flow {
        if e.key == mod_api::InteractionKey::Use && picker::use_button(host) {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }

    fn render_gui_post(&self, host: &dyn ClientHost, e: &mut mod_api::RenderGuiPostEvent<'_>) {
        picker::hud(host, &mut *e.draw);
    }

    fn screen_render_post(&self, host: &dyn ClientHost, e: &mut mod_api::ScreenRenderPostEvent<'_>) {
        if picker::active(host) {
            picker::render(host, e.draw, e.screen);
        }
    }

    fn screen_mouse_button_pressed_pre(&self, host: &dyn ClientHost, e: &mut mod_api::ScreenMouseButtonPressedPreEvent<'_>) -> Flow {
        if picker::mouse(host, e.screen, e.button) { Flow::Cancel } else { Flow::Continue }
    }

    fn screen_mouse_scrolled_pre(&self, host: &dyn ClientHost, e: &mut mod_api::ScreenMouseScrolledPreEvent<'_>) -> Flow {
        if picker::scroll(host, e.scroll[1]) { Flow::Cancel } else { Flow::Continue }
    }
}
