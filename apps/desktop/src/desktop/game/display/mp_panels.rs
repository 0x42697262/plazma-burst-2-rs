//! Multiplayer in-match overlay panels: the sticker picker, the
//! scoreboard (`Tab`), and the multiplayer action logs panel (`View logs`).
use crate::desktop::game::display::sheets::SpriteSheets;
use crate::desktop::game::display::text::field::{Align, STICKER_WIDTHS};
use crate::desktop::game::display::ui_widgets::{
    ButtonState, ButtonStyle, COLOR_TITLE, COLOR_WHITE, PanelStyle, UiFont, UiText,
    button_box_clip, captioned_button_clip, label_baseline, panel_clip, scroll_container_clips,
    solid_rect, text_clip,
};
use crate::desktop::game::display::{Clip, DrawImage};
use pb2_game::page::Game;
use std::collections::BTreeMap;

/// Sprite sheet part of the scoreboard row action buttons (`herolist icons`).
pub(crate) const HEROLIST_ICONS_PART: &str = "herolist icons";

/// Sticker picker origin `(12, 368)`.
const STICKER_ORIGIN: (f64, f64) = (12.0, 368.0);

/// Sticker picker layout metrics: `(width_div, pad, spacing, max_x, row_step)`.
const STICKER_METRICS: (f64, f64, f64, f64, f64) = (4.0, 10.0, 5.0, 790.0, 32.0);

/// Sticker sprite offset inside each slot `(5, -32)`.
const STICKER_SPRITE_OFFSET: (f64, f64) = (5.0, -32.0);

/// Scoreboard panel origin `(110, 80)` and outer rectangle `(0, -9, 580, 270)`.
const SCOREBOARD_ORIGIN: (f64, f64) = (110.0, 80.0);
const SCOREBOARD_RECT: (f64, f64, f64, f64) = (0.0, -9.0, 580.0, 270.0);

/// Scoreboard outer fill (`#0E2236cc`).
const SCOREBOARD_FILL: [u8; 4] = [0x0E, 0x22, 0x36, 0xCC];

/// Scoreboard inner list box `(14, 14, 552, 175)` and fill (`#00000080`).
const SCOREBOARD_LIST_BOX: (f64, f64, f64, f64) = (14.0, 14.0, 552.0, 175.0);
const SCOREBOARD_LIST_FILL: [u8; 4] = [0x00, 0x00, 0x00, 0x80];

/// Scoreboard scroll container origin `(17, 17)` and size `(538, 169)`.
const SCOREBOARD_SCROLL_ORIGIN: (f64, f64) = (17.0, 17.0);
const SCOREBOARD_SCROLL_SIZE: (f64, f64) = (538.0, 169.0);

/// Scoreboard text size (`10`) and footer label color (`#FFFFFFB0`).
const SCOREBOARD_FONT_SIZE: f64 = 10.0;
const SCOREBOARD_MUTED: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xB0];

/// Scoreboard header row vertical coordinate (`6 - 2 = 4`).
const SCOREBOARD_HEADER_Y: f64 = 4.0;

/// Scoreboard header horizontal columns `(Name, Team, Score, Deaths, Ping)`.
const SCOREBOARD_HEADER_X: [f64; 5] = [21.0, 359.0, 442.0, 501.0, 543.0];

/// Scoreboard footer vertical rows (`6 + 197, 6 + 217, 6 + 237`).
const SCOREBOARD_FOOTER_Y: [f64; 3] = [203.0, 223.0, 243.0];

/// Scoreboard footer label columns `(left, middle, right)`.
const SCOREBOARD_FOOTER_LABEL_X: [f64; 3] = [86.0, 325.0, 470.0];

/// Scoreboard footer value columns `(left, middle, right)`.
const SCOREBOARD_FOOTER_VALUE_X: [f64; 3] = [93.0, 332.0, 477.0];

/// Scoreboard row vertical step (`20`), background offset `-2`, size `(535, 19)`.
const SCOREBOARD_ROW_STEP: f64 = 20.0;
const SCOREBOARD_ROW_BG: ((f64, f64), (f64, f64)) = ((0.0, -2.0), (535.0, 19.0));

