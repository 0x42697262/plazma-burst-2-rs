//! Tests for the page integrity guard (`pb2_game::page::integrity`) and
//! startup/page helpers (`pb2_game::page::startup`).
#![cfg(feature = "physics")]
#![expect(
    clippy::float_cmp,
    clippy::indexing_slicing,
    reason = "Hand-built states compared exactly as the original computes"
)]

use pb2_game::contact::{Event, Events, State};
use pb2_game::map_load::level::Level;
use pb2_game::multiplayer::NetworkClock;
use pb2_game::multiplayer::connection::Connection;
use pb2_game::page::integrity::{
    EXPECTED_PATH_MARKER, GuardAction, GuardView, PageGuard, ProtectedArray, WatchScope,
    WatchedReference, base64_latin1,
};
use pb2_game::page::startup::{
    BenchmarkStats, DEFAULT_DEBUG_LINE_COLOR, DebugLines, HashValue, image_smoothing_enabled,
    loading_progress, parse_hash_params, should_prevent_context_menu,
};

/// The scan may retry the same mismatch until the millisecond ends.
struct ScanClock {
    now: f64,
    remaining: usize,
}

impl ScanClock {
    fn at(now: f64) -> Self {
        Self {
            now,
            remaining: WatchedReference::ALL.len() + 5,
        }
    }
}

impl NetworkClock for ScanClock {
    fn date_now(&mut self) -> f64 {
        if self.remaining == 0 {
            self.now += 1.0;
        }
        self.remaining = self.remaining.saturating_sub(1);
        self.now
    }
    fn timer(&mut self) -> f64 {
        self.now
    }
    fn performance_now(&mut self) -> f64 {
        self.now
    }
}

/// A mock host view of watched functions and reference identities.
#[derive(Debug)]
struct MockView {
    /// Function sources on global scope.
    global_functions: Vec<(String, String)>,
    /// Function sources on multiplayer scope.
    multiplayer_functions: Vec<(String, String)>,
    /// Overridden identity for a watched reference.
    changed_reference: Option<(WatchedReference, u64)>,
}

impl MockView {
    /// Baseline clean view with one native function (excluded) and two
    /// non-native functions.
    fn clean() -> Self {
        Self {
            global_functions: vec![
                (
                    "nativeFn".to_owned(),
                    "function nativeFn() { [native code] }".to_owned(),
                ),
                (
                    "gameFn".to_owned(),
                    "function gameFn() { return 1; }".to_owned(),
                ),
            ],
            multiplayer_functions: vec![(
                "netFn".to_owned(),
                "function netFn() { return 2; }".to_owned(),
            )],
            changed_reference: None,
        }
    }
}

impl GuardView for MockView {
    fn scope_functions(&self, scope: WatchScope) -> Vec<(String, String)> {
        match scope {
            WatchScope::Global => self.global_functions.clone(),
            WatchScope::Multiplayer => self.multiplayer_functions.clone(),
        }
    }

    fn function_source(&self, scope: WatchScope, property: &str) -> Option<String> {
        let list = match scope {
            WatchScope::Global => &self.global_functions,
            WatchScope::Multiplayer => &self.multiplayer_functions,
        };
        list.iter()
            .find(|(name, _)| name == property)
            .map(|(_, source)| source.clone())
    }

    fn reference_identity(&self, target: WatchedReference) -> u64 {
        if let Some((changed, id)) = self.changed_reference
            && changed == target
        {
            return id;
        }
        let pos = WatchedReference::ALL
            .iter()
            .position(|entry| *entry == target)
            .unwrap_or(0);
        u64::try_from(pos).unwrap_or(0) + 100
    }
}

#[test]
fn base64_matches_author_login_exemption() {
    assert_eq!(base64_latin1("Eric Gurt").as_deref(), Some("RXJpYyBHdXJ0"));
    assert_eq!(base64_latin1("Observer").as_deref(), Some("T2JzZXJ2ZXI="));
}

