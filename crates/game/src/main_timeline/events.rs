//! What the main timeline's frame change does on screen, to the page and
//! to the sound channels. None of it is read by the simulation: each
//! variant says which original statements it stands for and why they
//! change no simulation state.

/// One screen event of the frame change, in the order the original
/// performs it; it travels inside [`crate::contact::Event::Screen`].
#[derive(Debug, Clone, PartialEq)]
pub enum ScreenEvent {
    /// `graphics_3d_front.visible` and `graphics_3d.visible` take this
    /// value. Only the renderer reads them; `game.visible`, which the
    /// sound code reads, is
    /// [`crate::main_timeline::MainTimeline::game_visible`].
    LayersVisible(bool),
    /// `HUD.CreateLoadingScreen()`: a backdrop, the logo and a text are
    /// added above the fade clip. It writes only its own clip `mc`, which
    /// nothing but `HUD.DisposeLoadingScreen` reads.
    CreateLoadingScreen,
    /// `HUD.DisposeLoadingScreen()`: the loading clip leaves the stage
    /// (`MovieClip.RemoveIfPossible`).
    DisposeLoadingScreen,
    /// `HUD.DisposeCampaignScreen()`: the campaign clip leaves the stage.
    DisposeCampaignScreen,
    /// `HUD.DisposeDifficultyScreen()`: its clip leaves the stage.
    DisposeDifficultyScreen,
    /// The display part of `HUD.CreateMissionFailedScreen()`: the
    /// backdrop, the two captions `txt` and `cap` and six buttons are
    /// added, and their clips are kept in globals that only this screen's
    /// code reads.
    CreateMissionFailedScreen,
    /// `HUD.DisposeMissionFailedScreen()`: its clip leaves the stage.
    DisposeMissionFailedScreen,
    /// `HUD.DisposeEquipmentScreen()`: its clip leaves the stage.
    DisposeEquipmentScreen,
    /// `HUD.DisposeAchievementsScreen()`: its clip leaves the stage.
    DisposeAchievementsScreen,
    /// `HUD.DisposeNamePromptScreen()`: its clip leaves the stage.
    DisposeNamePromptScreen,
    /// The display part of `HUD.CreateCreditsScreen()`: the credits text,
    /// its links, the scroll handlers on the clip (which read
    /// `Date.now()` into their own closure) and the back button. It
    /// writes only its closure's locals and the globals `credits_back`
    /// and `back_button`, the back action a key runs later and its text.
    CreateCreditsScreen,
    /// `HUD.DisposeCreditsScreen()`: its clip leaves the stage.
    DisposeCreditsScreen,
    /// The display part of `HUD.CreateCustomMapScreen()`: the backdrop,
    /// caption, input field and buttons with their listeners.
    CreateCustomMapScreen,
    /// `HUD.DisposeCustomMapScreen()`: its clip leaves the stage, any
    /// open dropdown closes, and the map input field reference clears.
    DisposeCustomMapScreen,
    /// `HUD.CreateAlertScreen("Map is not published", …)`: the alert
    /// shown when a requested map is not published, whose confirmation
    /// restores the requested map name in the custom map input field.
    MapNotPublishedAlert,
    /// `custom_songs[index].channel.stop()` where that entry and its
    /// channel exist; sound only.
    StopCustomSong(f64),
    /// `custom_songs[index].channel.soundTransform.volume=volume`: the
    /// volume of a playing custom song; sound only.
    CustomSongVolume(f64, f64),
    /// `MovieClip.RemoveIfPossible(globalThis.sticker_panel)`: the
    /// sticker panel leaves the stage. Its existence is
    /// [`crate::main_timeline::MainTimeline::sticker_panel`].
    RemoveStickerPanel,
    /// The level's HUD clips leave the stage, each by
    /// `MovieClip.RemoveIfPossible` (the five blood overlays
    /// `stage["pb"+n]` included). Removing a clip changes only its
    /// parent, which no simulation code reads; their `visible` flags stay
    /// as they were.
    RemoveGameHud,
    /// `new_active.visible=false`, the team switch banner; display
    /// only.
    HideNewActive,
    /// `document.body.requestPointerLock({unadjustedMovement: …})`
    /// with `LOCK_CURSOR===2`. The page's `pointerlockchange`
    /// listener runs later as its own task, a later input to the
    /// game.
    RequestPointerLock(bool),
    /// `document.exitPointerLock()`; as
    /// [`ScreenEvent::RequestPointerLock`].
    ExitPointerLock,
    /// `stage.scaleMode=StageScaleMode.SHOW_ALL`: a property of the
    /// stage clip nothing reads.
    StageScaleShowAll,
    /// `stage.align=""`: a property of the stage clip nothing reads.
    StageAlignDefault,
    /// `mission_failed_clip.visible=false`, the level title banner;
    /// display only.
    HideLevelTitle,
    /// `mission_failed_clip.ttt.gotoAndStop(1)`, the banner's animation;
    /// display only.
    RewindLevelTitle,
    /// `mission_failed_clip.visible=true`, the level title banner of
    /// `goto_map`; display only.
    ShowLevelTitle,
    /// `mission_failed_clip.ttt.gotoAndPlay(1)`, the banner's animation
    /// from its start; display only.
    PlayLevelTitle,
    /// `stage.quality="HIGH"`: a property of the stage clip nothing
    /// reads.
    StageQualityHigh,
    /// `stage.focus=stage`: a property of the stage clip nothing reads.
    StageFocus,
    /// `txt.htmlText` of the mission failed screen: `LAST_ERROR` alone when
    /// `FORCE_CUSTOM_MAP` (the value carried) and `LAST_ERROR` is none of
    /// the five texts of the death of a teammate, the team or the player,
    /// else `LAST_ERROR` followed by
    /// `"\nTHAT DIDN'T GO AS WELL AS EXPECTED..."`. `LAST_ERROR` is the
    /// page's, set by [`crate::contact::Event::LastError`]; display only.
    MissionFailedCaption(bool),
    /// The mouse listeners of the retry and menu buttons are
    /// attached; their handlers run on later clicks, inputs not
    /// translated here.
    MissionFailedRetryButtons,
    /// `play_sound_full(s_info_act)`, the click of a screen's button; it
    /// writes only the sound globals.
    InfoActSound,
    /// `cap.text` takes the tip of this index among the twenty texts of
    /// the original when the index is one of 0 to 19; display only. The
    /// index itself is the global `i`, kept in
    /// [`crate::contact::State::loop_index`].
    MissionFailedTip(f64),
    /// The mouse listeners of the equipment, link and custom map buttons
    /// are attached; as [`ScreenEvent::MissionFailedRetryButtons`].
    MissionFailedOtherButtons,
    /// The display part of `HUD.build_game_screen()`, the level's HUD: the
    /// health, vehicle and energy bars, the weapon bar, the buttons, the
    /// menu and log panels, the sticker panel, the hint bar, the chat clip
    /// and the pause and lag panels are made and added to the stage, with
    /// the mouse handlers of their buttons, which run on later clicks.
    /// What of them the simulation reads is set by
    /// [`crate::main_timeline::game_scene::create_game_hud`].
    CreateGameHud,
    /// `sky.transform.colorTransform=new ColorTransform(1,1,1)`;
    /// display only.
    SkyColorReset,
    /// `new_active.gotoAndStop(1)`, the team switch banner's
    /// animation; display only.
    RewindNewActive,
    /// `addChild(debug_screen)`: the debug screen moves to the top of
    /// the main timeline's children; display only.
    AddDebugScreen,
    /// `chat_input_box.visible=false`, the chat input box; display
    /// only.
    HideChatInput,
    /// `weapon_bar["gi"+index].gotoAndStop(1)`, a weapon icon of the
    /// weapon bar; display only.
    RewindWeaponIcon(f64),
    /// `vehhp.visible=false`, the vehicle bar; display only.
    HideVehicleBar,
    /// The pause and lag panels `pause_panel` and `lag_panel` hide and
    /// stop taking the mouse; display only.
    HidePauseAndLagPanels,
    /// `stage.quality` becomes `"MEDIUM"` (`true`) with `HQ` or `"LOW"`:
    /// a property of the stage clip nothing reads.
    StageQualityMedium(bool),
    /// `darkness.scaleX=darkness.scaleY=1`; the renderer alone reads
    /// the scale.
    DarknessFullSize,
    /// `game.joint.visible=false`; display only.
    HideJoint,
    /// The settings screen's buttons take the frames of the settings and
    /// get their mouse handlers; the handlers run on later clicks in the
    /// menu, inputs not translated here.
    SettingsScreenShown,
    /// `myCursor.txt.htmlText=""` without tooltips; display only.
    ClearCursorText,
    /// `sound_button.gotoAndStop(1)` and
    /// `music_button.gotoAndStop(1)`, two HUD buttons; display
    /// only.
    RewindHudButtons,
    /// `darkness.scaleX=darkness.scaleY=0`, run by
    /// [`crate::main_timeline::PageTimeoutCall::ShrinkDarkness`]; display
    /// only.
    DarknessShrunk,
    /// `menu_panel.map_name_text.text=MP_map_name`: the menu panel shows
    /// the map's name, [`crate::contact::State::mp_map_name`]; display
    /// only.
    MenuShowsMapName,
    /// The rating stars of the menu panel are shown with their mouse
    /// handlers (`true`) or hidden; the handlers run on later
    /// clicks.
    RatingShown(bool),
    /// `no_mouse(game)` and `no_mouse(graphics_3d_front)`: the layers stop
    /// taking the mouse; display only.
    LayersIgnoreMouse,
    /// `clearMCInterpolationData()` of `game`, `graphics_3d` and
    /// `graphics_3d_front`: the renderer's interpolation samples of
    /// the clips are dropped.
    ClearClipInterpolation,
    /// `globalThis.upload_screenshot` becomes the screenshot upload
    /// function with its two locals; it runs when called later.
    DefineScreenshotUpload,
    /// The pause panel `pause_panel` shows (`true`, P or Escape) or
    /// hides; its `visible` is also
    /// [`crate::esc_menu::EscMenu::pause_panel_shown`], which the mouse
    /// handler reads.
    PausePanelShown(bool),
    /// The text of the menu's variables panel is written anew: the
    /// level's variables, the copied variables and the error log, each
    /// as `JSON.stringify` gives its values, in lines of at most 52
    /// characters, or the text of the error the writing threw. Only the
    /// panel's text field takes it; display only.
    MenuVariablesText,
    /// `HUD.close_logs()`: the log panel's lines and its details clip
    /// `HUD.log_details` leave the stage; display only. The panel's
    /// `visible` is [`crate::main_timeline::MainTimeline::mp_logs_shown`].
    ClearLogPanel,
    /// The settings screen's clips leave the stage and their globals
    /// become `null`; display only.
    DisposeSettings,
    /// `HUD.close_confirm()`: the global of the confirm dialog's input
    /// becomes `null`, its clip leaves the stage and the stage's children
    /// update their page elements; display only. Its flag is
    /// [`crate::esc_menu::EscMenu::confirm_shown`].
    CloseConfirm,
    /// The chat input box's text field shows this text (emojis replaced);
    /// display only. The text is
    /// [`crate::main_timeline::level_start::LevelStart::gamechat_input_text`].
    ChatInputText(alloc::string::String),
    /// The chat input box's mode clip goes to the frame of this
    /// `chat_mode`; display only.
    ChatInputMode(f64),
    /// `sky.visible` takes this value; display only.
    SkyVisible(bool),
    /// The load's text fields that are still on the stage redraw
    /// (`UpdateGraphics`); display only.
    RedrawTextFields,
    /// `JSAudio.UpdateGlobalVolume()`; sound only.
    UpdateGlobalVolume,
    /// `HUD.CreateAlertScreen(LAST_ERROR)` after a level that did not
    /// load; the page's `LAST_ERROR` is then cleared
    /// ([`crate::contact::Event::LastError`]).
    LoadFailedAlert,
    /// `myCursor.txt.visible` takes this value, the cursor's text;
    /// display only.
    CursorTextVisible(bool),
    /// The start of `HUD.CreateCampaignScreen()`: the backdrop is added to
    /// the stage above the fade clip `fade_clip`, with the title, the text
    /// "CHOOSE LEVEL:" and the clip of the level buttons. The backdrop is
    /// the screen's own `mc`, which only `HUD.DisposeCampaignScreen`
    /// reads.
    CreateCampaignScreen,
    /// One level button of the campaign screen: its colors, whether it
    /// opens the level (its click action, which runs on a later click), its
    /// additive blending, its place in the list and its opacity. It writes
    /// only the screen's clips.
    CampaignLevelButton(crate::main_timeline::campaign_screen::LevelButton),
    /// The texts "CHARACTERS:" and "CREDITS: " and the money text
    /// `globalThis.score_text`, whose text
    /// [`ScreenEvent::CampaignMoneyText`] sets later; display only.
    CampaignTexts,
    /// The panel of this hero: the hero's skin clip
    /// `globalThis.skin<hero>` with its parts placed, its name text
    /// `globalThis.char<hero>`, the arrows that change its model and
    /// colors and its equipment button, whose actions run on later clicks.
    /// Only the screen's own code reads these globals.
    CampaignHeroPanel(f64),
    /// The hero's skin takes its frames: the clip frame 1, the head the
    /// model, the body and limbs the second value; display only.
    CampaignHeroFrames {
        /// The hero, 0 or 1.
        hero: f64,
        /// `skin_model[hero]`, the head's frame.
        head: crate::map_load::character::CharacterValue,
        /// `i2`, the frame of the body and the limbs.
        body: crate::map_load::character::CharacterValue,
    },
    /// The hero's skin parts take the color filters `clrs[index]` of
    /// the head, the body, the arms and the legs; display only.
    CampaignHeroFilters {
        /// The hero, 0 or 1.
        hero: f64,
        /// `skin_color_head[hero]`.
        head: crate::script_value::ScriptValue,
        /// `skin_color_body[hero]`.
        body: crate::script_value::ScriptValue,
        /// `skin_color_arms[hero]`.
        arms: crate::script_value::ScriptValue,
        /// `skin_color_legs[hero]`.
        legs: crate::script_value::ScriptValue,
    },
    /// The buttons Cancel (`globalThis.cancel_button`, which a key
    /// clicks), Custom Map, Next Level and Achievements, whose
    /// actions run on later clicks; display only.
    CampaignButtons,
    /// The score panel `globalThis.camp_score` with its caption, the names
    /// of the eight measures, the text of their values and the buttons
    /// Continue, Back to Main menu, Level Editor and Multiplayer. Whether
    /// it shows is
    /// [`crate::main_timeline::MainTimeline::camp_score_shown`].
    CreateCampaignScore,
    /// `camp_score.values_text.htmlText`: the values of the score
    /// panel; display only.
    CampaignScoreText(alloc::string::String),
    /// `camp_score.txt.text`: "CONGRATULATIONS! MISSION ", the level played
    /// ([`crate::campaign::Campaign::cmpg_this_level`], carried) and "
    /// COMPLETE"; display only.
    CampaignScoreCaption(f64),
    /// `char<hero>.text`: the hero's name; display only.
    CampaignHeroName(f64, alloc::string::String),
    /// `score_text.text`: "$ " and the money
    /// ([`crate::campaign::Campaign::cmpg_money`], carried); display only.
    CampaignMoneyText(f64),
    /// The mouse listeners of the score panel's four buttons are
    /// attached; their handlers run on later clicks, inputs not
    /// translated here.
    CampaignScoreButtons,
    /// The display part of creating the main menu screen: logo, copyright
    /// text, parallax background, ship animations, and 3D button panel.
    CreateMenuScreen,
    /// The main menu screen leaves the stage and its listeners are removed.
    DisposeMenuScreen,
    /// The display part of creating the settings screen.
    CreateSettingsScreen,
    /// The display part of creating the difficulty selection screen.
    CreateDifficultyScreen,
    /// The difficulty screen title text (`LEVEL N` or `MAP <name>`).
    DifficultyTitle(alloc::string::String),
    /// The difficulty screen keyboard shortcut hint text.
    DifficultyHint(alloc::string::String),
    /// The display part of creating the equipment screen for hero `0` or `1`.
    CreateEquipmentScreen(f64),
    /// The equipment screen hero heading text (`<name>'s equipment`).
    EquipmentHeader(alloc::string::String),
    /// The equipment screen credits balance display (`$ <money>`).
    EquipmentCredits(f64),
    /// The display part of creating the achievements screen.
    CreateAchievementsScreen,
    /// The achievements screen title counts `(unlocked, total)`.
    AchievementsHeader(f64, f64),
    /// The display part of creating the name prompt screen backdrop.
    CreateNamePromptScreen,
    /// The name prompt dialog opens with this prefilled input value.
    ShowNamePrompt(alloc::string::String),
    /// The system mouse cursor hides when custom cursor is enabled.
    HideMouse,
    /// The main menu background hue rotation angle in degrees (`-180..=180`).
    MenuHue(f64),
    /// A menu button or credit link asks the host to open an external URL.
    OpenUrl(&'static str),
}