/// Scoreboard row text baseline origin (`8.5`) and column x coordinates.
const SCOREBOARD_ROW_TEXT_Y: f64 = 8.5;
const SCOREBOARD_ROW_COLS: [f64; 5] = [10.0, 343.0, 426.0, 485.0, 527.0];

/// Scoreboard row action icon layout: start x (`160 - 19 * 3.5 + 75 = 168.5`),
/// step `19`, y `0.5`, size `16`, multipliers for frames 1..=5.
const ROW_ICON_START_X: f64 = 168.5;
const ROW_ICON_STEP: f64 = 19.0;
const ROW_ICON_Y: f64 = 0.5;
const ROW_ICON_SIZE: f64 = 16.0;
const ROW_ICON_MULTIPLIERS: [f64; 5] = [0.0, 2.5, 1.0, 4.0, 5.0];

/// Maximum characters displayed for a scoreboard player name before `...`.
const SCOREBOARD_NAME_LIMIT: usize = 26;

/// Ellipsis length subtracted when truncating a scoreboard name.
const ELLIPSIS_LEN: usize = 3;

/// Seconds per minute and per hour for match elapsed time formatting.
const SECONDS_PER_MINUTE: u64 = 60;
const SECONDS_PER_HOUR: u64 = 3600;
const MILLIS_PER_SECOND: f64 = 1000.0;
const KDR_SCALE: f64 = 100.0;
const ROUND_HALF: f64 = 0.5;

/// Team names for indices 0..=7.
const TEAM_NAMES: [&str; 8] = [
    "Alpha", "Beta", "Gamma", "Delta", "Zeta", "Lambda", "Sigma", "Omega",
];

/// Co-op match mode id (`MP.GAMEMODE_COOP = 2`).
const GAMEMODE_COOP: f64 = 2.0;

/// Deathmatch mode id (`MP.GAMEMODE_DM = 1`).
const GAMEMODE_DM: f64 = 1.0;

/// Logs panel position `(10, 40)` and size `(780, 320)`.
const LOGS_PANEL_ORIGIN: (f64, f64) = (10.0, 40.0);
const LOGS_PANEL_SIZE: (f64, f64) = (780.0, 320.0);

/// Logs title position `(390, 16)` and font size `10`.
const LOGS_TITLE_PLACE: (f64, f64) = (390.0, 16.0);
const LOGS_TITLE_SIZE: f64 = 10.0;

/// Logs scroll box origin `(10, 20)` and size `(752, 260)`.
const LOGS_SCROLL_ORIGIN: (f64, f64) = (10.0, 20.0);
const LOGS_SCROLL_SIZE: (f64, f64) = (752.0, 260.0);

/// Logs line font size (`7`), start y (`4`), line step (`8`), entry gap (`2`).
const LOGS_LINE_SIZE: f64 = 7.0;
const LOGS_START_OFFSET: f64 = 4.0;
const LOGS_LINE_STEP: f64 = 8.0;
const LOGS_ENTRY_GAP: f64 = 2.0;

/// Logs bottom button layout: `(width, height, padding, y)` and captions.
const LOGS_BUTTON_LAYOUT: (f64, f64, f64, f64) = (180.0, 20.0, 10.0, 290.0);
const LOGS_BUTTON_TEXT_COLOR: [u8; 4] = [0x89, 0xD0, 0xFF, 0xFF];
const LOGS_BUTTON_FONT_SIZE: f64 = 12.0;
const LOGS_BUTTON_CAPTIONS: [&str; 4] = ["Close", "Clear", "Open in new tab", "Update"];

/// One formatted line in the multiplayer action logs panel.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LogLine {
    /// Text rendered on this line.
    pub(crate) text: String,
    /// RGBA color (`#FFFFFF`, `#FFFFFF55`, `#FFFF0066`, or `#FF0000`).
    pub(crate) color: [u8; 4],
    /// Vertical advance after this line (`8` wrapped, `10` end of entry, `20` repeat summary).
    pub(crate) advance: f64,
}