#[test]
fn integrity_guard_skips_native_functions_and_detects_reference_tamper() {
    let mut guard = PageGuard::default();
    let mut view = MockView::clean();
    guard.on_load(true, &view, 1000.0);
    assert_eq!(guard.entries.len(), 2 + WatchedReference::ALL.len());

    let mut state = State::default();
    state.multiplayer.connections = vec![Connection::default()];
    state.multiplayer.main_connection = Some(0);
    let mut level = Level::default();
    let mut events = Events::default();

    let too_early = guard.scan(
        &mut state,
        &mut level,
        &mut events,
        "https://example.com/h5/",
        &view,
        &mut ScanClock::at(1250.0),
    );
    assert_eq!(too_early, Ok(Vec::new()));

    let clean_pass = guard.scan(
        &mut state,
        &mut level,
        &mut events,
        "https://example.com/h5/",
        &view,
        &mut ScanClock::at(1400.0),
    );
    assert_eq!(clean_pass, Ok(Vec::new()));
    assert!(state.multiplayer.connections[0].outgoing.is_empty());

    view.changed_reference = Some((WatchedReference::BoxHorizontal, 9999));
    let tampered = guard.scan(
        &mut state,
        &mut level,
        &mut events,
        "https://example.com/h5/",
        &view,
        &mut ScanClock::at(1800.0),
    );
    assert_eq!(tampered, Ok(vec![GuardAction::ReloadAfter(300.0)]));
    assert!(guard.last_scan.is_infinite());
    assert_eq!(state.multiplayer.connections[0].outgoing.len(), 1);
}

#[test]
fn integrity_guard_detects_function_source_protected_array_and_path_marker() {
    let mut guard = PageGuard::default();
    let mut view = MockView::clean();
    guard.on_load(true, &view, 0.0);
    guard.protected_arrays.push(ProtectedArray {
        snapshot: vec![1.0, 2.0],
        live: vec![1.0, 3.0],
    });

    let mut state = State::default();
    state.multiplayer.connections = vec![Connection::default()];
    state.multiplayer.main_connection = Some(0);
    let mut level = Level::default();
    let mut events = Events::default();

    let array_hit = guard.scan(
        &mut state,
        &mut level,
        &mut events,
        "https://example.com/h5/",
        &view,
        &mut ScanClock::at(500.0),
    );
    assert_eq!(array_hit, Ok(vec![GuardAction::ReloadAfter(300.0)]));
    assert_eq!(state.multiplayer.connections[0].outgoing.len(), 1);

    let mut fn_guard = PageGuard::default();
    fn_guard.on_load(true, &view, 0.0);
    view.global_functions[1].1 = "function gameFn() { return 999; }".to_owned();
    fn_guard.path_marker = "/TAMPERED/".to_owned();
    let both = fn_guard.scan(
        &mut state,
        &mut level,
        &mut events,
        "https://example.com/h5/",
        &view,
        &mut ScanClock::at(500.0),
    );
    assert_eq!(
        both,
        Ok(vec![
            GuardAction::ReloadAfter(300.0),
            GuardAction::CorruptAndReloadNow,
        ])
    );
    assert_eq!(fn_guard.path_marker, EXPECTED_PATH_MARKER);

    let mut open_level = Level {
        protected_arrays_open: true,
        ..Level::default()
    };
    let mut snap_events = Events::default();
    fn_guard.close_protected_arrays(&mut open_level, &mut snap_events);
    assert!(!open_level.protected_arrays_open);
    assert!(snap_events.0.contains(&Event::TamperSnapshot));
}

