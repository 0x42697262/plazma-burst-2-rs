//! Actions on what the display shows: the sky's tint, a decoration's mask,
//! a gun's color filter, the HUD's and the cursor's opacity, the ambient
//! sounds; and the actions that call what the display lacks and throw.
use crate::contact::Event;
use crate::level_variables::{VariableValue, replace_with_variables};
use crate::site::Site;
use crate::trigger::events::TriggerEvent;
use crate::trigger::filters::{ColorFilter, FilterMatrix, IDENTITY_MATRIX};
use crate::trigger::target::{Side, TargetValue, read, write};
use crate::trigger::variables::{name_of, variable, variable_of};
use crate::trigger::{Action, Game, Stop};
use alloc::string::String;
use alloc::vec::Vec;
use pb2_js_number::js_floor;

/// The multiplier a `ColorTransform` takes for a part it is given as
/// `undefined`, its parameter's default.
const DEFAULT_MULTIPLIER: f64 = 1.0;

/// Which multiplier of the sky's tint cases 195 to 197 set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SkyChannel {
    /// Case 195: red.
    Red,
    /// Case 196: green.
    Green,
    /// Case 197: blue.
    Blue,
}

/// A part of `new ColorTransform(r,g,b)`: `undefined` takes the default.
fn multiplier(value: VariableValue) -> VariableValue {
    match value {
        VariableValue::Undefined => VariableValue::Number(DEFAULT_MULTIPLIER),
        VariableValue::Number(_)
        | VariableValue::Text(_)
        | VariableValue::Array(_)
        | VariableValue::Object(_)
        | VariableValue::Inherited(_) => value,
    }
}

/// Cases 195 to 197: the sky takes `new ColorTransform(...)` with variable
/// A (the runner's `var` local `r`, A read from the trigger again) for one
/// channel and the sky's transform's `greenMultiplier`, `redMultiplier` or
/// `blueMultiplier` for the others, which the page's `ColorTransform` does
/// not have: `undefined`, so they take the default 1, as does `r` where it
/// is `undefined`. The test of the sky's transform for `null` never holds,
/// as the sky's transform always holds one. Display only.
pub(crate) fn tint_sky(game: &mut Game, action: Action, channel: SkyChannel) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, Site::TintSky)?;
    let name = name_of(&first, Site::TintSky)?;
    let tint = multiplier(variable(game, &name, Site::TintSky)?);
    let other = || VariableValue::Number(DEFAULT_MULTIPLIER);
    let multipliers = match channel {
        SkyChannel::Red => [tint, other(), other()],
        SkyChannel::Green => [other(), tint, other()],
        SkyChannel::Blue => [other(), other(), tint],
    };
    game.events
        .push(Event::Trigger(TriggerEvent::SkyMultipliers(multipliers)));
    Ok(())
}

/// Case 293: decoration `parse_integer(A)` (the case's `let` local `mcc`)
/// takes decoration `parse_integer(B)` as its mask, `undefined` where
/// there is none; display only. Neither target is written back; a
/// decoration A that does not exist throws.
pub(crate) fn mask_decor(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, Site::MaskDecor)?.parse_integer();
    let masked = first
        .slot()
        .filter(|at| game.level.decors.get(*at).is_some())
        .ok_or(Stop::Thrown(Site::MaskDecor))?;
    let second = read(game.level, action, Side::Second, Site::MaskDecor)?.parse_integer();
    let mask = second
        .slot()
        .filter(|at| game.level.decors.get(*at).is_some());
    game.events
        .push(Event::Trigger(TriggerEvent::DecorMask(masked, mask)));
    Ok(())
}

/// The length of a text that case 378 reads as a color, `#rrggbb`.
const COLOR_LENGTH: usize = 7;

/// The color's `#`, which case 378 turns into `0x`.
const HASH: &str = "#";

/// What `#` becomes.
const HEX_PREFIX: &str = "0x";

/// The masks and shifts of a color's red, green and blue.
const CHANNELS: [(i32, i32); 3] = [(0x00FF_0000, 16), (0x0000_FF00, 8), (0x0000_00FF, 0)];