impl LogLine {
    /// Create a log line whose vertical advance follows `MPLogs` spacing.
    #[cfg(test)]
    pub(crate) fn with_advance(text: String, color: [u8; 4], advance: f64) -> Self {
        Self {
            text,
            color,
            advance,
        }
    }
}

/// Display-side state for the multiplayer panels (scoreboard and logs).
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct MpPanelState {
    /// Game name (`f1`), map id (`f2`), server name (`f3`) shown in the scoreboard footer.
    pub(crate) footer_meta: [String; 3],
    /// Scroll offset (`scroll_y <= 0`) of the scoreboard player list.
    pub(crate) scoreboard_scroll: f64,
    /// Per-slot faded row opacities (`herolist_items[i].alpha`).
    pub(crate) row_alphas: Vec<f64>,
    /// Formatted header timestamp text inside `Multiplayer action logs ( ... )`.
    pub(crate) logs_timestamp: String,
    /// Pre-formatted lines currently displayed in the logs panel.
    pub(crate) log_lines: Vec<LogLine>,
    /// Scroll offset (`scroll_y <= 0`) of the logs panel.
    pub(crate) logs_scroll: f64,
}

/// Formatted fields of one scoreboard row.
struct RowData {
    /// Slot index in `mens` / `hero`.
    slot: usize,
    /// Sort key (`state.hero[slot].order`).
    order: f64,
    /// Row opacity (`state.hero[slot].alpha`).
    alpha: f64,
    /// Whether an active player occupies this row.
    is_active: bool,
    /// Background highlight state (Idle = other, Hover = local, Active = teammate).
    highlight: ButtonState,
    /// Column texts `[name, team, score, deaths, ping]`.
    columns: [String; 5],
}

/// Sticker picker overlay (`sticker_panel` at `(12, 368)`).
pub(crate) fn sticker_picker_clip(game: &Game, sheets: &SpriteSheets) -> Option<Clip> {
    if game.state.main_timeline.sticker_panel != Some(true) {
        return None;
    }
    let sticker_part = sheets.loaded(crate::desktop::game::display::hud::STICKERS_PART);
    let (width_div, pad, spacing, max_x, row_step) = STICKER_METRICS;
    let (offset_horizontal, offset_vertical) = STICKER_SPRITE_OFFSET;
    let mut cursor_x = 0.0;
    let mut cursor_y = 0.0;
    let mut children = Vec::with_capacity(STICKER_WIDTHS.len());
    for (index, raw_width) in STICKER_WIDTHS.iter().enumerate() {
        let frame = f64::from(u32::try_from(index + 1).unwrap_or(1));
        let width = *raw_width / width_div + pad;
        if cursor_x + width + spacing > max_x {
            cursor_y -= row_step;
            cursor_x = 0.0;
        }
        let graphics = sticker_part.and_then(|part| part.frame_graphics(frame, 1.0));
        children.push(Clip {
            horizontal: cursor_x + offset_horizontal,
            vertical: offset_vertical + cursor_y,
            graphics,
            ..Clip::default()
        });
        cursor_x += width + spacing;
    }
    Some(Clip {
        horizontal: STICKER_ORIGIN.0,
        vertical: STICKER_ORIGIN.1,
        children,
        ..Clip::default()
    })
}

/// Team label string for team index `team`.
fn team_name(team: f64) -> String {
    if let Some(index) = pb2_game::atom::slot(team)
        && let Some(named) = TEAM_NAMES.get(index)
    {
        return String::from(*named);
    }
    format!(
        "Team {}",
        pb2_game::number_text::number_to_string(team + 1.0)
    )
}

/// Truncate a player name with `...` when `name + suffix` exceeds 26 chars.
fn truncate_name(name: &str, suffix: &str) -> String {
    let mut combined = String::from(name);
    combined.push_str(suffix);
    let total_chars = combined.chars().count();
    if total_chars <= SCOREBOARD_NAME_LIMIT {
        return combined;
    }
    let name_chars = name.chars().count();
    let trim = total_chars - SCOREBOARD_NAME_LIMIT + ELLIPSIS_LEN;
    let keep = name_chars.saturating_sub(trim);
    let mut shortened: String = name.chars().take(keep).collect();
    shortened.push_str("...");
    shortened.push_str(suffix);
    shortened
}