#[test]
fn startup_helpers_parse_hash_benchmark_eta_and_debug_lines() {
    let parsed = parse_hash_params("#map=my%20map&lvl=5&bad&empty=");
    assert_eq!(
        parsed,
        Some(vec![
            ("map".to_owned(), HashValue::Text("my map".to_owned())),
            ("lvl".to_owned(), HashValue::Number(5.0)),
            ("empty".to_owned(), HashValue::Number(0.0)),
        ])
    );

    assert_eq!(parse_hash_params("#first=1&bad=%ed%a0%80"), None);
    assert_eq!(
        parse_hash_params("#__proto__=one&a=2&a=3"),
        Some(vec![("a".to_owned(), HashValue::Number(3.0))])
    );
    let mut stats = BenchmarkStats::default();
    stats.reset();
    for _ in 0..211 {
        stats.record_render(2.0);
    }
    let mut report = None;
    for _ in 0..211 {
        report = stats.record_tick(4.0, (1600.0, 800.0), 0.5);
    }
    assert_eq!(
        report,
        Some((
            "Sending performance report: [4,2,\"800x400\"]".to_owned(),
            "[4,2,\"800x400\"]".to_owned(),
        ))
    );
    assert!(stats.counters.is_none());

    let mut next_eta = 0.0;
    let first = loading_progress(50.0, 100.0, 0.0, 2000.0, &mut next_eta);
    assert_eq!(first.percent, 50.0);
    assert_eq!(first.eta_text.as_deref(), Some("2 seconds"));
    assert_eq!(next_eta, 2500.0);

    let mut long_eta = 0.0;
    let minute = loading_progress(1.0, 62.0, 0.0, 2000.0, &mut long_eta);
    assert_eq!(minute.eta_text.as_deref(), Some("2 minutes 2 seconds"));

    let mut debug = DebugLines::default();
    debug.add(
        true,
        100.0,
        (0.0, 0.0),
        (10.0, 10.0),
        50.0,
        DEFAULT_DEBUG_LINE_COLOR,
    );
    debug.add(
        false,
        100.0,
        (0.0, 0.0),
        (10.0, 10.0),
        50.0,
        DEFAULT_DEBUG_LINE_COLOR,
    );
    assert_eq!(debug.lines.len(), 1);
    debug.prune(150.0);
    assert_eq!(debug.lines.len(), 1);
    debug.prune(151.0);
    assert!(debug.lines.is_empty());

    assert!(!should_prevent_context_menu("INPUT"));
    assert!(!should_prevent_context_menu("TEXTAREA"));
    assert!(should_prevent_context_menu("CANVAS"));
    assert!(!image_smoothing_enabled(0.0));
    assert!(image_smoothing_enabled(2.0));
}

#[test]
fn page_input_shortcuts_debug_teleport_and_focus_match_original() {
    use pb2_game::atom::World;
    use pb2_game::contact::Player;
    use pb2_game::main_timeline::FrameLabel;
    use pb2_game::page::input::{
        MenuKeyContext, PageKeyAction, debug_teleport_local_player, focus_change,
        page_key_shortcuts, should_prevent_mouse_down_default, should_prevent_mouse_up_default,
    };
    use pb2_game::page::stage_api::StageEventId;

    let settings_esc = page_key_shortcuts(
        27,
        Some("KeyP"),
        MenuKeyContext {
            label: Some(FrameLabel::Campaign),
            is_settings_open: true,
            ..MenuKeyContext::default()
        },
    );
    assert_eq!(
        settings_esc,
        vec![
            PageKeyAction::UpdateGlobalVolume,
            PageKeyAction::ClickSettingsClose,
        ]
    );

    let camp_space = page_key_shortcuts(
        32,
        None,
        MenuKeyContext {
            label: Some(FrameLabel::Campaign),
            is_camp_score_visible: true,
            ..MenuKeyContext::default()
        },
    );
    assert_eq!(camp_space, vec![PageKeyAction::DismissCampScore]);

    let tab = page_key_shortcuts(9, None, MenuKeyContext::default());
    assert_eq!(tab, vec![PageKeyAction::PreventDefault]);

    assert!(should_prevent_mouse_down_default(true, false));
    assert!(!should_prevent_mouse_down_default(true, true));
    assert!(should_prevent_mouse_up_default(1));
    assert!(!should_prevent_mouse_up_default(2));

    let focused = focus_change(true);
    assert!(focused.hide_dropdown);
    assert_eq!(focused.stage_event, StageEventId::Activate);
    assert!(focused.update_global_volume);
    assert_eq!(focus_change(false).stage_event, StageEventId::Deactivate);

    let state = State {
        main_debug_mode: true,
        mp_myid: 0.0,
        ..State::default()
    };
    let mut world = World::default();
    world.atoms.ax = vec![10.0; 8];
    world.atoms.ay = vec![20.0; 8];
    let player = Player {
        b_body: Some(0.0),
        b_toe: Some(1.0),
        b_arm1: Some(2.0),
        b_arm2: Some(3.0),
        b_leg1: Some(4.0),
        b_leg2: Some(5.0),
        b_head_start: Some(6.0),
        b_head_end: Some(7.0),
        position_horizontal: 15.0,
        position_vertical: 25.0,
        tarx: 110.0,
        tary: 70.0,
        ..Player::default()
    };
    world.mens.push(player);

    assert!(!debug_teleport_local_player(&state, &mut world, false, 2));
    assert!(debug_teleport_local_player(&state, &mut world, true, 2));
    assert_eq!(world.atoms.ax, vec![110.0; 8]);
    assert_eq!(world.atoms.ay, vec![70.0; 8]);
    assert_eq!(world.mens[0].position_horizontal, 115.0);
    assert_eq!(world.mens[0].position_vertical, 75.0);
}

