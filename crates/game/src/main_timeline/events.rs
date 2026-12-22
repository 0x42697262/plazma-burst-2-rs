//! What the main timeline's frame change does on screen, to the page and
//! to the sound channels. None of it is read by the simulation: each
//! variant says which original statements it stands for and why they
//! change no simulation state.

/// One screen event of the frame change, in the order the original
/// performs it; it travels inside [`crate::contact::Event::Screen`].
#[derive(Debug, Clone, Copy, PartialEq)]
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
    /// `cap.text` takes the tip of this index among the twenty texts of
    /// MissionFailed.js:162–201 when the index is one of 0 to 19; display
    /// only. The index itself is the global `i`, kept in
    /// [`crate::contact::State::loop_index`].
    MissionFailedTip(f64),
    /// The mouse listeners of the equipment, link and custom map buttons
    /// (MissionFailed.js:215–329) are attached; as
    /// [`ScreenEvent::MissionFailedRetryButtons`].
    MissionFailedOtherButtons,
    /// `myCursor.txt.visible` takes this value (game/scripts/ui.js:525),
    /// the cursor's text; display only.
    CursorTextVisible(bool),
}