/// Format elapsed match seconds as `HH:MM:SS`.
fn format_elapsed(seconds: u64) -> String {
    let hours = seconds / SECONDS_PER_HOUR;
    let minutes = (seconds / SECONDS_PER_MINUTE) % SECONDS_PER_MINUTE;
    let remainder = seconds % SECONDS_PER_MINUTE;
    format!("{hours:02}:{minutes:02}:{remainder:02}")
}

/// Highlight state for an active scoreboard row.
fn row_highlight(is_same_team: bool, is_local: bool, details_allowed: bool) -> ButtonState {
    match (details_allowed, is_same_team, is_local) {
        (true, true, true) => ButtonState::Hover,
        (true, true, false) => ButtonState::Active,
        _ => ButtonState::Idle,
    }
}

/// Format an active character row's five columns and highlight state.
#[expect(
    clippy::float_cmp,
    reason = "The original compares game modes and team indices exactly"
)]
fn character_row(
    game: &Game,
    slot_index: usize,
    player: &pb2_game::contact::Player,
    info: &pb2_game::map_load::character::CharacterRecord,
    local_slot: Option<usize>,
    local_team: Option<f64>,
) -> ([String; 5], ButtonState) {
    let state = &game.state;
    let details_allowed = state.mp_allow_leaderboard_details;
    let suffix = if player.hea <= 0.0 && state.game_mode == GAMEMODE_COOP && details_allowed {
        " [ dead ]"
    } else {
        ""
    };
    let name = truncate_name(&info.nickname, suffix);
    let team = if state.game_mode == GAMEMODE_DM || !details_allowed {
        String::new()
    } else {
        team_name(player.team)
    };
    let score = if details_allowed {
        pb2_game::number_text::number_to_string(info.kills)
    } else {
        String::from("-")
    };
    let deaths = if details_allowed {
        pb2_game::number_text::number_to_string(info.deaths)
    } else {
        String::from("-")
    };
    let ping = pb2_game::number_text::number_to_string(player.ping);
    let is_same_team = local_team.is_some_and(|mine| player.team == mine);
    let highlight = row_highlight(
        is_same_team,
        local_slot == Some(slot_index),
        details_allowed,
    );
    ([name, team, score, deaths, ping], highlight)
}

/// Format a stand-in spectator row's five columns.
fn stand_in_row(
    entry: &pb2_game::placeholder_player::PlaceholderPlayer,
) -> ([String; 5], ButtonState) {
    let nickname = match entry.get(pb2_game::placeholder_player::NICKNAME_KEY) {
        Some(pb2_game::map_load::first_pass::skin_properties::SkinValue::Text(text)) => text,
        _ => String::new(),
    };
    let team_value = entry
        .get(pb2_game::placeholder_player::TEAM_KEY)
        .map_or(0.0, |value| value.to_number());
    let name = truncate_name(&nickname, "");
    let team = team_name(team_value);
    (
        [name, team, String::new(), String::new(), String::new()],
        ButtonState::Idle,
    )
}

/// Format an empty or spectator slot row's five columns.
fn empty_row(slot_number: f64, players_max: f64) -> ([String; 5], ButtonState) {
    let empty_label = if slot_number < players_max {
        "Empty"
    } else {
        "Spectator slot"
    };
    (
        [
            String::from(empty_label),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
        ],
        ButtonState::Idle,
    )
}

/// Format kill/death ratio rounded to 2 decimals, or infinity when deaths == 0.
fn format_kdr(record: &pb2_game::map_load::character::CharacterRecord) -> String {
    if record.deaths > 0.0 {
        let ratio = ((record.kills / record.deaths * KDR_SCALE) + ROUND_HALF).floor() / KDR_SCALE;
        pb2_game::number_text::number_to_string(ratio)
    } else {
        String::from("\u{221e}")
    }
}

