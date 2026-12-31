use crate::desktop::game::display::characters::{CharacterLook, CharacterParts};
use pb2_game::character_redraw::{BodyParts, PartPlace, RedrawnParts};
use pb2_game::contact::{Event, Events, Player};
use pb2_game::map_load::events::MapEvent;
use pb2_game::map_load::level::ClipRef;
use pb2_game::page::Game;
use pb2_game::part_clip::PartSlot;

/// A look that made the clip of character 0.
fn made() -> CharacterLook {
    let mut look = CharacterLook::default();
    look.follow(&Events(vec![Event::LoadMap(vec![MapEvent::ClipMade(
        ClipRef::Character(0),
    )])]));
    look
}

/// A game with one visible character at (10, 20).
fn game() -> Game {
    let mut game = Game::default();
    game.world.mens = vec![Player {
        position_horizontal: 10.0,
        position_vertical: 20.0,
        visible: true,
        alpha: 1.0,
        ..Player::default()
    }];
    game
}

/// The clip's children are, bottom first, the health bar `gui`, `arm2`,
/// `leg2`, `toe`, `body`, `head`, `leg1` and `arm1`, at the places of the last redraw; a lower
/// arm's whole frame is its glow's too, a part frame that is not whole
/// draws nothing.
#[test]
#[expect(clippy::float_cmp, reason = "The places are copied, not computed")]
fn a_character_clip_takes_its_redraw_and_frames() {
    let mut look = made();
    let place = |horizontal: f64| PartPlace {
        horizontal,
        vertical: 1.0,
        rotation: 2.0,
        scale_x: -1.0,
    };
    let parts = RedrawnParts {
        gui: (0.0, -50.0),
        body_parts: Some(BodyParts {
            leg1: place(1.0),
            leg2: place(2.0),
            toe: place(3.0),
            body: place(4.0),
            arm1: place(5.0),
            arm2: place(6.0),
            head: place(7.0),
        }),
    };
    look.follow(&Events(vec![
        Event::PartFrame(0.0, PartSlot::Arm1Lower, 3.0),
        Event::PartFrame(0.0, PartSlot::Head, 1.5),
        Event::RedrawCharacter(0.0, 0.0, parts),
    ]));
    let clip = look
        .clip(&game(), 0, &CharacterParts::default())
        .unwrap_or_default();
    assert_eq!((clip.horizontal, clip.vertical), (10.0, 20.0));
    let places: Vec<f64> = clip.children.iter().map(|child| child.horizontal).collect();
    assert_eq!(places, vec![0.0, 6.0, 2.0, 3.0, 4.0, 7.0, 1.0, 5.0]);
    let gui = clip
        .children
        .first()
        .map(|child| (child.vertical, child.scale_x));
    assert_eq!(gui, Some((-50.0, 1.0)));
    assert!(
        clip.children
            .iter()
            .skip(1)
            .all(|child| child.scale_x == -1.0)
    );
    let kept = look.characters.get(&0).map(|kept| kept.frames);
    assert_eq!(kept.and_then(|frames| frames[7]), Some(3.0));
    assert_eq!(kept.and_then(|frames| frames[13]), Some(3.0));
    assert_eq!(kept.and_then(|frames| frames[12]), Some(1.5));
}

/// The bar keeps a share only when it changes the bar's width in whole
/// pixels; a dead character's bar empties, fades by a tenth of `gspeed`
/// a tick, then hides; a hidden bar keeps its share.
#[test]
fn a_health_bar_keeps_whole_pixel_changes_and_fades() {
    let mut look = made();
    let gui = |look: &CharacterLook| look.characters.get(&0).map(|kept| kept.gui);
    look.follow(&Events(vec![Event::UpdateHealthBar(
        0.0, 99.9, 99.9, 100.0, 1.0,
    )]));
    assert_eq!(gui(&look).map(|found| found.share), Some(1.0));
    look.follow(&Events(vec![Event::UpdateHealthBar(
        0.0, 50.0, 50.0, 100.0, 1.0,
    )]));
    assert_eq!(gui(&look).map(|found| found.share), Some(0.5));
    look.follow(&Events(vec![
        Event::UpdateHealthBar(0.0, 0.0, 0.0, 100.0, 1.0),
        Event::UpdateHealthBar(0.0, 0.0, 0.0, 100.0, 5.0),
    ]));
    let faded = gui(&look).unwrap_or_default();
    assert_eq!((faded.share, faded.visible), (0.0, true));
    assert!((faded.alpha - 0.4).abs() < 1e-9);
    look.follow(&Events(vec![
        Event::UpdateHealthBar(0.0, 0.0, 0.0, 100.0, 5.0),
        Event::UpdateHealthBar(0.0, 0.0, 0.0, 100.0, 5.0),
    ]));
    assert_eq!(gui(&look).map(|found| found.visible), Some(false));
    look.follow(&Events(vec![Event::UpdateHealthBar(
        0.0, 80.0, 80.0, 100.0, 1.0,
    )]));
    assert_eq!(gui(&look).map(|found| found.share), Some(0.0));
}