/// The rows of case 378's matrix around the channels: red, green and blue
/// each add their channel to their row; the alpha row is the identity's.
const ROW_SCALES: [[f64; 4]; 4] = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// Case 378: B, with the level's variables written in (the runner's local
/// `target_b` becomes that text), of seven code units is read as a color:
/// `parse_integer` of it with `#` turned into `0x` (the decimal
/// `parseInt` reads `0x…` as 0) into the runner's `var` local
/// `color_value`, its red, green and blue into the locals `red`, `green`
/// and `blue`; `color_filter` becomes a new `ColorMatrixFilter` whose
/// matrix is the global `matrix`, made anew with the channels as offsets,
/// and gun `to_int(A)`'s clip takes it as its only filter
/// ([`TriggerEvent::GunColorFilter`]). Another length does nothing. A gun
/// that does not exist throws after the filter is made.
pub(crate) fn tint_gun(game: &mut Game, targets: &(TargetValue, TargetValue)) -> Result<(), Stop> {
    let (first, second) = targets;
    let raw = second.to_text().ok_or(Stop::Untranslated(Site::TintGun1))?;
    let text = replace_with_variables(&game.state.level_variables, &raw);
    if text.encode_utf16().count() != COLOR_LENGTH {
        return Ok(());
    }
    let joined = text.split(HASH).collect::<Vec<_>>().join(HEX_PREFIX);
    let color_value = TargetValue::Text(joined).parse_integer().to_number();
    let whole = pb2_js_number::to_int32(color_value);
    let [red, green, blue] = CHANNELS.map(|(mask, shift)| f64::from((whole & mask) >> shift));
    let mut matrix = Vec::new();
    for (row, offset) in ROW_SCALES.iter().zip([red, green, blue, 0.0]) {
        matrix.extend_from_slice(row);
        matrix.push(offset);
    }
    game.state.color_filter = Some(ColorFilter {
        matrix: FilterMatrix::Numbers(Vec::from(IDENTITY_MATRIX)),
    });
    game.state.matrix.clone_from(&matrix);
    if let Some(filter) = game.state.color_filter.as_mut() {
        filter.matrix = FilterMatrix::Numbers(matrix);
    }
    let index = js_floor(first.to_number());
    crate::atom::slot(index)
        .and_then(|at| game.world.guns.get(at))
        .ok_or(Stop::Thrown(Site::TintGun2))?;
    game.events
        .push(Event::Trigger(TriggerEvent::GunColorFilter(index)));
    Ok(())
}

/// Case 409: a new `ColorTransform` (the runner's `var` local
/// `color_transform`) takes a `color` from B's `substr(1)` with the
/// level's variables written in: B that is no text has no `substr`, and
/// the page's `ColorTransform` throws in its `color` setter, so the case
/// always throws before the water clip is reached.
pub(crate) fn tint_water() -> Result<(), Stop> {
    Err(Stop::Thrown(Site::TintWater))
}

/// Case 420: the sprite `trigger_sprites[replace_with_variables(B)]`'s
/// `graphics` has no method of the name the case calls, so the call throws
/// after its argument, the sprite of A; a sprite B that does not exist
/// (or a name the object inherits, whose value has no `graphics`) throws at
/// its `graphics`. Either way the case throws; the keys, with the level's
/// variables written in, change nothing.
pub(crate) fn call_missing_mask(targets: &(TargetValue, TargetValue)) -> Result<(), Stop> {
    let (first, second) = targets;
    for target in [second, first] {
        target
            .to_text()
            .ok_or(Stop::Untranslated(Site::CallMissingMask))?;
    }
    Err(Stop::Thrown(Site::CallMissingMask))
}

/// Case 423: the decoration `to_int(A)`'s `model` is read for its first
/// character, but no script gives a decoration a `model`: it is
/// `undefined`, whose `charAt` throws, as a decoration that does not exist
/// throws at its `model`.
pub(crate) fn fill_from_decor_image() -> Result<(), Stop> {
    Err(Stop::Thrown(Site::FillFromDecorImage))
}

/// The text case 483 compares A with.
const FALSE_TEXT: &str = "false";

/// The library's ids of the base ambience and the wind.
const AMBIENCE_SOUNDS: (&str, &str) = ("am_base", "am_wind");