/// First non-empty string among `candidates`, or `"?"`.
fn first_non_empty(candidates: &[&str]) -> String {
    for candidate in candidates {
        if !candidate.is_empty() {
            return String::from(*candidate);
        }
    }
    String::from("?")
}

/// Build sorted scoreboard rows from `game`.
fn collect_scoreboard_rows(game: &Game) -> (Vec<RowData>, usize) {
    let state = &game.state;
    let slots_total = pb2_game::atom::slot(state.slots_total).unwrap_or(0);
    let players_max = state
        .multiplayer
        .match_details
        .as_ref()
        .map_or(0.0, pb2_game::multiplayer::MatchDetails::players_max);
    let local_slot = pb2_game::atom::slot(state.mp_myid);
    let local_team = local_slot
        .and_then(|slot| game.world.mens.get(slot))
        .map(|player| player.team);
    let placeholders = &state.main_timeline.level_start.placeholder_players;
    let mut active_players = 0_usize;
    let mut rows = Vec::with_capacity(slots_total);
    for slot_index in 0..slots_total {
        let slot_number = f64::from(u32::try_from(slot_index).unwrap_or(0));
        let row_state = state.hero.get(slot_index);
        let order = row_state.map_or(0.0, |entry| entry.order.to_number());
        let alpha = row_state.map_or(1.0, |entry| entry.alpha);
        let stand_in = placeholders.get(slot_index).and_then(Option::as_ref);
        let character = game.world.mens.get(slot_index);
        let record = game.level.characters.get(slot_index);
        let is_stand_in_active = stand_in.is_some_and(|entry| {
            entry.is_player() && entry.truth(pb2_game::placeholder_player::IO_KEY)
        });
        let is_char_active = character.is_some_and(|entry| entry.io && entry.isplayer);
        let is_active = is_stand_in_active || is_char_active;
        if is_active {
            active_players += 1;
        }
        let (columns, highlight) = match (
            stand_in.filter(|_| is_stand_in_active),
            character.filter(|_| is_char_active),
            record,
        ) {
            (Some(entry), _, _) => stand_in_row(entry),
            (None, Some(player), Some(info)) => {
                character_row(game, slot_index, player, info, local_slot, local_team)
            }
            _ => empty_row(slot_number, players_max),
        };
        rows.push(RowData {
            slot: slot_index,
            order,
            alpha,
            is_active,
            highlight,
            columns,
        });
    }
    rows.sort_by(|left, right| {
        right
            .order
            .total_cmp(&left.order)
            .then_with(|| left.slot.cmp(&right.slot))
    });
    (rows, active_players)
}

/// Build the 7 footer value strings `[f1..f7]` for the scoreboard.
fn scoreboard_footer_values(
    game: &Game,
    panel: &MpPanelState,
    active_players: usize,
    clock: f64,
) -> [String; 7] {
    let state = &game.state;
    let details = state.multiplayer.match_details.as_ref();
    let players_max = details.map_or(0.0, pb2_game::multiplayer::MatchDetails::players_max);
    let players_text = format!(
        "{active_players} / {}",
        pb2_game::number_text::number_to_string(players_max)
    );
    let kdr_text = pb2_game::atom::slot(state.mp_myid)
        .and_then(|slot| game.level.characters.get(slot))
        .map_or_else(|| String::from("\u{221e}"), format_kdr);
    let elapsed_millis = (clock - state.main_timeline.level_start.time_played_multi).max(0.0);
    let elapsed_seconds =
        num_traits::ToPrimitive::to_u64(&(elapsed_millis / MILLIS_PER_SECOND).floor()).unwrap_or(0);
    let owner = match details.map(|found| found.get("match_owner_login")) {
        Some(pb2_game::map_load::first_pass::skin_properties::SkinValue::Text(text)) => {
            text.clone()
        }
        _ => String::new(),
    };
    let [game_name, map_id, server_name] = &panel.footer_meta;
    [
        first_non_empty(&[game_name]),
        first_non_empty(&[map_id, &state.map_id]),
        first_non_empty(&[server_name]),
        players_text,
        kdr_text,
        format_elapsed(elapsed_seconds),
        owner,
    ]
}

