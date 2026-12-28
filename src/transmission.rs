//! `TransmissionBlock`, `TransmissionBlockEntity`: a split shaft whose far half turns at the speed a redstone signal
//! asks for, whatever drives the other half; a second signal turns it around.

use crate::api::vec_of;
use crate::glamx::IVec3;
use mod_api::{
    BlockEntityPart, BlockEntityTickReply, BlockPart, BlockState, BlockUpdateFlags, Compound, Direction, Registrar, ServerHost, Tag,
};
use physblock::api as pb;
use physblock::api::kinetics::{KineticBlock, Shape, set_client_far_speed, set_far_speed, set_stress_impact};
use physblock::api::{Axis, State};

const ID: &str = "loconautics:transmission";
/// `transmission.suImpact`
const IMPACT: f64 = 8.0;
const POWER: &str = "RedstonePower";
const TURNED: &str = "DirectionActive";

const AXES: [&str; 3] = ["x", "y", "z"];
const SIDES: [IVec3; 6] = [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z];

fn axis_idx(v: IVec3) -> usize {
    if v.x != 0 { 0 } else if v.y != 0 { 1 } else { 2 }
}

fn dir_of(v: IVec3) -> Option<Direction> {
    match (v.x, v.y, v.z) {
        (0, -1, 0) => Some(Direction::Down),
        (0, 1, 0) => Some(Direction::Up),
        (0, 0, -1) => Some(Direction::North),
        (0, 0, 1) => Some(Direction::South),
        (-1, 0, 0) => Some(Direction::West),
        (1, 0, 0) => Some(Direction::East),
        _ => None,
    }
}

/// `getPlusFace`: the side that hears the speed; the one opposite hears the direction.
fn plus_face(axis: usize, plus_side: bool) -> IVec3 {
    let base = if axis == 0 { IVec3::NEG_Z } else { IVec3::NEG_X };
    if plus_side { -base } else { base }
}

fn face_of(state: &str) -> Option<IVec3> {
    let st = State::new(state);
    let axis = AXES.iter().position(|a| Some(*a) == st.get("axis"))?;
    Some(plus_face(axis, st.is("plus_side")))
}

/// `computeTargetRPM`
fn target(power: i32) -> f32 {
    (f64::from(power.clamp(0, 15)) * 256.0 / 15.0).ceil() as f32
}

fn number(nbt: &Compound, key: &str) -> i32 {
    match nbt.get(&key.into()) {
        Some(Tag::Int(v)) => *v,
        Some(Tag::Byte(v)) => i32::from(*v),
        _ => 0,
    }
}

/// The signed speed of the far half.
fn wanted(nbt: &Compound) -> f32 {
    let rpm = target(number(nbt, POWER));
    if number(nbt, TURNED) != 0 { -rpm } else { rpm }
}

fn air(state: Option<String>) -> bool {
    state.is_none_or(|s| matches!(State::new(&s).id(), "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"))
}

pub(super) fn register(r: &mut dyn Registrar) {
    let kind = KineticBlock::new(ID)
        .shape(|s| Shape::split(s.axis().unwrap_or(Axis::Y), 0.0))
        .stress_impact(IMPACT)
        .register(r);
    if let Err(e) = r.block_entity_part(&kind, Transmission) {
        eprintln!("loconautics: transmission not registered: {e:?}");
    }
    pb::wrench::on_use(ID, |host, w| {
        let face = vec_of(w.face);
        let state = w.state.as_str().to_owned();
        let st = State::new(&state);
        let axis = axis_idx(face);
        let next = if st.get("axis") == Some(AXES[axis]) {
            let on = st.is("plus_side");
            st.with("plus_side", if on { "false" } else { "true" })
        } else {
            let cur = AXES.iter().position(|a| Some(*a) == st.get("axis")).unwrap_or(1);
            let turned = 3 - axis - cur;
            let at = IVec3::from_array(w.pos);
            let s1 = st.with("axis", AXES[turned]);
            let mut s = State::new(&s1).with("plus_side", "false");
            for d in SIDES.into_iter().filter(|d| axis_idx(*d) != turned) {
                let near = w.level.block_state(&*host, (at + d).to_array()).and_then(|b| host.block_state_string(b));
                s = State::new(&s).with(crate::fluids::dir_name(d), if air(near) { "false" } else { "true" });
            }
            s
        };
        let Some(id) = host.block_state_id(&next) else { return false };
        w.level.set_block(host, w.pos, id, BlockUpdateFlags::CLIENTS | BlockUpdateFlags::NEIGHBORS).is_ok()
    });
}

