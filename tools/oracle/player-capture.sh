#!/bin/sh
# Scan, then sample PlayerLogic and its listed callees for a few scenes at one setting.
# Usage: sh tools/oracle/player-capture.sh <absolute new directory> [rate] [mode]
# PB2_SCOPE=physics samples the physics scope instead; PB2_PLAYER_SCENES picks scenes.
# A campaign level (c0a to c41a) plays with no input for PB2_CAMPAIGN_TICKS ticks (60).
set -eu
root=${1:?supply an absolute output directory}
rate=${2:-20}
mode=${3:-full}
case "$root" in /*) ;; *) exit 2 ;; esac
mkdir -p "$root"
export PB2_MAPS="$PWD/maps/test"
export FLASH_SCRIPTS="$PWD/flash"
export PB2_SCOPE="${PB2_SCOPE:-player}"
boot_retry_status=75
attempt_run() {
    output=$1
    shift
    boots=0
    while :; do
        status=0
        timeout 3600 node tools/oracle/whole.ts "$output" "$@" || status=$?
        if test "$status" -eq 0; then return 0; fi
        if test -d "$output"; then mv "$output" "$output.failed-$$-$boots"; fi
        if test "$status" -ne "$boot_retry_status"; then return 1; fi
        boots=$((boots + 1))
        if test "$boots" -ge 10; then return 1; fi
    done
}
scene_run() {
    scene=$1
    map=$2
    sequence=$3
    length=$4
    destination="$root/$rate-$mode/$scene"
    if test -f "$destination/manifest.json" && grep -q '"complete": true' "$destination/manifest.json"; then
        return 0
    fi
    mkdir -p "$root/scan-$rate-$mode" "$root/$rate-$mode"
    plan="$root/scan-$rate-$mode/$scene"
    if ! test -s "$plan/windows.json"; then
        rm -rf "$plan"
        PB2_SNAPSHOTS=scan attempt_run "$plan" "$rate" "$mode" "$length" "$sequence" "$map"
    fi
    PB2_SNAPSHOTS=1 PB2_WINDOW_PLAN="$plan/windows.json" \
        attempt_run "$destination" "$rate" "$mode" "$length" "$sequence" "$map"
    node tools/oracle/check-recording.ts "$destination/$sequence.pb2trace" "$rate" "$mode" "$length" "$sequence" "$map"
}
duration=$((rate * 2))
jumps=$((rate * 3))
if test "$rate" = 60; then jumps=$duration; fi
for scene in ${PB2_PLAYER_SCENES:-floor walk jump limp blade wall}; do
    case "$scene" in
        floor) scene_run floor floor entry 90 ;;
        walk) scene_run walk corridor walk "$duration" ;;
        jump) scene_run jump corridor jump "$jumps" ;;
        limp) scene_run limp limp limp 72 ;;
        blade) scene_run blade blade blade 42 ;;
        wall) scene_run wall wall wall "$duration" ;;
        bot) scene_run bot bot entry 30 ;;
        death) scene_run death death entry $((rate * 4 > 180 ? 180 : rate * 4)) ;;
        gun) scene_run gun gun drop "$duration" ;;
        pool) scene_run pool pool entry $((rate * 9 / 2 > 180 ? 180 : rate * 9 / 2)) ;;
        barrel) scene_run barrel barrel walk "$duration" ;;
        barrel_break) scene_run barrel_break barrel_break blade 42 ;;
        fire | fire_shotgun | fire_gl | fire_rl | fire_plasma | bullet_rail | bullet_water) scene_run "$scene" "$scene" blade 42 ;;
        fire_heal) scene_run fire_heal fire_heal blade 30 ;;
        flare) scene_run flare flare walk "$duration" ;;
        door) scene_run door door entry 40 ;;
        attach) scene_run attach attach entry 40 ;;
        snow) scene_run snow snow walk "$duration" ;;
        variables) scene_run variables variables entry 12 ;;
        models) scene_run models models entry 12 ;;
        properties) scene_run properties properties entry 12 ;;
        positions) scene_run positions positions entry 8 ;;
        gun_moves) scene_run gun_moves gun_moves entry 10 ;;
        revive) scene_run revive revive entry 10 ;;
        decors) scene_run decors decors entry 10 ;;
        values) scene_run values values entry 10 ;;
        looks) scene_run looks looks entry 10 ;;
        arrays) scene_run arrays arrays entry 10 ;;
        gravitator) scene_run gravitator gravitator entry 8 ;;
        hits) scene_run hits hits entry 10 ;;
        sight) scene_run sight sight entry 10 ;;
        nans) scene_run nans nans entry 10 ;;
        traits) scene_run traits traits entry 14 ;;
        sounds) scene_run sounds sounds entry 10 ;;
        controls) scene_run controls controls entry 10 ;;
        held) scene_run held held entry 10 ;;
        kinds) scene_run kinds kinds entry 10 ;;
        menu) scene_run menu corridor menu 40 ;;
        quicksave) scene_run quicksave corridor quicksave 75 ;;
        quicksave_gun) scene_run quicksave_gun gun quicksave 75 ;;
        casual_tab) scene_run casual_tab casual_ally tab 12 ;;
        chat) scene_run chat corridor chat 30 ;;
        page_values) scene_run page_values page_values chat_open 20 ;;
        songs) scene_run songs songs entry 40 ;;
        quicksave_barrel) scene_run quicksave_barrel barrel_break blade_quicksave 60 ;;
        quicksave_gl) scene_run quicksave_gl fire_gl blade_quicksave 60 ;;
        quicksave_vehicle) scene_run quicksave_vehicle quicksave_vehicle drive_quicksave 60 ;;
        songs_none) scene_run songs_none songs_none entry 8 ;;
        next_map) scene_run next_map next_map entry 30 ;;
        spread) scene_run spread spread entry 10 ;;
        jump_nan) scene_run jump_nan jump_nan jump_nan 40 ;;
        nan_moves) scene_run nan_moves nan_moves entry 8 ;;
        stranded) scene_run stranded stranded blade 42 ;;
        speeds) scene_run speeds speeds entry 10 ;;
        binds) scene_run binds binds entry 10 ;;
        nan_say) scene_run nan_say nan_say entry 6 ;;
        part_models) scene_run part_models part_models entry 6 ;;
        gun_values) scene_run gun_values gun_values entry 8 ;;
        inputs) scene_run inputs inputs entry 6 ;;
        nan_bullets) scene_run nan_bullets nan_bullets blade 42 ;;
        rebuild) scene_run rebuild rebuild entry 10 ;;
        gun_lengths) scene_run gun_lengths gun_lengths entry 6 ;;
        parts) scene_run parts parts entry 8 ;;
        heals) scene_run heals heals entry 10 ;;
        teams) scene_run teams teams entry 8 ;;
        follow) scene_run follow follow entry 8 ;;
        plain) scene_run plain plain throw 12 ;;
        team_variables) scene_run team_variables team_variables entry 8 ;;
        camera) scene_run camera camera entry 12 ;;
        assorted) scene_run assorted assorted entry 10 ;;
        fighters) scene_run fighters fighters entry 10 ;;
        levels) scene_run levels levels entry 10 ;;
        revivals) scene_run revivals revivals entry 10 ;;
        stretches) scene_run stretches stretches entry 10 ;;
        views) scene_run views views entry 10 ;;
        nudges) scene_run nudges nudges entry 8 ;;
        recast) scene_run recast recast entry 8 ;;
        chat) scene_run chat chat entry 4 ;;
        plain_rebuild) scene_run plain_rebuild plain_rebuild throw 12 ;;
        starters) scene_run starters starters entry 6 ;;
        lamps) scene_run lamps lamps entry 7 ;;
        filters) scene_run filters filters entry 8 ;;
        voices) scene_run voices voices entry 6 ;;
        waters) scene_run waters waters entry 6 ;;
        skills) scene_run skills skills entry 7 ;;
        hands) scene_run hands hands entry 6 ;;
        speakers) scene_run speakers speakers entry 4 ;;
        character_states) scene_run character_states character_states entry 61 ;;
        characters) scene_run characters characters entry 4 ;;
        darkness) scene_run darkness darkness entry 6 ;;
        flags) scene_run flags flags entry 6 ;;
        gun_stats) scene_run gun_stats gun_stats entry 7 ;;
        carried) scene_run carried carried entry 8 ;;
        maths) scene_run maths maths entry 7 ;;
        reads) scene_run reads reads entry 7 ;;
        sprites) scene_run sprites sprites entry 10 ;;
        blends) scene_run blends blends entry 10 ;;
        switches) scene_run switches switches entry 11 ;;
        bodies) scene_run bodies bodies entry 11 ;;
        statuses) scene_run statuses statuses entry 11 ;;
        motions) scene_run motions motions entry 10 ;;
        labels) scene_run labels labels entry 15 ;;
        barrels) scene_run barrels barrels entry 13 ;;
        teleports) scene_run teleports teleports entry 11 ;;
        loadout) scene_run loadout loadout entry 14 ;;
        areas) scene_run areas areas entry 12 ;;
        shots) scene_run shots shots blade 25 ;;
        speech) scene_run speech speech entry 12 ;;
        dates) scene_run dates dates entry 14 ;;
        dangers) scene_run dangers dangers entry 5 ;;
        seats) scene_run seats seats entry 17 ;;
        places) scene_run places places entry 22 ;;
        objects) scene_run objects objects entry 20 ;;
        displays) scene_run displays displays entry 17 ;;
        screens) scene_run screens screens entry 6 ;;
        keys) scene_run keys keys entry 8 ;;
        zones) scene_run zones zones entry 3 ;;
        voiceless) scene_run voiceless voiceless entry 11 ;;
        carried_arrays) scene_run carried_arrays carried_arrays entry 8 ;;
        partless_guns) scene_run partless_guns partless_guns entry 10 ;;
        vehicle_turns) scene_run vehicle_turns vehicle_turns entry 10 ;;
        variable_shots) scene_run variable_shots variable_shots blade 30 ;;
        variable_scales) scene_run variable_scales variable_scales entry 16 ;;
        inherited_values) scene_run inherited_values inherited_values entry 12 ;;
        sprite_prototype) scene_run sprite_prototype sprite_prototype entry 10 ;;
        sprite_accessors) scene_run sprite_accessors sprite_accessors entry 10 ;;
        prototype_values) scene_run prototype_values prototype_values entry 12 ;;
        voice_literals) scene_run voice_literals voice_literals entry 6 ;;
        keyed) scene_run keyed keyed entry 11 ;;
        plain_guns) scene_run plain_guns plain_guns throw 12 ;;
        c[0-9]a | c[123][0-9]a | c4[01]a)
            export PB2_CAMPAIGN_PLAY=1
            scene_run "$scene" "$scene" entry "${PB2_CAMPAIGN_TICKS:-60}"
            unset PB2_CAMPAIGN_PLAY
            ;;
        *) exit 2 ;;
    esac
done