/// UI texts needed by the scoreboard when visible.
pub(crate) fn scoreboard_texts(game: &Game, panel: &MpPanelState, clock: f64) -> Vec<UiText> {
    if !game.state.frame_close.panel_shown {
        return Vec::new();
    }
    let mut keys = Vec::new();
    let headers = [
        ("Name", Align::Left),
        ("Team", Align::Center),
        ("Score", Align::Right),
        ("Deaths", Align::Right),
        ("Ping", Align::Right),
    ];
    for (caption, align) in headers {
        keys.push(UiText::html(
            caption,
            UiFont::Mono,
            SCOREBOARD_FONT_SIZE,
            align,
            COLOR_WHITE,
        ));
    }
    let footer_labels = [
        "Game Name:",
        "Map ID:",
        "Server:",
        "Players:",
        "K/D Ratio:",
        "Time Played:",
        "Match Owner:",
    ];
    for caption in footer_labels {
        keys.push(UiText::html(
            caption,
            UiFont::Mono,
            SCOREBOARD_FONT_SIZE,
            Align::Right,
            SCOREBOARD_MUTED,
        ));
    }
    let (rows, active_players) = collect_scoreboard_rows(game);
    for value in scoreboard_footer_values(game, panel, active_players, clock) {
        keys.push(UiText::html(
            value,
            UiFont::Mono,
            SCOREBOARD_FONT_SIZE,
            Align::Left,
            COLOR_WHITE,
        ));
    }
    let row_aligns = [
        Align::Left,
        Align::Center,
        Align::Right,
        Align::Right,
        Align::Right,
    ];
    for row in &rows {
        for (column_index, value) in row.columns.iter().enumerate() {
            if !value.is_empty() {
                let align = row_aligns.get(column_index).copied().unwrap_or(Align::Left);
                keys.push(UiText::html(
                    value.clone(),
                    UiFont::Mono,
                    SCOREBOARD_FONT_SIZE,
                    align,
                    COLOR_WHITE,
                ));
            }
        }
    }
    keys
}