struct Transmission;

#[mod_api::horizon_part]
impl BlockPart for Transmission {
    fn state_for_placement(&self, level: &dyn mod_api::LevelHost, e: &mut mod_api::StateForPlacementEvent<'_>) -> Option<Option<BlockState>> {
        let mut text = pb::pillar_placement(level, e)?;
        let axis = AXES.iter().position(|a| Some(*a) == State::new(&text).get("axis"))?;
        let pos = IVec3::new(e.context.pos.x, e.context.pos.y, e.context.pos.z);
        for d in SIDES.into_iter().filter(|d| axis_idx(*d) != axis) {
            let near = level.block_state((pos + d).to_array()).and_then(|b| level.state_string(b));
            text = State::new(&text).with(crate::fluids::dir_name(d), if air(near) { "false" } else { "true" });
        }
        level.block_state_id(&text).map(Some)
    }

    fn update_shape(&self, level: &mut dyn mod_api::LevelTicksHost, e: &mut mod_api::UpdateShapeEvent) -> Option<BlockState> {
        let s = level.state_string(e.state)?;
        let d = vec_of(e.direction);
        if State::new(&s).get("axis") == Some(AXES[axis_idx(d)]) {
            return None;
        }
        let near = level.state_string(e.neighbour);
        level.block_state_id(&State::new(&s).with(crate::fluids::dir_name(d), if air(near) { "false" } else { "true" }))
    }
}

#[mod_api::horizon_part]
impl BlockEntityPart for Transmission {
    fn block_entity_submit(&self, _host: &dyn mod_api::ClientHost, e: &mut mod_api::BlockEntitySubmitEvent<'_>) {
        set_client_far_speed(e.pos, wanted(&e.entity.nbt));
    }

    fn block_entity_tick(&self, host: &mut dyn ServerHost, e: &mut mod_api::BlockEntityTickEvent<'_>) {
        *e.reply = BlockEntityTickReply::Unchanged;
        let dim = host.dimension().to_owned();
        let Some(level) = pb::level_of(&*host, &dim) else { return };
        let pos = IVec3::from_array(e.pos);
        let Some(state) = level.block_state(&*host, e.pos).and_then(|b| host.block_state_string(b)) else { return };
        let Some(plus) = face_of(&state).filter(|_| State::new(&state).id() == ID) else { return };
        let near = [plus, -plus].map(|d| dir_of(-d).and_then(|dir| level.signal(&*host, (pos + d).to_array(), dir)).unwrap_or(0));
        let power = [near[0].clamp(0, 15), i32::from(near[1] > 0)];
        let old = [number(&e.entity.nbt, POWER), number(&e.entity.nbt, TURNED)];
        if power != old {
            e.entity.nbt.insert(POWER.into(), Tag::Int(power[0]));
            e.entity.nbt.insert(TURNED.into(), Tag::Byte(power[1] as i8));
            *e.reply = BlockEntityTickReply::Changed;
            host.block_entity_sync(e.pos);
        }
        set_far_speed(&*host, e.pos, wanted(&e.entity.nbt));
        set_stress_impact(&*host, e.pos, IMPACT);
        let next = State::new(&state).with("powered", if power[0] > 0 { "true" } else { "false" });
        if next != state
            && let Some(id) = host.block_state_id(&next)
        {
            let _ = level.set_block(host, e.pos, id, BlockUpdateFlags::CLIENTS);
        }
    }

    fn block_entity_update_tag(&self, e: &mut mod_api::BlockEntityUpdateTagEvent<'_>) -> Option<Compound> {
        let mut c = Compound::new();
        c.insert(POWER.into(), Tag::Int(number(&e.entity.nbt, POWER)));
        c.insert(TURNED.into(), Tag::Byte(number(&e.entity.nbt, TURNED) as i8));
        Some(c)
    }
}
