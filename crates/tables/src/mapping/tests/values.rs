//! Texts, bytes, bits, custom types, presses and Lua values.

use serde_json::json;

use super::*;

#[test]
fn texts_and_bytes_are_typed_in_their_records_units_and_sent_once() {
    let mapped = mapped(json!([
        { "id": 1, "name": "Name", "kind": "vtString", "size": 16,
          "hotkeys": [{ "id": 0, "action": "mrhSetValue", "value": "Bob", "name": "Bob" },
                      { "id": 1, "action": "mrhIncreaseValue", "value": "1" }] },
        { "id": 2, "name": "Wide", "kind": "vtString", "size": 8, "unicode": true },
        { "id": 3, "name": "Patch", "kind": "vtByteArray", "size": 4, "hex": true },
        { "id": 4, "name": "Label", "kind": "vtCustom", "custom": "text" },
        { "id": 5, "name": "Flag", "kind": "vtString", "size": 1 },
    ]));
    let name = cheat(&mapped, "1");
    assert_eq!((name.kind, name.args.size, name.args.bytes, name.args.once), (Kind::Text, Some(15), false, true), "CE adds a NUL");
    assert_eq!(mapped.bindings["1"], Binding::Text { record: 1, form: Form::Utf8, size: Some(15) });
    assert_eq!(mapped.bindings["2"], Binding::Text { record: 2, form: Form::Utf16, size: Some(7) });
    assert_eq!(mapped.bindings["3"], Binding::Text { record: 3, form: Form::Bytes { hex: true }, size: Some(4) });
    assert!(cheat(&mapped, "3").args.bytes);
    assert_eq!(mapped.bindings["4"], Binding::Text { record: 4, form: Form::Utf8, size: None });
    assert_eq!(cheat(&mapped, "5").args.size, Some(0), "its one character is the NUL");
    assert!(mapped.bindings.contains_key("1/freeze"), "CE freezes a text too");
    assert!(mapped.bindings.contains_key("1/hotkey/0") && !mapped.bindings.contains_key("1/hotkey/1"), "a text is set, never stepped");
}

#[test]
fn bits_and_custom_numbers_are_numbers() {
    let mapped = mapped(json!([
        { "id": 1, "kind": "vtBinary", "size": 4 },
        { "id": 2, "kind": "vtCustom", "custom": "float" },
        { "id": 3, "kind": "vtCustom", "custom": "integer" },
    ]));
    let bits = cheat(&mapped, "1");
    assert_eq!((bits.kind, bits.args.min, bits.args.max), (Kind::Number, Some(0.), Some(15.)));
    assert_eq!(mapped.bindings["2"], Binding::Value { record: 2, float: true, hex: false });
    assert_eq!(mapped.bindings["3"], Binding::Value { record: 3, float: false, hex: false });
}

#[test]
fn a_script_that_switches_itself_off_is_a_press_unless_a_record_waits_on_it() {
    let mapped = mapped(json!([
        { "id": 1, "name": "Teleport", "kind": "vtAutoAssembler", "hook": true, "once": true },
        { "id": 2, "name": "Find classes", "kind": "vtAutoAssembler", "hook": true, "once": true },
        { "id": 3, "name": "Player", "parent": 2, "kind": "vtDword" },
    ]));
    let teleport = cheat(&mapped, "1");
    assert_eq!((teleport.kind, teleport.args.pressed, &mapped.bindings["1"]), (Kind::Button, 1., &Binding::Press(1)));
    assert_eq!((cheat(&mapped, "2").kind, &mapped.bindings["2"]), (Kind::Toggle, &Binding::Active(2)));
}

#[test]
fn values_ce_would_run_as_lua_are_sent_only_when_trusted_and_named_either_way() {
    let list = json!([
        { "id": 1, "name": "Speed", "kind": "vtDword", "choices": [{ "value": "[1]", "name": "Fast" }] },
        { "id": 2, "name": "Health", "kind": "vtDword",
          "hotkeys": [{ "id": 0, "action": "mrhSetValue", "value": "getMax()" }] },
        // Its children's setters take the text too.
        { "id": 3, "name": "Tag", "kind": "vtString", "size": 4, "recursive": true },
    ]);
    let kept = mapped(list.clone());
    assert_eq!(kept.lua, ["Speed", "Health", "Tag"]);
    assert_eq!((cheat(&kept, "1").kind, cheat(&kept, "2").kind, cheat(&kept, "3").kind), (Kind::Unknown, Kind::Number, Kind::Unknown));
    assert!(!kept.bindings.contains_key("2/hotkey/0"));
    let trusted = map(&records(list), true);
    assert_eq!(trusted.bindings["1"], Binding::Choice { record: 1, values: vec!["[1]".into()] });
    assert_eq!(trusted.bindings["2/hotkey/0"], Binding::Hotkey { record: 2, hotkey: 0 });
    assert_eq!(trusted.bindings["3"], Binding::Text { record: 3, form: Form::Utf8, size: Some(3) });
    assert_eq!(trusted.lua, kept.lua);
}

#[test]
fn the_files_start_script_is_told() {
    let started = map(&Records { script: true, ..records(json!([])) }, false);
    assert!(started.script && started.lua.is_empty());
}