/// Scoreboard panel clip (`herolist` at `(110, 80)`).
pub(crate) fn scoreboard_clip(
    game: &Game,
    panel: &MpPanelState,
    clock: f64,
    texts: &BTreeMap<UiText, DrawImage>,
    sheets: &SpriteSheets,
) -> Option<Clip> {
    if !game.state.frame_close.panel_shown {
        return None;
    }
    let mut children = Vec::new();
    let headers = [
        ("Name", Align::Left),
        ("Team", Align::Center),
        ("Score", Align::Right),
        ("Deaths", Align::Right),
        ("Ping", Align::Right),
    ];
    let header_baseline = label_baseline(SCOREBOARD_HEADER_Y, SCOREBOARD_FONT_SIZE);
    for ((caption, align), column_x) in headers.iter().zip(SCOREBOARD_HEADER_X) {
        let key = UiText::html(
            *caption,
            UiFont::Mono,
            SCOREBOARD_FONT_SIZE,
            *align,
            COLOR_WHITE,
        );
        children.push(text_clip((column_x, header_baseline), 1.0, &key, texts));
    }
    let footer_specs = [
        ("Game Name:", 0, 0),
        ("Map ID:", 0, 1),
        ("Server:", 0, 2),
        ("Players:", 1, 0),
        ("K/D Ratio:", 1, 1),
        ("Time Played:", 1, 2),
        ("Match Owner:", 2, 0),
    ];
    for (caption, col, row) in footer_specs {
        let key = UiText::html(
            caption,
            UiFont::Mono,
            SCOREBOARD_FONT_SIZE,
            Align::Right,
            SCOREBOARD_MUTED,
        );
        let row_y = SCOREBOARD_FOOTER_Y.get(row).copied().unwrap_or(0.0);
        let col_x = SCOREBOARD_FOOTER_LABEL_X.get(col).copied().unwrap_or(0.0);
        let baseline = label_baseline(row_y, SCOREBOARD_FONT_SIZE);
        children.push(text_clip((col_x, baseline), 1.0, &key, texts));
    }
    let (rows, active_players) = collect_scoreboard_rows(game);
    let values = scoreboard_footer_values(game, panel, active_players, clock);
    for (value, (_, col, row)) in values.iter().zip(footer_specs) {
        let key = UiText::html(
            value.clone(),
            UiFont::Mono,
            SCOREBOARD_FONT_SIZE,
            Align::Left,
            COLOR_WHITE,
        );
        let row_y = SCOREBOARD_FOOTER_Y.get(row).copied().unwrap_or(0.0);
        let col_x = SCOREBOARD_FOOTER_VALUE_X.get(col).copied().unwrap_or(0.0);
        let baseline = label_baseline(row_y, SCOREBOARD_FONT_SIZE);
        children.push(text_clip((col_x, baseline), 1.0, &key, texts));
    }
    children.push(solid_rect(SCOREBOARD_LIST_BOX, SCOREBOARD_LIST_FILL));

    let row_aligns = [
        Align::Left,
        Align::Center,
        Align::Right,
        Align::Right,
        Align::Right,
    ];
    let icons_part = sheets.loaded(HEROLIST_ICONS_PART);
    let row_baseline = label_baseline(SCOREBOARD_ROW_TEXT_Y, SCOREBOARD_FONT_SIZE);
    let mut row_clips = Vec::with_capacity(rows.len());
    for (visual_index, row) in rows.iter().enumerate() {
        let row_y = f64::from(u32::try_from(visual_index).unwrap_or(0)) * SCOREBOARD_ROW_STEP;
        let mut row_children = Vec::new();
        row_children.push(button_box_clip(
            SCOREBOARD_ROW_BG.0,
            SCOREBOARD_ROW_BG.1,
            ButtonStyle::ScoreRow,
            row.highlight,
            Vec::new(),
        ));
        for ((value, align), column_x) in
            row.columns.iter().zip(row_aligns).zip(SCOREBOARD_ROW_COLS)
        {
            if !value.is_empty() {
                let key = UiText::html(
                    value.clone(),
                    UiFont::Mono,
                    SCOREBOARD_FONT_SIZE,
                    align,
                    COLOR_WHITE,
                );
                row_children.push(text_clip((column_x, row_baseline), 1.0, &key, texts));
            }
        }
        if row.is_active {
            for (icon_index, multiplier) in ROW_ICON_MULTIPLIERS.iter().enumerate() {
                let frame = f64::from(u32::try_from(icon_index + 1).unwrap_or(1));
                let icon_child = icons_part
                    .and_then(|part| part.frame_graphics(frame, 1.0))
                    .map(|graphics| Clip {
                        graphics: Some(graphics),
                        ..Clip::default()
                    })
                    .into_iter()
                    .collect();
                row_children.push(button_box_clip(
                    (ROW_ICON_START_X + ROW_ICON_STEP * *multiplier, ROW_ICON_Y),
                    (ROW_ICON_SIZE, ROW_ICON_SIZE),
                    ButtonStyle::Blue,
                    ButtonState::Idle,
                    icon_child,
                ));
            }
        }
        let alpha = panel.row_alphas.get(row.slot).copied().unwrap_or(row.alpha);
        row_clips.push(Clip {
            vertical: row_y,
            alpha,
            children: row_children,
            ..Clip::default()
        });
    }
    let content_height = if rows.is_empty() {
        0.0
    } else {
        f64::from(u32::try_from(rows.len() - 1).unwrap_or(0)) * SCOREBOARD_ROW_STEP
            + SCOREBOARD_ROW_BG.0.1
            + SCOREBOARD_ROW_BG.1.1
    };
    children.extend(scroll_container_clips(
        SCOREBOARD_SCROLL_ORIGIN,
        SCOREBOARD_SCROLL_SIZE,
        panel.scoreboard_scroll,
        content_height,
        row_clips,
    ));
    let outer = solid_rect(SCOREBOARD_RECT, SCOREBOARD_FILL);
    Some(Clip {
        horizontal: SCOREBOARD_ORIGIN.0,
        vertical: SCOREBOARD_ORIGIN.1,
        graphics: outer.graphics,
        children,
        ..Clip::default()
    })
}