impl pb2_game::page::PageHost for ScanClock {
    fn date_now(&mut self) -> f64 {
        NetworkClock::date_now(self)
    }
    fn timer_now(&mut self) -> f64 {
        self.now
    }
    fn supply(&mut self, _state: &mut State) {}
    fn frame_handler_starts(&mut self, _game: &pb2_game::page::Game) {}
    fn frame_handler_ended(&mut self, _events: Events) {}
    fn draw(&mut self, _game: &pb2_game::page::Game, _time: f64) {}
}

/// A loaded page runs the guard after a due tick, never during an
/// intervening drawing, and uses the live view rather than its snapshot.
#[test]
fn dispatch_scans_the_loaded_window_after_the_tick() -> Result<(), String> {
    use pb2_game::page::main_loop::{render_frame, tick_frame};
    use pb2_game::page::{Page, PageAction};
    use std::sync::Arc;
    let mut page = Page::default();
    page.game.state.unlimited_screen_refresh_rate = true;
    let mut host = ScanClock::at(0.0);
    page.window_loaded(
        "https://example.test/".into(),
        "example.test",
        true,
        Arc::new(MockView::clean()),
        &mut host,
    );
    let window = page.window.as_mut().ok_or("window did not load")?;
    let mut changed = MockView::clean();
    changed.changed_reference = Some((WatchedReference::SkinModel, 999));
    window.view = Arc::new(changed);
    let mut host = ScanClock::at(500.0);
    render_frame(&mut page, &mut host).map_err(|stop| format!("{stop:?}"))?;
    assert!(page.actions.is_empty());
    assert_eq!(page.main_loop.next_network, 516.0);
    tick_frame(&mut page, &mut host).map_err(|stop| format!("{stop:?}"))?;
    assert_eq!(
        page.actions,
        vec![PageAction::Integrity(GuardAction::ReloadAfter(300.0))]
    );
    assert_eq!(page.guard.last_scan, f64::INFINITY);
    Ok(())
}

#[test]
fn a_missing_watched_function_and_invalid_login_throw_at_the_read() {
    let mut guard = PageGuard::default();
    let mut view = MockView::clean();
    guard.on_load(true, &view, 0.0);
    let mut state = State::default();
    state.main_timeline.load_input.login_name = "界".into();
    let mut level = Level::default();
    let mut events = Events::default();
    let mut clock = ScanClock::at(500.0);
    assert_eq!(
        guard.scan(&mut state, &mut level, &mut events, "", &view, &mut clock),
        Err(pb2_game::site::Site::GuardLogin)
    );
    assert_eq!(guard.is_live_site, Some(false));
    view.global_functions.clear();
    assert_eq!(
        guard.scan(&mut state, &mut level, &mut events, "", &view, &mut clock),
        Err(pb2_game::site::Site::GuardFunction)
    );
    assert!(state.multiplayer.message_log.is_empty());
}

#[test]
fn locked_pointer_scales_motion_before_limiting_to_the_body() {
    use pb2_game::page::Page;
    use pb2_game::page::input::{PointerMotion, pointer_motion, pointer_move, resize};
    let mut page = Page::default();
    resize(&mut page, 1375.0, 1375.0);
    page.settings.lock_cursor = 2.0;
    page.settings.cursor_sensitivity = 3.0;
    pointer_move(&mut page, 5.0, 6.0);
    let motion = PointerMotion::Locked {
        movement: (4.0, -2.0),
        body_size: (20.0, 30.0),
    };
    pointer_motion(&mut page, motion);
    assert_eq!(page.pointer.page_position, (11.0, 3.0));
    assert_eq!(page.pointer.stage_mouse, (0.0, 0.0));
    page.settings.lock_cursor = 1.0;
    pointer_motion(&mut page, motion);
    assert_eq!(page.pointer.page_position, (20.0, 0.0));
}

