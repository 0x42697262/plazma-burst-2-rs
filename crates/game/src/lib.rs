//! Source-ordered physics functions for the archived HTML5 build.
//! The runtime dependencies are `pb2_js_number` for JavaScript numeric operations and
//! `pb2_text` for the canvas's text measurement.
#![no_std]

extern crate alloc;

#[cfg(feature = "physics")]
pub mod airborne_legs;

#[cfg(feature = "physics")]
pub mod alert;

#[cfg(feature = "physics")]
pub mod antigravity;

#[cfg(feature = "physics")]
pub mod appearance;

#[cfg(feature = "physics")]
pub mod arm_pose;

#[cfg(feature = "physics")]
pub mod atom;

#[cfg(feature = "physics")]
pub mod atom_hash;

#[cfg(feature = "physics")]
pub mod atom_life;

#[cfg(feature = "physics")]
pub mod badge;

#[cfg(feature = "physics")]
pub mod barrel;

#[cfg(feature = "physics")]
pub mod barrel_loop;

pub mod barrel_slots;

#[cfg(feature = "physics")]
pub mod bone;

#[cfg(feature = "physics")]
pub mod bot_control;

#[cfg(feature = "physics")]
pub mod bullet_logic;

#[cfg(feature = "physics")]
pub mod camera;

#[cfg(feature = "physics")]
pub mod campaign;

#[cfg(feature = "physics")]
pub mod censor;

#[cfg(feature = "physics")]
pub mod character_redraw;

#[cfg(feature = "physics")]
pub mod character_scale;

#[cfg(feature = "physics")]
pub mod chat;

#[cfg(feature = "physics")]
pub mod chat_input;

#[cfg(feature = "physics")]
pub mod chat_message;

#[cfg(feature = "physics")]
pub mod constraint;

#[cfg(feature = "physics")]
pub mod contact;

#[cfg(feature = "physics")]
pub mod corpse;

#[cfg(feature = "physics")]
pub mod crosshair;

#[cfg(feature = "physics")]
pub mod custom_song;

#[cfg(feature = "physics")]
pub mod death;

#[cfg(feature = "physics")]
pub mod decor_listeners;

#[cfg(feature = "physics")]
pub mod door_logic;

#[cfg(feature = "physics")]
pub mod double_elements;

#[cfg(feature = "physics")]
pub mod dying_pose;

#[cfg(feature = "physics")]
pub mod effect;

#[cfg(feature = "physics")]
pub mod effects_logic;

#[cfg(feature = "physics")]
pub mod esc_menu;

#[cfg(feature = "physics")]
pub mod experience;

#[cfg(feature = "physics")]
pub mod explosion;

#[cfg(feature = "physics")]
pub mod fire;

#[cfg(feature = "physics")]
pub mod firing_sound;

#[cfg(feature = "physics")]
pub mod flakes;

#[cfg(feature = "physics")]
pub mod flare;

#[cfg(feature = "physics")]
pub mod flow;

#[cfg(feature = "physics")]
pub mod fps;

#[cfg(feature = "physics")]
pub mod frag_report;

#[cfg(feature = "physics")]
pub mod frame;

#[cfg(feature = "physics")]
pub mod frame_close;

#[cfg(feature = "physics")]
pub mod frame_end;

#[cfg(feature = "physics")]
pub mod frame_tail;

#[cfg(feature = "physics")]
pub mod gravitator_sound;

#[cfg(feature = "physics")]
pub mod gun_drop;

#[cfg(feature = "physics")]
pub mod gun_frame;

#[cfg(feature = "physics")]
mod gun_frame_script;

#[cfg(feature = "physics")]
pub mod gun_loop;

pub mod gun_name;

#[cfg(feature = "physics")]
pub mod gun_pickup;

#[cfg(feature = "physics")]
pub mod gun_script;

#[cfg(feature = "physics")]
pub mod heal;

#[cfg(feature = "physics")]
pub mod health_effects;

#[cfg(feature = "physics")]
pub mod held_grenade;

#[cfg(feature = "physics")]
pub mod hint;

#[cfg(feature = "physics")]
pub mod hit_sound;

#[cfg(feature = "physics")]
pub mod hud;