/// Formatted title of the multiplayer action logs panel.
fn logs_title(panel: &MpPanelState) -> String {
    if panel.logs_timestamp.is_empty() {
        String::from("?")
    } else {
        format!("Multiplayer action logs ( {} )", panel.logs_timestamp)
    }
}

/// UI texts needed by the multiplayer action logs panel when visible.
pub(crate) fn mp_logs_texts(game: &Game, panel: &MpPanelState) -> Vec<UiText> {
    if game.state.main_timeline.mp_logs_shown != Some(true) {
        return Vec::new();
    }
    let mut keys = Vec::new();
    keys.push(UiText::plain(
        logs_title(panel),
        UiFont::EuropeExt,
        LOGS_TITLE_SIZE,
        Align::Center,
        COLOR_TITLE,
    ));
    for caption in LOGS_BUTTON_CAPTIONS {
        keys.push(UiText::plain(
            caption,
            UiFont::EuropeExt,
            LOGS_BUTTON_FONT_SIZE,
            Align::Center,
            LOGS_BUTTON_TEXT_COLOR,
        ));
    }
    for line in &panel.log_lines {
        keys.push(UiText::plain(
            line.text.clone(),
            UiFont::Mono,
            LOGS_LINE_SIZE,
            Align::Left,
            line.color,
        ));
    }
    keys
}

/// Multiplayer action logs panel clip (`mp_logs` at `(10, 40)`).
pub(crate) fn mp_logs_clip(
    game: &Game,
    panel: &MpPanelState,
    texts: &BTreeMap<UiText, DrawImage>,
) -> Option<Clip> {
    if game.state.main_timeline.mp_logs_shown != Some(true) {
        return None;
    }
    let mut children = Vec::new();
    let title_key = UiText::plain(
        logs_title(panel),
        UiFont::EuropeExt,
        LOGS_TITLE_SIZE,
        Align::Center,
        COLOR_TITLE,
    );
    children.push(text_clip(LOGS_TITLE_PLACE, 1.0, &title_key, texts));

    let mut line_clips = Vec::with_capacity(panel.log_lines.len());
    let mut offset = LOGS_START_OFFSET;
    for line in &panel.log_lines {
        let key = UiText::plain(
            line.text.clone(),
            UiFont::Mono,
            LOGS_LINE_SIZE,
            Align::Left,
            line.color,
        );
        line_clips.push(text_clip(
            (0.0, label_baseline(offset, LOGS_LINE_SIZE)),
            1.0,
            &key,
            texts,
        ));
        let step = if line.advance > 0.0 {
            line.advance
        } else {
            LOGS_LINE_STEP + LOGS_ENTRY_GAP
        };
        offset += step;
    }
    children.extend(scroll_container_clips(
        LOGS_SCROLL_ORIGIN,
        LOGS_SCROLL_SIZE,
        panel.logs_scroll,
        offset,
        line_clips,
    ));

    let (button_width, button_height, padding, button_y) = LOGS_BUTTON_LAYOUT;
    for (index, caption) in LOGS_BUTTON_CAPTIONS.iter().enumerate() {
        let slot = f64::from(u32::try_from(index).unwrap_or(0));
        let button_x = padding + slot * (button_width + padding);
        let key = UiText::plain(
            *caption,
            UiFont::EuropeExt,
            LOGS_BUTTON_FONT_SIZE,
            Align::Center,
            LOGS_BUTTON_TEXT_COLOR,
        );
        children.push(captioned_button_clip(
            (button_x, button_y),
            (button_width, button_height),
            ButtonStyle::Blue,
            ButtonState::Idle,
            &key,
            texts,
        ));
    }

    Some(panel_clip(
        LOGS_PANEL_ORIGIN,
        LOGS_PANEL_SIZE,
        PanelStyle::Window,
        children,
    ))
}
