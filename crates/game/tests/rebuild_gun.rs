//! Hand-built checks of the gun constructor's rebuild branch
//! (`make_gun_by_class(model, guns[i], true)`), which only trigger
//! actions call, so no captured map load reaches it. Each expected
//! value is the original's arithmetic written out.
#![cfg(feature = "physics")]
#![expect(
    clippy::indexing_slicing,
    clippy::float_cmp,
    clippy::expect_used,
    reason = "Hand-built worlds of fixed size, compared exactly as the original computes"
)]

use pb2_game::atom::World;
use pb2_game::contact::{Event, Player, State};
use pb2_game::integration::{Gun, PlainObject};
use pb2_game::level_variables::VariableValue;
use pb2_game::map_load::LoadError;
use pb2_game::map_load::events::MapEvent;
use pb2_game::map_load::gun::{GunRecord, Rebuilt, rebuild_gun_by_class};
use pb2_game::map_load::level::{ClipRef, Level};
use pb2_game::region::UseTarget;
use pb2_game::script_value::ScriptValue;
use pb2_game::site::Site;

/// A pistol made by the constructor at `guns[0]`, on atoms 0 and 1 and
/// constraint 0, turned and flipped, with its multipliers set.
fn scene() -> (State, World, Level) {
    let mut world = World::default();
    let mut pistol = Gun {
        model: String::from("gun_pistol"),
        wep: 1.0,
        idd: 0.0,
        picken_by: -1.0,
        io: true,
        b_p1: Some(0.0),
        b_p2: Some(1.0),
        position_horizontal: 100.0,
        position_vertical: 50.0,
        rotation: pb2_game::integration::GunRotation(
            pb2_game::level_variables::VariableValue::Number(30.0),
        ),
        command: ScriptValue::Number(1.0),
        onshot: UseTarget::Index(-1.0),
        speed_multiplier: 1.5,
        recoil_multiplier: 1.0,
        knockback_multiplier: pb2_game::level_variables::VariableValue::Number(1.0),
        projectile_scale: 2.0,
        total_frames: 9.0,
        current_frame: 2.0,
        len1: 0.0,
        len2: 15.0,
        ..Gun::default()
    };
    pistol.clip.upg = ScriptValue::Number(2.0);
    pistol.clip.ch_ch1 = 0.0;
    pistol.clip.scale_x = VariableValue::Number(1.0);
    pistol.clip.scale_y = VariableValue::Number(-1.0);
    pistol.clip.owner_slot = -1.0;
    world.guns = vec![pistol];
    world.atoms.arad = vec![5.0, 4.0];
    world.chains.ch_p = vec![0.0];
    world.chains.ch_c = vec![1.0];
    world.chains.chdef = vec![15.0];
    world.chains.chdamp = vec![1.0];
    world.chains.chtypa = vec![0.0];
    world.chains.chio = vec![ScriptValue::Boolean(true)];
    let level = Level {
        guns: vec![GunRecord {
            class: "gun_pistol",
            startx: 90.0,
            starty: 40.0,
            size1: 5.0,
            size2: 4.0,
            ..GunRecord::default()
        }],
        ..Level::default()
    };
    let state = State {
        gunstotal: 1.0,
        mp_myid: 5.0,
        ..State::default()
    };
    (state, world, level)
}

