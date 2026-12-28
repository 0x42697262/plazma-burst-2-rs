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
    /// The main menu's backdrop, logo and copyright text.
    CreateMenuScreen,
    /// The page starts the menu's looping audio.
    MenuStartAudio,
    /// The main menu's thirty drifting ships and the one highlighted ship.
    MenuShips,
    /// The main menu's pointer layer and its move, out, down and click
    /// listeners; the handlers run on later inputs.
    MenuPointerListeners,
    /// `stage.addEventListener(MouseEvent.MOUSE_WHEEL, …)`: the menu's
    /// hue wheel listener is attached.
    MenuWheelListener,
    /// The main menu's eight button elements, ghost elements and overlays.
    MenuButtons,
    /// The main menu's first layout pass, before its animation starts.
    MenuInitialLayout,
    /// The main menu's button panel and pointer layer take this visibility.
    MenuLayersVisible(bool),
    /// `darkness.alpha` on the main menu; display only.
    MenuDarknessAlpha(f64),
    /// The main menu's panel position, scale and text opacities.
    MenuPanel(crate::main_timeline::menu_screen::MenuPanel),
    /// The main menu's welcome and copyright text fields.
    MenuText(alloc::string::String, alloc::string::String),
    /// One main-menu button's current display state.
    MenuButton(crate::main_timeline::menu_screen::MenuButton),
    /// One main-menu ship's current display state.
    MenuParticle(crate::main_timeline::menu_screen::MenuParticle),
    /// The ship panel's hue filter.
    MenuHue(f64),
    /// The menu's hue readout, or `None` where its text is empty.
    MenuHueText(Option<f64>),
    /// `Mouse.hide()` or `Mouse.show()` for the game's custom cursor.
    MenuCursorHidden(bool),
    /// The page runs its redirect tester.
    MenuRedirectTest,
    /// `navigateToURL(new URLRequest(url), "_blank")` from a menu button.
    MenuNavigate(&'static str),
    /// The page starts multiplayer from the menu button.
    MenuStartMultiplayer,
    /// The page loads a campaign or custom map by id.
    PageLoadMap(alloc::string::String),
    /// `HUD.DisposeMenuScreen()`: the menu clip and pointer layer leave
    /// the stage and their listeners are removed.
    DisposeMenuScreen,
    /// `HUD.DisposeCampaignScreen()`: the campaign clip leaves the stage.
    DisposeCampaignScreen,
    /// `HUD.DisposeDifficultyScreen()`: its clip leaves the stage.
    DisposeDifficultyScreen,
    /// The display part of `HUD.CreateCustomMapScreen()`: the backdrop,
    /// instructions, web link, map-id field and Play, Cancel and Get Map ID
    /// buttons are added above the fade clip.
    CreateCustomMapScreen,
    /// `HUD.DisposeCustomMapScreen()`: the clip leaves the stage, the alert
    /// screen closes and the map-id field's global becomes `null`.
    DisposeCustomMapScreen,
    /// The custom map screen's map-id field takes this text; display only.
    CustomMapInput(alloc::string::String),
    /// The custom map screen's Play, Cancel and Get Map ID buttons take
    /// their mouse listeners; the handlers run on later inputs.
    CustomMapButtons,
    /// `stage.focus` becomes the custom map screen's map-id field; display
    /// only.
    CustomMapInputFocus,
    /// The custom-map screen's instructions link asks the page to open a URL.
    CustomMapLink(&'static str),
    /// The custom-map screen asks the page to remember a recent map id.
    RememberCustomMap(alloc::string::String),
    /// The custom-map input's mouse-down asks the page for its keyboard.
    CustomMapInputClicked,
    /// The display part of `HUD.CreateDifficultyScreen()`: the backdrop,
    /// level title, description, four difficulty buttons and Cancel button
    /// are added above the fade clip. The backdrop is the screen's own clip.
    CreateDifficultyScreen,
    /// The difficulty screen's level or map title; display only.
    DifficultyTitle(alloc::string::String),
    /// The difficulty screen's instruction and current difficulty; display
    /// only.
    DifficultyHint(alloc::string::String),
    /// The four difficulty buttons and Cancel button take their mouse
    /// listeners; the handlers run on later inputs.
    DifficultyButtons,
    /// The display part of `HUD.CreateMissionFailedScreen()`: the
    /// backdrop, the two captions `txt` and `cap` and six buttons are
    /// added, and their clips are kept in globals that only this screen's
    /// code reads.
    CreateMissionFailedScreen,
    /// `HUD.DisposeMissionFailedScreen()`: its clip leaves the stage.
    DisposeMissionFailedScreen,
    /// `HUD.DisposeEquipmentScreen()`: its clip leaves the stage.
    DisposeEquipmentScreen,
    /// The display part of `HUD.CreateEquipmentScreen()`: the backdrop,
    /// title, hero preview, hero-specific controls and Done button.
    CreateEquipmentScreen {
        /// The hero, 0 for the marine and 1 for Noir Lime.
        hero: f64,
        /// The title's initial placeholder text.
        name: alloc::string::String,
        /// The battlesuit control's value, for the marine only.
        battlesuit: Option<bool>,
        /// The campaign-ability control's value, for the marine only.
        campaign_ability: Option<f64>,
    },
    /// The equipment screen's hero title; display only.
    EquipmentHeroName(alloc::string::String),
    /// The equipment screen's credit count; display only.
    EquipmentScore(f64),
    /// One equipment row: its model, prices, ownership, upgrade and texts.
    EquipmentRow(crate::main_timeline::equipment_screen::EquipmentRow),
    /// The equipment screen's Done button and row controls take their
    /// listeners; the handlers run on later inputs.
    EquipmentButtons,
    /// `HUD.DisposeAchievementsScreen()`: its clip leaves the stage.
    DisposeAchievementsScreen,
    /// The display part of `HUD.CreateAchievementsScreen()`: the backdrop,
    /// title, panel and Done button are added above the fade clip. The
    /// backdrop is the screen's own clip, which only its dispose call reads.
    CreateAchievementsScreen,
    /// One achievement row: its title, count, vertical position and the
    /// frame, color and text of its reached, in-progress or locked state.
    /// Only the screen's clips take these values.
    AchievementsRow(crate::main_timeline::achievements_screen::AchievementRow),
    /// `globalThis.achievements_title.text`: "Achievements (unlocked ",
    /// the reached count, " of ", the total and ")"; display only.
    AchievementsCount(alloc::string::String),
    /// The Done button's click, mouse-over and mouse-down listeners are
    /// attached; their handlers run on later inputs.
    AchievementsButtons,
    /// `HUD.DisposeNamePromptScreen()`: its clip leaves the stage.
    DisposeNamePromptScreen,
    /// The display part of `HUD.CreateNamePromptScreen()`: the black
    /// backdrop is added above the fade clip.
    CreateNamePromptScreen,
    /// The name request shows this initial value in its input field; the
    /// host returns the answer through
    /// [`crate::main_timeline::name_prompt_screen::name_prompt_response`].
    NamePromptRequest(&'static str, alloc::string::String),
    /// The display part of `HUD.CreateCreditsScreen()`: the credits text,
    /// its links, the scroll handlers on the clip and the back button. The
    /// scroll state is
    /// [`crate::main_timeline::credits_screen::Credits`]; the back action a
    /// key runs later is
    /// [`crate::main_timeline::credits_screen::credits_back`].
    CreateCreditsScreen,
    /// Whether the credits layout includes the final-assault button.
    CreditsFinalAssaultAvailable(bool),
    /// The credits content clip takes this vertical position; display only.
    CreditsScroll(f64),
    /// A credits text field takes this opacity; display only.
    CreditsTextAlpha(f64, f64),
    /// A credits link asks the page to open this URL.
    CreditsLink(alloc::string::String),
    /// The final assault action asks the page to load this campaign map.
    CreditsFinalAssault(&'static str),
    /// `HUD.DisposeCreditsScreen()`: its clip leaves the stage.
    DisposeCreditsScreen,
    /// `custom_songs[index].channel.stop()` where that entry and its
    /// channel exist; sound only.
    StopCustomSong(f64),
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
    /// `play_sound_full(s_info)`, a screen button's mouse-over sound.
    InfoOverSound,
    /// `play_sound_full(s_info_off)`, a screen button's mouse-down sound.
    InfoDownSound,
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
    /// The network damage report `network_report` becomes a new
    /// empty object; only the network reads it, as
    /// [`crate::contact::Event::AprilRayDamage`] adds to it.
    ClearDamageReport,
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
    /// The settings screen's backdrop and Done or Back button.
    CreateSettings(crate::esc_menu::SettingsKind),
    /// One settings tab: its section headings and controls, in source
    /// order. Only the selected tab has controls.
    SettingsTab(crate::main_timeline::settings_screen::SettingsTab),
    /// The settings screen's tab buttons take their mouse handlers.
    SettingsButtons,
    /// A settings choice asks the page to resize the window.
    SettingsResize,
    /// A settings choice asks the page to change fullscreen state.
    SettingsFullscreen(f64),
    /// A settings choice asks the page to change sprite detail.
    SettingsSpriteDetails(f64),
    /// The multiplayer log panel takes this visibility.
    SettingsLogsVisible(bool),
    /// The export tab's encoded game-state text.
    SettingsExportText(alloc::string::String),
    /// The export tab's status line, or `None` when it is empty.
    SettingsExportStatus(Option<&'static str>),
    /// The clear-save countdown's current number of seconds.
    SettingsClearCountdown(f64),
    /// The clear-save countdown finished and the page clears its save.
    SettingsClearSaveData,
    /// The page reloads the settings after an import or a cleared save.
    SettingsReload,
    /// The page decodes this exported game state.
    SettingsImportGameState(alloc::string::String),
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
    /// The alert or prompt clip is built with its text, captions, optional
    /// input and the label its OK action returns to.
    CreateConfirmScreen {
        /// The message shown in the clip.
        text: alloc::string::String,
        /// The OK button's caption.
        ok_text: alloc::string::String,
        /// The Cancel button's caption, empty when only OK shows.
        cancel_text: alloc::string::String,
        /// Whether the clip has an input field.
        has_input: bool,
        /// The clip's layout and input mode.
        mode: crate::main_timeline::confirm_screen::ConfirmMode,
        /// The input's initial value.
        initial_value: alloc::string::String,
        /// The frame label the OK action returns to.
        return_label: Option<crate::main_timeline::FrameLabel>,
    },
    /// The confirm input takes this text.
    ConfirmInput(alloc::string::String),
    /// The confirm OK action finished with this input value, if any.
    ConfirmAnswered(Option<alloc::string::String>),
    /// The confirm Cancel action finished.
    ConfirmCancelled,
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
}