/// Case 483: `trigger_flag` becomes whether A loosely equals `"false"`;
/// then, in a `try` whose `catch` does nothing, the ambient sounds start
/// again (`am_base` and `am_wind` play on their transforms, a new channel
/// each, and each transform's `volume` becomes 0) where it holds, or both
/// channels stop where it does not. A channel `play` does not give (the
/// page's sound off) makes the `try` throw where its transform is read.
pub(crate) fn switch_ambience(game: &mut Game, targets: &(TargetValue, TargetValue)) {
    use crate::gravitator_sound::{LoopSound, LoopSoundAction};
    let flag = targets.0.loosely_equals_text(FALSE_TEXT);
    game.level.trigger_flag = flag;
    if flag {
        for sound in [LoopSound::AmbientBase, LoopSound::AmbientWind] {
            let transform = match sound {
                LoopSound::AmbientBase => game.state.sound_mix.am_base_transform,
                LoopSound::AmbientWind
                | LoopSound::Gravitator
                | LoopSound::Music
                | LoopSound::MainSong => game.state.sound_mix.am_wind_transform,
            };
            game.events
                .push(Event::LoopSound(sound, LoopSoundAction::Play(transform)));
            let name = match sound {
                LoopSound::AmbientBase => AMBIENCE_SOUNDS.0,
                LoopSound::AmbientWind
                | LoopSound::Gravitator
                | LoopSound::Music
                | LoopSound::MainSong => AMBIENCE_SOUNDS.1,
            };
            if !game.state.sound_library.plays(name) {
                return;
            }
            let mix = &mut game.state.sound_mix;
            let silenced = match sound {
                LoopSound::AmbientBase => &mut mix.am_base_transform,
                LoopSound::AmbientWind
                | LoopSound::Gravitator
                | LoopSound::Music
                | LoopSound::MainSong => &mut mix.am_wind_transform,
            };
            silenced.volume = 0.0;
            let silenced = *silenced;
            game.events
                .push(Event::LoopSound(sound, LoopSoundAction::Mix(silenced)));
        }
    } else {
        for sound in [LoopSound::AmbientBase, LoopSound::AmbientWind] {
            game.events
                .push(Event::LoopSound(sound, LoopSoundAction::Stop));
        }
    }
}

/// `set_hud_alpha(v)`: the HUD's boxes, bars, buttons and crosshair layer
/// fade to `v`; display only.
fn set_hud_alpha(game: &mut Game, alpha: f64) {
    game.events
        .push(Event::Trigger(TriggerEvent::HudAlpha(alpha)));
}

/// Case 329: A and B become `parseFloat` of the variables they name,
/// written back into the trigger; the HUD fades to A and, unless the menu
/// panel shows, the cursor to B (its `alpha` setter).
pub(crate) fn fade_hud(game: &mut Game, action: Action) -> Result<(), Stop> {
    for (side, line) in [
        (Side::First, Site::FadeHud1),
        (Side::Second, Site::FadeHud2),
    ] {
        let target = read(game.level, action, side, line)?;
        let name = name_of(&target, line)?;
        let value = variable(game, &name, line)?.parse_float(&game.state.level_variables.arrays);
        write(game.level, action, side, TargetValue::Number(value), line)?;
    }
    let alpha = read(game.level, action, Side::First, Site::FadeHud3)?.to_number();
    set_hud_alpha(game, alpha);
    if !game.state.frame_close.menu_shown {
        let cursor = read(game.level, action, Side::Second, Site::FadeHud3)?.to_number();
        crate::crosshair::set_cursor_alpha(&mut game.state.crosshair, cursor);
    }
    Ok(())
}

/// Case 330: the HUD fades to `parseFloat` of variable A and, unless the
/// menu panel shows, the cursor to `parseFloat` of variable B; A and B are
/// read from the trigger again and not written back.
pub(crate) fn fade_hud_by_variables(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, Site::FadeHudByVariables)?;
    let alpha = variable_of(game, &first, Site::FadeHudByVariables)?
        .parse_float(&game.state.level_variables.arrays);
    set_hud_alpha(game, alpha);
    if !game.state.frame_close.menu_shown {
        let second = read(game.level, action, Side::Second, Site::FadeHudByVariables)?;
        let cursor = variable_of(game, &second, Site::FadeHudByVariables)?
            .parse_float(&game.state.level_variables.arrays);
        crate::crosshair::set_cursor_alpha(&mut game.state.crosshair, cursor);
    }
    Ok(())
}