#[cfg(feature = "physics")]
pub mod hud_buttons;

#[cfg(feature = "physics")]
pub mod hurt;

#[cfg(feature = "physics")]
pub mod hurt_feedback;

#[cfg(feature = "physics")]
pub mod integration;

#[cfg(feature = "physics")]
pub mod interpolation;

#[cfg(feature = "physics")]
pub mod key_handlers;

pub mod key_start;

pub mod keyboard;

#[cfg(feature = "physics")]
pub mod kinetic;

#[cfg(feature = "physics")]
pub mod lag_display;

#[cfg(feature = "physics")]
pub mod last_shot_by_gun;

#[cfg(feature = "physics")]
pub mod level_variables;

#[cfg(feature = "physics")]
pub mod limb_bone;

#[cfg(feature = "physics")]
pub mod limb_break;

#[cfg(feature = "physics")]
pub mod limb_pose;

#[cfg(feature = "physics")]
pub mod line_trace;

#[cfg(feature = "physics")]
pub mod local_time;

#[cfg(feature = "physics")]
pub mod main_timeline;

#[cfg(feature = "physics")]
pub mod map_load;

#[cfg(feature = "physics")]
pub mod map_xml;

#[cfg(feature = "physics")]
pub mod motion;

#[cfg(feature = "physics")]
pub mod multiplayer;

#[cfg(feature = "physics")]
pub mod next_map;

pub mod number_array;

pub mod number_text;

pub mod original_names;

#[cfg(feature = "physics")]
pub mod page;

#[cfg(feature = "physics")]
pub mod part_clip;

#[cfg(feature = "physics")]
pub mod part_models;

#[cfg(feature = "physics")]
pub mod phys_hit;

#[cfg(feature = "physics")]
pub mod physics;

#[cfg(feature = "physics")]
pub mod placeholder_player;

#[cfg(feature = "physics")]
pub mod player_logic;

#[cfg(feature = "physics")]
pub mod player_push;

#[cfg(feature = "physics")]
pub mod positioned_sound;

#[cfg(feature = "physics")]
pub mod projectile;

#[cfg(feature = "physics")]
pub mod quick_save;

#[cfg(feature = "physics")]
pub mod reconnect;

#[cfg(feature = "physics")]
pub mod region;

#[cfg(feature = "physics")]
pub mod respawn;

pub mod round;

#[cfg(feature = "physics")]
pub mod screen_edges;

#[cfg(feature = "physics")]
pub mod screenshot;

pub mod script_text;

pub mod script_value;

#[cfg(feature = "physics")]
pub mod shot;

pub mod site;

#[cfg(feature = "physics")]
pub mod sound_library;

#[cfg(feature = "physics")]
pub mod spatial;

#[cfg(feature = "physics")]
pub mod spawn;

#[cfg(feature = "physics")]
pub mod sprite_sheet;

#[cfg(feature = "physics")]
pub mod stability;

#[cfg(feature = "physics")]
pub mod standing;

#[cfg(feature = "physics")]
pub mod stride;

#[cfg(feature = "physics")]
pub mod surroundings;

#[cfg(feature = "physics")]
pub mod swim;

#[cfg(feature = "physics")]
pub mod thrown;

#[cfg(feature = "physics")]
pub mod timeouts;

#[cfg(feature = "physics")]
pub mod timer_loop;

#[cfg(feature = "physics")]
pub mod tooltip;

#[cfg(feature = "physics")]
pub mod torso;

#[cfg(feature = "physics")]
pub mod trace;

#[cfg(feature = "physics")]
pub mod trace_no_doors;

#[cfg(feature = "physics")]
pub mod trigger;

#[cfg(feature = "physics")]
pub mod var_change_cache;

#[cfg(feature = "physics")]
pub mod vehicle;

#[cfg(feature = "physics")]
pub mod vehicle_kinds;

#[cfg(feature = "physics")]
pub mod walk;

#[cfg(feature = "physics")]
pub mod water;

#[cfg(feature = "physics")]
pub mod wave_damage;

#[cfg(feature = "physics")]
pub mod weapon;

#[cfg(feature = "physics")]
pub mod weapon_bar;