/// A rifle replaces the pistol in place: same index, atoms resized to
/// the rifle's sizes 7 and 6, the constraint rejoined at |0−25|, the
/// pistol's placement and `params` properties kept, no new gun
/// counted, and the pistol's clip removed last.
#[test]
fn a_rifle_takes_the_place_of_a_pistol() {
    let (mut state, mut world, mut level) = scene();
    let mut events = Vec::new();
    let made = rebuild_gun_by_class(
        &mut state,
        &mut world,
        &mut level,
        Some("gun_rifle"),
        Some(0),
        &mut events,
    );
    assert_eq!(made, Ok(Rebuilt::Gun(0)));
    assert_eq!(state.gunstotal, 1.0);
    assert_eq!(world.guns.len(), 1);
    let rifle = &world.guns[0];
    assert_eq!(rifle.model, "gun_rifle");
    assert_eq!(rifle.idd, 0.0);
    assert_eq!(rifle.picken_by, -1.0);
    assert_eq!((rifle.b_p1, rifle.b_p2), (Some(0.0), Some(1.0)));
    assert_eq!(world.atoms.arad, vec![7.0, 6.0]);
    assert_eq!(rifle.clip.ch_ch1, 0.0);
    assert_eq!(world.chains.chdef[0], 25.0);
    assert_eq!(world.chains.chdamp[0], 1.0);
    assert_eq!(world.chains.chio[0], ScriptValue::Boolean(true));
    assert_eq!(
        (rifle.position_horizontal, rifle.position_vertical),
        (100.0, 50.0)
    );
    assert_eq!(
        rifle.rotation,
        pb2_game::integration::GunRotation(pb2_game::level_variables::VariableValue::Number(30.0))
    );
    assert_eq!(
        (&rifle.clip.scale_x, &rifle.clip.scale_y),
        (&VariableValue::Number(1.0), &VariableValue::Number(-1.0))
    );
    assert_eq!(rifle.clip.upg, ScriptValue::Number(2.0));
    assert_eq!(rifle.command, ScriptValue::Number(1.0));
    assert_eq!(rifle.speed_multiplier, 1.5);
    assert_eq!(rifle.projectile_scale, 2.0);
    assert_eq!(rifle.stat_power, 0.7 * 0.9);
    assert_eq!(rifle.stat_averange_add, 0.15 * 0.8);
    assert_eq!((rifle.total_frames, rifle.current_frame), (5.0, 2.0));
    assert_eq!((level.guns[0].startx, level.guns[0].starty), (90.0, 40.0));
    assert_eq!(level.guns[0].class, "gun_rifle");
    assert_eq!(events.first(), Some(&MapEvent::ClipMade(ClipRef::Gun(0))));
    assert_eq!(
        events.last(),
        Some(&MapEvent::Simulation(Event::RemoveGunClip(0.0)))
    );
}

/// The pistol's holder lets it go (its slot 1 freed, its hands emptied)
/// and then holds the rifle in the rifle's slot 2.
#[test]
fn the_holder_moves_to_the_new_clip() {
    let (mut state, mut world, mut level) = scene();
    world.guns[0].picken_by = 0.0;
    world.guns[0].clip.owner = Some(0);
    world.guns[0].clip.owner_slot = 1.0;
    let mut holder = Player {
        idd: 0.0,
        hea: 100.0,
        curwea: 0.0,
        b_toe: Some(0.0),
        b_body: Some(0.0),
        b_arm1: Some(0.0),
        b_arm2: Some(0.0),
        b_leg1: Some(0.0),
        b_leg2: Some(0.0),
        b_head_start: Some(0.0),
        b_head_end: Some(0.0),
        b_brk1: Some(0.0),
        b_brk2: Some(0.0),
        ..Player::default()
    };
    holder.weapon_slots[1] = Some(0.0);
    world.mens = vec![holder];
    let mut events = Vec::new();
    let made = rebuild_gun_by_class(
        &mut state,
        &mut world,
        &mut level,
        Some("gun_rifle"),
        Some(0),
        &mut events,
    );
    assert_eq!(made, Ok(Rebuilt::Gun(0)));
    let holder = &world.mens[0];
    assert_eq!(holder.weapon_slots[1], None);
    assert_eq!(holder.weapon_slots[2], Some(0.0));
    assert_eq!(holder.curwea, -1.0);
    assert_eq!(holder.wep_pause, 1.0);
    let rifle = &world.guns[0];
    assert_eq!(rifle.picken_by, 0.0);
    assert_eq!(rifle.clip.owner, Some(0));
    assert_eq!(rifle.clip.owner_slot, 2.0);
}