/// The answer to case 169's request, which the page's loader gives after
/// the call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MapUrlAnswer {
    /// `Event.COMPLETE`: the page's data.
    Data(String),
    /// `SecurityErrorEvent.SECURITY_ERROR`.
    SecurityError,
    /// `IOErrorEvent.IO_ERROR`.
    InputError,
}

/// What variable B holds after a security error, `"error 1"`.
const SECURITY_ERROR: &str = "error 1";

/// What variable B holds after an input error, `"error 3"`.
const INPUT_ERROR: &str = "error 3";

/// The listeners of case 169's loader: the variable the request named
/// takes the page's data or the error's text, each by a store of its own.
pub fn answer_map_url_request(
    state: &mut crate::contact::State,
    variable: String,
    answer: MapUrlAnswer,
) {
    let (site, value) = match answer {
        MapUrlAnswer::Data(data) => (Site::AnswerMapUrlRequest1, data),
        MapUrlAnswer::SecurityError => (Site::AnswerMapUrlRequest2, String::from(SECURITY_ERROR)),
        MapUrlAnswer::InputError => (Site::AnswerMapUrlRequest3, String::from(INPUT_ERROR)),
    };
    crate::level_variables::write_variable(state, site, variable, VariableValue::Text(value));
}

/// The text a request's variable holds while it loads, `"loading..."`.
const LOADING: &str = "loading...";

/// What variable B holds when a spectator asks, `"error 5"`.
const SPECTATOR_ERROR: &str = "error 5";

/// Case 169: outside spectating, a loader (`make_loader`) posts the URL
/// variable A holds, the map's id, the login, the password and whether a
/// guest asks to the map URL request page; variable B (the case's `var`
/// local, B read from the trigger) holds `"loading..."` until the answer
/// ([`TriggerEvent::MapUrlRequest`]): the page's data, or `"error 1"` or
/// `"error 3"` for a security or input error. `load` of the loader does
/// not throw, so the `catch` that stores `"error 4"` never runs. A
/// spectator's variable B holds `"error 5"`.
#[expect(clippy::if_not_else, reason = "Keep the original branch order")]
pub(crate) fn request_map_url(game: &mut Game, action: Action) -> Result<(), Stop> {
    let second = read(game.level, action, Side::Second, Site::RequestMapUrl1)?;
    let key = name_of(&second, Site::RequestMapUrl1)?;
    if !game.state.mp_spectator {
        crate::level_variables::write_variable(
            game.state,
            Site::RequestMapUrl2,
            key.clone(),
            VariableValue::Text(String::from(LOADING)),
        );
        let first = read(game.level, action, Side::First, Site::RequestMapUrl3)?;
        let name = name_of(&first, Site::RequestMapUrl3)?;
        let url = variable(game, &name, Site::RequestMapUrl3)?;
        let as_guest = game.state.mp_mode && game.state.guest_access;
        game.events
            .push(Event::Trigger(TriggerEvent::MapUrlRequest {
                variable: key,
                url,
                map_id: game.state.mp_map_name.clone(),
                login: game.state.def_login.clone(),
                as_guest,
            }));
    } else {
        crate::level_variables::write_variable(
            game.state,
            Site::RequestMapUrl4,
            key,
            VariableValue::Text(String::from(SPECTATOR_ERROR)),
        );
    }
    Ok(())
}

/// Case 243: a screenshot of region `parseFloat(A)`, A read from the
/// trigger again, at scale 1 (`upload_screenshot(1,1,region)`); a region
/// that does not exist throws once the screenshot is under way.
pub(crate) fn screenshot_region(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, Site::ScreenshotRegion)?;
    let region = crate::atom::slot(first.parse_float())
        .and_then(|at| game.world.regions.get(at))
        .cloned();
    crate::screenshot::upload_screenshot(
        game.state,
        game.world,
        game.level,
        game.events,
        (REGION_SCREENSHOT, REGION_SCREENSHOT, region),
    )
    .ok_or(Stop::Untranslated(Site::ScreenshotRegion))
}

/// `kind` and `scale` case 243 gives `upload_screenshot`.
const REGION_SCREENSHOT: f64 = 1.0;