#[test]
fn window_keyboard_uses_the_physical_code_before_tab_prevention() -> Result<(), String> {
    use pb2_game::chat_input::KeyPress;
    use pb2_game::page::input::{PageKeyAction, keyboard_event};
    use pb2_game::page::{Page, PageAction};
    let mut page = Page::default();
    page.game.state.mp_myid = 0.0;
    page.game
        .world
        .mens
        .push(pb2_game::contact::Player::default());
    let mut host = ScanClock::at(0.0);
    page.window_loaded(
        "https://example.test/".into(),
        "example.test",
        true,
        std::sync::Arc::new(MockView::clean()),
        &mut host,
    );
    keyboard_event(&mut page, &mut host, &KeyPress::code(9), Some("KeyP"))
        .map_err(|stop| format!("{stop:?}"))?;
    assert_eq!(
        page.actions,
        vec![
            PageAction::Keyboard(PageKeyAction::UpdateGlobalVolume),
            PageAction::Keyboard(PageKeyAction::PreventDefault)
        ]
    );
    Ok(())
}

#[test]
fn pointer_events_keep_the_order_of_default_prevention_and_stage_focus() -> Result<(), String> {
    use pb2_game::page::Page;
    use pb2_game::page::input::{
        MousePress, PointerAction, wheel, window_mouse_down, window_mouse_up,
    };
    use pb2_game::page::stage_api::StageEventId;
    let mut page = Page::default();
    page.settings.lock_cursor = 1.0;
    let mut actions = Vec::new();
    let press = MousePress {
        target_is_body: true,
        ..MousePress::default()
    };
    window_mouse_down(&mut page, press, false, |_, action| actions.push(action))
        .map_err(|stop| format!("{stop:?}"))?;
    window_mouse_up(&mut page, 1, |_, action| actions.push(action));
    wheel(&mut page, |_, action| actions.push(action));
    assert_eq!(
        actions,
        vec![
            PointerAction::ResumeAudio,
            PointerAction::UpdateFullscreen,
            PointerAction::UpdatePointerLock,
            PointerAction::PreventDefault,
            PointerAction::DisablePrevention,
            PointerAction::Stage(StageEventId::MouseDown),
            PointerAction::FocusReleaseTarget,
            PointerAction::Stage(StageEventId::MouseUp),
            PointerAction::Stage(StageEventId::MouseUpAnywhere),
            PointerAction::Stage(StageEventId::Click),
            PointerAction::PreventDefault,
            PointerAction::PreventDefault,
            PointerAction::Stage(StageEventId::MouseWheel),
        ]
    );
    Ok(())
}

#[test]
fn startup_waits_for_both_resources_and_stops_at_the_first_missing_screen() -> Result<(), String> {
    use pb2_game::main_timeline::FrameLabel;
    use pb2_game::page::startup::{Loading, ResourceGroup, StartupAction};
    use pb2_game::page::{Page, PageStop};
    let mut host = ScanClock::at(100.0);
    let mut page = Page::default();
    let mut actions = Vec::new();
    let mut loading = Loading::begin(&mut page, &mut host, |action| actions.push(action));
    assert_eq!(
        actions,
        vec![
            StartupAction::InitializeMultiplayer,
            StartupAction::StartIndicator(32.0),
            StartupAction::Load(ResourceGroup::Library),
            StartupAction::Load(ResourceGroup::SpriteSheets),
        ]
    );
    actions.clear();
    let size = (800.0, 400.0);
    for _ in 0..2 {
        loading
            .loaded(
                ResourceGroup::SpriteSheets,
                &mut page,
                &mut host,
                size,
                |action| actions.push(action),
            )
            .map_err(|stop| format!("{stop:?}"))?;
    }
    assert!(actions.is_empty());
    assert_eq!(
        loading
            .progress(1.0, 2.0, 1200.0)
            .map(|progress| progress.percent),
        Some(50.0)
    );
    let result = loading.loaded(
        ResourceGroup::Library,
        &mut page,
        &mut host,
        size,
        |action| actions.push(action),
    );
    assert!(matches!(
        result,
        Err(PageStop::FrameChange(FrameLabel::Startup, _))
    ));
    assert_eq!(page.layout.inner_size, size);
    assert_eq!(page.main_loop.catch_up_due, Some(175.0));
    assert_eq!(actions.first(), Some(&StartupAction::RemoveIndicator));
    assert!(actions.ends_with(&[StartupAction::SetHash("🕹"), StartupAction::BindHashChange]));
    assert_eq!(loading.progress(2.0, 2.0, 1500.0), None);
    Ok(())
}