/// A model no class test matches returns `null` and leaves the gun.
#[test]
fn an_unknown_model_leaves_the_gun() {
    let (mut state, mut world, mut level) = scene();
    let before = world.clone();
    let mut events = Vec::new();
    let made = rebuild_gun_by_class(
        &mut state,
        &mut world,
        &mut level,
        Some("gun_none"),
        Some(0),
        &mut events,
    );
    assert_eq!(made, Ok(Rebuilt::Nothing));
    assert_eq!(world, before);
    assert!(events.is_empty());
}

/// A missing gun: the class test still makes and counts the grenade
/// pickup, then reading `params.onshot` of `undefined` throws.
#[test]
fn a_missing_gun_throws_after_counting() {
    let (mut state, mut world, mut level) = scene();
    let mut events = Vec::new();
    let made = rebuild_gun_by_class(
        &mut state,
        &mut world,
        &mut level,
        Some("item_grenade"),
        Some(3),
        &mut events,
    );
    assert_eq!(made, Err(LoadError::Thrown(Site::RebuildGunByClass1)));
    assert_eq!(level.mxnds1, 1.0);
    assert_eq!(events, vec![MapEvent::ClipMade(ClipRef::UnlistedGun)]);
    assert_eq!(world.guns[0].model, "gun_pistol");
}

/// A gun index below 0 names no element either: the clip is made and
/// counted, off every list, then the read of `params` throws.
#[test]
fn a_negative_index_throws_after_counting() {
    let (mut state, mut world, mut level) = scene();
    let mut events = Vec::new();
    let made = rebuild_gun_by_class(
        &mut state,
        &mut world,
        &mut level,
        Some("item_grenade"),
        None,
        &mut events,
    );
    assert_eq!(made, Err(LoadError::Thrown(Site::RebuildGunByClass1)));
    assert_eq!(level.mxnds1, 1.0);
    assert_eq!(events, vec![MapEvent::ClipMade(ClipRef::UnlistedGun)]);
}

/// The plain object a thrown grenade leaves stays in its element and
/// gets `picken_by` -1; the pistol made from it goes to `guns.undefined`
/// with the object's `upg` (2: the pistol's power 1.3 times 0.9), its
/// numbers from `params` `undefined`, and writes its radii (`size1` 5,
/// then `size2` 4) and the constraint arrays (rest |0-15|, stiffness 1)
/// at `undefined`.
#[test]
fn a_plain_object_gives_its_clip_to_undefined() {
    let (mut state, mut world, mut level) = scene();
    world.guns[0] = Gun {
        plain_object: Some(PlainObject {
            upg: Some(2.0),
            ..PlainObject::default()
        }),
        ..Gun::default()
    };
    let mut events = Vec::new();
    let made = rebuild_gun_by_class(
        &mut state,
        &mut world,
        &mut level,
        Some("gun_pistol"),
        Some(0),
        &mut events,
    );
    assert_eq!(made, Ok(Rebuilt::AtUndefined));
    assert_eq!(events, vec![MapEvent::ClipMade(ClipRef::UnlistedGun)]);
    assert_eq!(
        world.guns[0].plain_object,
        Some(PlainObject {
            upg: Some(2.0),
            picken_by: Some(-1.0),
            ..PlainObject::default()
        })
    );
    assert_eq!(world.atoms.arad, vec![5.0, 4.0]);
    assert_eq!(world.atoms.arad_at_undefined, Some(4.0));
    let chain = world.chains.at_undefined.expect("constraint at undefined");
    assert_eq!((chain.ch_p, chain.ch_c), (None, None));
    assert_eq!((chain.chdef, chain.chdamp, chain.chtypa), (15.0, 1.0, 0.0));
    let clip = world
        .gun_at_undefined
        .as_deref()
        .expect("clip at undefined");
    let undefined = pb2_game::script_value::UNDEFINED_NUMBER.to_bits();
    for value in [
        clip.idd,
        clip.picken_by,
        clip.position_horizontal,
        clip.position_vertical,
        clip.clip.ch_ch1,
    ] {
        assert_eq!(value.to_bits(), undefined);
    }
    assert_eq!(
        clip.rotation,
        pb2_game::integration::GunRotation(pb2_game::level_variables::VariableValue::Undefined)
    );
    assert_eq!((clip.b_p1, clip.b_p2), (None, None));
    assert_eq!(clip.clip.scale_x, VariableValue::Undefined);
    assert_eq!(clip.command, ScriptValue::Undefined);
    assert_eq!(clip.clip.upg, ScriptValue::Number(2.0));
    assert_eq!(clip.stat_power, 1.3 * 0.9);
    assert_eq!(clip.current_frame, 2.0);
    assert!(clip.io);
    let record = level.gun_record_at_undefined.as_ref().expect("record");
    assert_eq!((record.size1, record.size2), (5.0, 4.0));
    assert_eq!(record.startx.to_bits(), undefined);
}

