//! What the main timeline's frame change does on screen, to the page and
//! to the sound channels. None of it is read by the simulation: each
//! variant says which original statements it stands for and why they
//! change no simulation state.

/// One screen event of the frame change, in the order the original
/// performs it; it travels inside [`crate::contact::Event::Screen`].
#[derive(Debug, Clone, PartialEq)]
pub enum ScreenEvent {
    /// `graphics_3d_front.visible` and `graphics_3d.visible` take this
    /// value (game/scripts/flash.js:3432). Only the renderer reads them;
    /// `game.visible`, which the sound code reads, is
    /// [`crate::main_timeline::MainTimeline::game_visible`].
    LayersVisible(bool),
    /// `HUD.CreateLoadingScreen()` (game/scripts/screens/Loading.js:7–35):
    /// a backdrop, the logo and a text are added above the fade clip. It
    /// writes only its own clip `mc`, which nothing but
    /// `HUD.DisposeLoadingScreen` reads.
    CreateLoadingScreen,
    /// `HUD.DisposeLoadingScreen()` (Loading.js:36–39): the loading clip
    /// leaves the stage (`MovieClip.RemoveIfPossible`).
    DisposeLoadingScreen,
    /// `HUD.DisposeCampaignScreen()` (game/scripts/screens/Campaign.js:538–541):
    /// the campaign clip leaves the stage.
    DisposeCampaignScreen,
    /// `HUD.DisposeDifficultyScreen()`
    /// (game/scripts/screens/Difficulty.js:60–63): its clip leaves the stage.
    DisposeDifficultyScreen,
    /// The display part of `HUD.CreateMissionFailedScreen()`
    /// (game/scripts/screens/MissionFailed.js:9–48): the backdrop, the two
    /// captions `txt` and `cap` and six buttons are added, and their clips
    /// are kept in globals that only this screen's code reads.
    CreateMissionFailedScreen,
    /// `HUD.DisposeMissionFailedScreen()` (MissionFailed.js:53–56): its
    /// clip leaves the stage.
    DisposeMissionFailedScreen,
    /// `HUD.DisposeEquipmentScreen()`
    /// (game/scripts/screens/Equipment.js:107–110): its clip leaves the stage.
    DisposeEquipmentScreen,
    /// `HUD.DisposeAchievementsScreen()`
    /// (game/scripts/screens/Achievements.js:32–35): its clip leaves the
    /// stage.
    DisposeAchievementsScreen,
    /// `HUD.DisposeNamePromptScreen()`
    /// (game/scripts/screens/NamePrompt.js:194–197): its clip leaves the
    /// stage.
    DisposeNamePromptScreen,
    /// The display part of `HUD.CreateCreditsScreen()`
    /// (game/scripts/screens/Credits.js:183–499): the credits text, its
    /// links, the scroll handlers on the clip (which read `Date.now()`
    /// into their own closure) and the back button. It writes only its
    /// closure's locals and the globals `$оНОТAH` and `$cIНoО1`, the back
    /// action a key runs later (game/scripts/main.js:1425) and its text.
    CreateCreditsScreen,
    /// `HUD.DisposeCreditsScreen()` (Credits.js:504–507): its clip leaves
    /// the stage.
    DisposeCreditsScreen,
    /// `custom_songs[index].channel.stop()` where that entry and its
    /// channel exist (game/scripts/frame2.js:1011–1016); sound only.
    StopCustomSong(f64),
    /// `MovieClip.RemoveIfPossible(globalThis.$Teрр0)`
    /// (game/scripts/screens/GameScene.js:869): the sticker panel leaves
    /// the stage. Its existence is
    /// [`crate::main_timeline::MainTimeline::sticker_panel`].
    RemoveStickerPanel,
    /// The level's HUD clips leave the stage, each by
    /// `MovieClip.RemoveIfPossible` (GameScene.js:872–909, the five blood
    /// overlays `stage["pb"+n]` at 905–906 included). Removing a clip
    /// changes only its parent, which no simulation code reads; their
    /// `visible` flags stay as they were.
    RemoveGameHud,
    /// `new_active.visible=false` (GameScene.js:920), the team switch
    /// banner; display only.
    HideNewActive,
    /// `document.body.requestPointerLock({unadjustedMovement: …})`
    /// (frame2.js:5502–5504) with `LOCK_CURSOR===2`. The page's
    /// `pointerlockchange` listener (5512–5533) runs later as its own
    /// task, a later input to the game.
    RequestPointerLock(bool),
    /// `document.exitPointerLock()` (frame2.js:5508); as
    /// [`ScreenEvent::RequestPointerLock`].
    ExitPointerLock,
    /// `stage.scaleMode=StageScaleMode.SHOW_ALL` (frame17.js:4,
    /// MissionFailed.js:68): a property of the stage clip nothing reads.
    StageScaleShowAll,
    /// `stage.align=""` (frame17.js:5, MissionFailed.js:69): a property of
    /// the stage clip nothing reads.
    StageAlignDefault,
    /// `$То0He.visible=false` (frame17.js:14, MissionFailed.js:64), the
    /// level title banner (frame2.js:19972–19973); display only.
    HideLevelTitle,
    /// `$То0He.ttt.gotoAndStop(1)` (frame17.js:15, MissionFailed.js:65),
    /// the banner's animation; display only.
    RewindLevelTitle,
    /// `stage.quality="HIGH"` (frame17.js:20, MissionFailed.js:73): a
    /// property of the stage clip nothing reads.
    StageQualityHigh,
    /// `stage.focus=stage` (MissionFailed.js:74): a property of the stage
    /// clip nothing reads.
    StageFocus,
    /// `txt.htmlText` of the mission failed screen (MissionFailed.js:77–85):
    /// `LAST_ERROR` alone when `FORCE_CUSTOM_MAP` (the value carried) and
    /// `LAST_ERROR` is none of the five texts of the death of a teammate,
    /// the team or the player, else `LAST_ERROR` followed by
    /// `"\nTHAT DIDN'T GO AS WELL AS EXPECTED..."`. `LAST_ERROR` is the
    /// page's, set by [`crate::contact::Event::LastError`]; display only.
    MissionFailedCaption(bool),
    /// The mouse listeners of the retry and menu buttons
    /// (MissionFailed.js:89–147) are attached; their handlers run on
    /// later clicks, inputs not translated here.
    MissionFailedRetryButtons,
    /// `play_sound_full(s_info_act)` (`$Аоео0($АААеI)`, frame2.js:3723),
    /// the click of a screen's button; it writes only the sound globals.
    InfoActSound,
    /// `cap.text` takes the tip of this index among the twenty texts of
    /// MissionFailed.js:162–201 when the index is one of 0 to 19; display
    /// only. The index itself is the global `i`, kept in
    /// [`crate::contact::State::loop_index`].
    MissionFailedTip(f64),
    /// The mouse listeners of the equipment, link and custom map buttons
    /// (MissionFailed.js:215–329) are attached; as
    /// [`ScreenEvent::MissionFailedRetryButtons`].
    MissionFailedOtherButtons,
    /// The display part of `HUD.$АAорI()`
    /// (game/scripts/screens/GameScene.js:19–866), the level's HUD: the
    /// health, vehicle and energy bars, the weapon bar, the buttons, the
    /// menu and log panels, the sticker panel, the hint bar, the chat clip
    /// and the pause and lag panels are made and added to the stage, with
    /// the mouse handlers of their buttons, which run on later clicks.
    /// What of them the simulation reads is set by
    /// [`crate::main_timeline::game_scene::create_game_hud`].
    CreateGameHud,
    /// `sky.transform.colorTransform=new ColorTransform(1,1,1)`
    /// (game/scripts/frame18.js:38); display only.
    SkyColorReset,
    /// `new_active.gotoAndStop(1)` (frame18.js:131), the team switch
    /// banner's animation; display only.
    RewindNewActive,
    /// `addChild(debug_screen)` (frame18.js:238): the debug screen moves
    /// to the top of the main timeline's children; display only.
    AddDebugScreen,
    /// `$АcсAТ.visible=false` (frame18.js:269), the chat input box;
    /// display only.
    HideChatInput,
    /// The network damage report `$АсM10` becomes a new empty object
    /// (frame18.js:336); only the network reads it, as
    /// [`crate::contact::Event::AprilRayDamage`] adds to it.
    ClearDamageReport,
    /// `$e1eoО["gi"+index].gotoAndStop(1)` (frame18.js:365), a weapon icon
    /// of the weapon bar; display only.
    RewindWeaponIcon(f64),
    /// `vehhp.visible=false` (frame18.js:375), the vehicle bar; display
    /// only.
    HideVehicleBar,
    /// The pause and lag panels `$сHIlН` and `$1Mpео` hide and stop taking
    /// the mouse (`$сOoНН`, frame18.js:376–379); display only.
    HidePauseAndLagPanels,
    /// `stage.quality` becomes `"MEDIUM"` (`true`) with `HQ` or `"LOW"`
    /// (frame18.js:381–384): a property of the stage clip nothing reads.
    StageQualityMedium(bool),
    /// `darkness.scaleX=darkness.scaleY=1` (frame18.js:392–393); the
    /// renderer alone reads the scale.
    DarknessFullSize,
    /// `game.joint.visible=false` (frame18.js:397); display only.
    HideJoint,
    /// The settings screen's buttons take the frames of the settings and
    /// get their mouse handlers (frame18.js:442–1045); the handlers run on
    /// later clicks in the menu, inputs not translated here.
    SettingsScreenShown,
    /// `myCursor.txt.htmlText=""` without tooltips (frame18.js:1060–1063);
    /// display only.
    ClearCursorText,
    /// `$cecНH.gotoAndStop(1)` and `$ppАсо.gotoAndStop(1)`
    /// (frame18.js:1098–1099), two HUD buttons; display only.
    RewindHudButtons,
    /// `darkness.scaleX=darkness.scaleY=0` (frame18.js:1115–1116), run by
    /// [`crate::main_timeline::PageTimeoutCall::ShrinkDarkness`]; display
    /// only.
    DarknessShrunk,
    /// `$TeIOl.$MТН0р.text=MP_map_name` (frame18.js:1254): the menu panel
    /// shows the map's name, [`crate::contact::State::mp_map_name`];
    /// display only.
    MenuShowsMapName,
    /// The rating stars of the menu panel are shown with their mouse
    /// handlers (`true`, frame18.js:1337–1473) or hidden (1475); the
    /// handlers run on later clicks.
    RatingShown(bool),
    /// `$сOoНН(game)` and `$сOoНН(graphics_3d_front)` (frame18.js:1480–1481):
    /// the layers stop taking the mouse; display only.
    LayersIgnoreMouse,
    /// `clearMCInterpolationData()` of `game`, `graphics_3d` and
    /// `graphics_3d_front` (frame18.js:1484–1486): the renderer's
    /// interpolation samples of the clips are dropped.
    ClearClipInterpolation,
    /// `globalThis.$1OlHр` becomes the screenshot upload function with its
    /// two locals (frame18.js:1491–1724); it runs when called later.
    DefineScreenshotUpload,
    /// The pause panel `$сHIlН` shows (`true`, P at frame2.js:27372) or
    /// hides (27383); display only.
    PausePanelShown(bool),
    /// `JSAudio.UpdateGlobalVolume()` (frame18.js:1751, frame2.js:27373,
    /// 27384); sound only.
    UpdateGlobalVolume,
    /// `HUD.CreateAlertScreen(LAST_ERROR)` (frame18.js:1764) after a level
    /// that did not load; the page's `LAST_ERROR` is then cleared
    /// ([`crate::contact::Event::LastError`]).
    LoadFailedAlert,
    /// `myCursor.txt.visible` takes this value (game/scripts/ui.js:525),
    /// the cursor's text; display only.
    CursorTextVisible(bool),
    /// The start of `HUD.CreateCampaignScreen()`
    /// (game/scripts/screens/Campaign.js:167–194): the backdrop is added
    /// to the stage above the fade clip `$A1Hpe`, with the title, the text
    /// "CHOOSE LEVEL:" and the clip of the level buttons. The backdrop is
    /// the screen's own `mc`, which only `HUD.DisposeCampaignScreen`
    /// reads.
    CreateCampaignScreen,
    /// One level button of the campaign screen (Campaign.js:209–303): its
    /// colors, whether it opens the level (its click action, which runs on
    /// a later click), its additive blending, its place in the list and its
    /// opacity. It writes only the screen's clips.
    CampaignLevelButton(crate::main_timeline::campaign_screen::LevelButton),
    /// The texts "CHARACTERS:" and "CREDITS: " and the money text
    /// `globalThis.$рITO0с` (Campaign.js:307–328), whose text
    /// [`ScreenEvent::CampaignMoneyText`] sets later; display only.
    CampaignTexts,
    /// The panel of this hero (`$eАeрe1`, Campaign.js:334–424): the hero's
    /// skin clip `globalThis.skin<hero>` with its parts placed, its name
    /// text `globalThis.char<hero>`, the arrows that change its model and
    /// colors and its equipment button, whose actions run on later
    /// clicks. Only the screen's own code reads these globals.
    CampaignHeroPanel(f64),
    /// The hero's skin takes its frames (`$еeеАAp`, Campaign.js:84–112):
    /// the clip frame 1, the head the model, the body and limbs the second
    /// value; display only.
    CampaignHeroFrames {
        /// The hero, 0 or 1.
        hero: f64,
        /// `$рHоеН[hero]`, the head's frame.
        head: crate::map_load::character::CharacterValue,
        /// `i2`, the frame of the body and the limbs.
        body: crate::map_load::character::CharacterValue,
    },
    /// The hero's skin parts take the color filters `clrs[index]` of
    /// the head, the body, the arms and the legs (`$еeеАAp`,
    /// Campaign.js:137–151); display only.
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
    /// The buttons Cancel (`globalThis.$MOрНHc`, which a key clicks,
    /// game/scripts/main.js:1418), Custom Map, Next Level and
    /// Achievements (Campaign.js:433–467), whose actions run on later
    /// clicks; display only.
    CampaignButtons,
    /// The score panel `globalThis.$cМТpТо` with its caption, the names of
    /// the eight measures, the text of their values and the buttons
    /// Continue, Back to Main menu, Level Editor and Multiplayer
    /// (Campaign.js:472–528). Whether it shows is
    /// [`crate::main_timeline::MainTimeline::camp_score_shown`].
    CreateCampaignScore,
    /// `$cМТpТо.$OIO0АТ.htmlText` (Campaign.js:629): the values of the
    /// score panel; display only.
    CampaignScoreText(alloc::string::String),
    /// `$cМТpТо.$MН1Mp.text` (Campaign.js:631): "CONGRATULATIONS! MISSION
    /// ", the level played ([`crate::campaign::Campaign::cmpg_this_level`],
    /// carried) and " COMPLETE"; display only.
    CampaignScoreCaption(f64),
    /// `char<hero>.text` (Campaign.js:708, 711): the hero's name; display
    /// only.
    CampaignHeroName(f64, alloc::string::String),
    /// `$рITO0с.text` (Campaign.js:878): "$ " and the money
    /// ([`crate::campaign::Campaign::cmpg_money`], carried); display only.
    CampaignMoneyText(f64),
    /// The mouse listeners of the score panel's four buttons
    /// (Campaign.js:888–1047) are attached; their handlers run on later
    /// clicks, inputs not translated here.
    CampaignScoreButtons,
}
