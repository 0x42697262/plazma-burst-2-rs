//! `voices[key]` for the keys a trigger can give: the table's own voices,
//! the properties of `Object.prototype` and missing keys.
#![expect(
    clippy::unwrap_used,
    reason = "The table holds the voices the tests name"
)]

use pb2_game::map_load::voices::{InheritedVoice, VoiceHeld, VoiceLookup, look_up, voice};

#[test]
fn an_own_key_gives_the_tables_voice() {
    assert_eq!(
        look_up("marine"),
        VoiceLookup::Own(voice("marine").unwrap())
    );
    assert_eq!(look_up("mute"), VoiceLookup::Own(voice("mute").unwrap()));
}

#[test]
fn a_missing_key_gives_undefined() {
    for key in ["nobody", "", "Marine", "_name", "length", "undefined"] {
        assert_eq!(look_up(key), VoiceLookup::Undefined, "{key}");
    }
}

#[test]
fn object_prototype_gives_its_methods_and_itself() {
    for key in [
        "toString",
        "constructor",
        "valueOf",
        "hasOwnProperty",
        "__lookupSetter__",
    ] {
        assert_eq!(
            look_up(key),
            VoiceLookup::Inherited(InheritedVoice::Method),
            "{key}"
        );
    }
    assert_eq!(
        look_up("__proto__"),
        VoiceLookup::Inherited(InheritedVoice::Prototype)
    );
}

#[test]
fn only_a_voice_of_the_table_has_lists() {
    assert!(VoiceHeld::Table(None).has_lists());
    assert!(!VoiceHeld::Undefined.has_lists());
    assert!(!VoiceHeld::Inherited(InheritedVoice::Method).has_lists());
    assert!(!VoiceHeld::Inherited(InheritedVoice::Prototype).has_lists());
}