/// A second rebuild of the same object reads its `picken_by`, -1 now,
/// and replaces the clip at `undefined`; with no `upg` on the object the
/// clip's compares equal to no upgrade (the pistol's power stays 1.3).
#[test]
fn a_second_rebuild_replaces_the_clip_at_undefined() {
    let (mut state, mut world, mut level) = scene();
    world.guns[0] = Gun {
        plain_object: Some(PlainObject::default()),
        ..Gun::default()
    };
    let mut events = Vec::new();
    for model in ["gun_rifle", "gun_pistol"] {
        let made = rebuild_gun_by_class(
            &mut state,
            &mut world,
            &mut level,
            Some(model),
            Some(0),
            &mut events,
        );
        assert_eq!(made, Ok(Rebuilt::AtUndefined));
    }
    let clip = world
        .gun_at_undefined
        .as_deref()
        .expect("clip at undefined");
    assert_eq!(clip.model, "gun_pistol");
    assert_eq!(clip.picken_by, -1.0);
    assert_eq!(clip.stat_power, 1.3);
    assert_eq!(
        world.guns[0]
            .plain_object
            .as_ref()
            .and_then(|plain| plain.picken_by),
        Some(-1.0)
    );
}

/// Where the global `mc` held the replaced gun, it still holds that
/// object, now in no list: the pistol, let go of (`picken_by` -1).
/// Where it held another clip, it is left alone. A model that is
/// not a string makes nothing.
#[test]
fn mc_keeps_the_replaced_gun() {
    let (mut state, mut world, mut level) = scene();
    state.mc = ClipRef::Gun(0);
    let made = rebuild_gun_by_class(
        &mut state,
        &mut world,
        &mut level,
        Some("gun_rifle"),
        Some(0),
        &mut Vec::new(),
    );
    assert_eq!(made, Ok(Rebuilt::Gun(0)));
    assert_eq!(state.mc, ClipRef::FormerGun);
    let former = state.former_gun.as_deref().map(|gun| gun.model.clone());
    assert_eq!(former.as_deref(), Some("gun_pistol"));
    assert_eq!(world.guns[0].model, "gun_rifle");
    assert_eq!(world.guns[0].clip.atom_rotation, None);

    let (mut state, mut world, mut level) = scene();
    state.mc = ClipRef::Character(0);
    let made = rebuild_gun_by_class(
        &mut state,
        &mut world,
        &mut level,
        Some("gun_rifle"),
        Some(0),
        &mut Vec::new(),
    );
    assert_eq!(made, Ok(Rebuilt::Gun(0)));
    assert_eq!(state.mc, ClipRef::Character(0));
    assert!(state.former_gun.is_none());
    let made = rebuild_gun_by_class(
        &mut state,
        &mut world,
        &mut level,
        None,
        Some(0),
        &mut Vec::new(),
    );
    assert_eq!(made, Ok(Rebuilt::Nothing));
}