/// A bar's colors are taken when the page redraws it, at its frame
/// change and when it keeps a new share: at frame 2 by `fps_now` of that
/// moment (`#00FF09` below 125 of each 250, `#00C206` after), however
/// `fps_now` moves until the next redraw.
#[test]
fn a_health_bar_takes_its_colors_at_its_redraw() {
    let mut look = made();
    let colors = |look: &CharacterLook| look.characters.get(&0).map(|kept| kept.gui.colors[0]);
    assert_eq!(colors(&look), Some([0xFF, 0x00, 0x00]));
    look.follow_at(&Events(vec![Event::GuiFrame(0.0, 2.0)]), 1100.0);
    assert_eq!(colors(&look), Some([0x00, 0xFF, 0x09]));
    look.follow_at(
        &Events(vec![Event::UpdateHealthBar(0.0, 99.9, 99.9, 100.0, 1.0)]),
        1200.0,
    );
    assert_eq!(colors(&look), Some([0x00, 0xFF, 0x09]));
    look.follow_at(
        &Events(vec![Event::UpdateHealthBar(0.0, 50.0, 50.0, 100.0, 1.0)]),
        1200.0,
    );
    assert_eq!(colors(&look), Some([0x00, 0xC2, 0x06]));
    look.follow_at(&Events(vec![Event::GuiFrame(0.0, 1.0)]), 1100.0);
    assert_eq!(colors(&look), Some([0xFF, 0x00, 0x00]));
}

/// A broken limb keeps the blood color the character had when it broke,
/// the parts the scales `redraw_psi` took when it ran and the skin's
/// filters the hero's colors when the page colored them, however the
/// character and the colors change until the drawing.
#[test]
fn the_display_keeps_the_values_the_page_took() {
    let mut look = made();
    let blood = pb2_game::contact::BloodColor {
        red: 0.5,
        green: 0.25,
        blue: 1.0,
    };
    let colors = pb2_game::contact::SkinPartColors {
        head: pb2_game::script_value::ScriptValue::Number(1.0),
        body: pb2_game::script_value::ScriptValue::Number(2.0),
        arms: pb2_game::script_value::ScriptValue::Number(3.0),
        legs: pb2_game::script_value::ScriptValue::Undefined,
    };
    look.follow(&Events(vec![
        Event::LimbDisplay(0.0, pb2_game::contact::LimbChange::HeadBroken(blood)),
        Event::RedrawClipScales(0.0, -2.0, 2.0),
        Event::SpawnDisplay(0.0, pb2_game::contact::SpawnStep::Skin(0.0, colors)),
    ]));
    let kept = look.characters.get(&0).cloned().unwrap_or_default();
    let head = crate::desktop::game::display::characters::clip_index(PartSlot::Head);
    assert_eq!(
        kept.gore.colors.get(head).copied().flatten(),
        Some(crate::desktop::game::display::characters::PartColor::Blood(
            blood
        ))
    );
    assert_eq!(kept.scales, Some((-2.0, 2.0)));
    assert_eq!(kept.skin, Some((0.0, colors)));
}

/// A spawn's label shows the nick the character had when the spawn's
/// handler ended, not the one it has when drawn later.
#[test]
fn a_spawned_label_keeps_the_nick_of_its_spawn() {
    let mut look = made();
    let mut game = game();
    game.level.characters = vec![pb2_game::map_load::character::CharacterRecord {
        nickname: String::from("Proxy"),
        ..Default::default()
    }];
    look.follow(&Events(vec![Event::SpawnDisplay(
        0.0,
        pb2_game::contact::SpawnStep::Nick,
    )]));
    look.take_nicks(&game);
    if let Some(record) = game.level.characters.first_mut() {
        record.nickname = String::from("Renamed");
    }
    let texts: Vec<String> = look
        .labels(&game)
        .into_iter()
        .map(|(text, _)| text.text)
        .collect();
    assert_eq!(texts, vec![String::from("Proxy")]);
}
