//! The source's messages, one const per `tables-*` message of the app's `locales/en.ftl`; `checks` holds the two
//! together.

use model::Text;

pub struct Key(&'static str);

pub const NAME: Key = Key("tables-name");
pub const KIND: Key = Key("tables-kind");
pub const KIND_ABOUT: Key = Key("tables-kind-about");
pub const KIND_OFF: Key = Key("tables-kind-off");
pub const ENGINE: Key = Key("tables-engine");
pub const ENGINE_HINT: Key = Key("tables-engine-hint");
pub const ENGINE_ABOUT: Key = Key("tables-engine-about");
pub const ENGINE_TAG: Key = Key("tables-engine-tag");
pub const ENGINE_NEEDS: [Key; 2] = [Key("tables-engine-needs-install"), Key("tables-engine-needs-tables")];
pub const FOLDER: Key = Key("tables-folder");
pub const FOLDER_HINT: Key = Key("tables-folder-hint");
pub const FOLDER_EMPTY: Key = Key("tables-folder-empty");
pub const FOLDER_OURS: Key = Key("tables-folder-ours");
pub const FOLDER_OLD: Key = Key("tables-folder-old");
pub const PART_ABOUT: Key = Key("tables-part-about");
pub const PART_SITE: Key = Key("tables-part-site");
pub const READ_FAILED: Key = Key("tables-read-failed");
pub const START_FAILED: Key = Key("tables-start-failed");
pub const GET_CHANGED: Key = Key("tables-get-changed");
pub const GET_UNFINISHED: Key = Key("tables-get-unfinished");
pub const NOT_A_TABLE: Key = Key("tables-not-a-table");
pub const STEP_CHECKED: Key = Key("tables-step-checked");
pub const STEP_CHECKED_DETAIL: Key = Key("tables-step-checked-detail");
pub const STEP_COPYING: Key = Key("tables-step-copying");
pub const STEP_COPYING_DETAIL: Key = Key("tables-step-copying-detail");
pub const STEP_READING: Key = Key("tables-step-reading");
pub const STEP_READING_DETAIL: Key = Key("tables-step-reading-detail");
pub const TAKEN: Key = Key("tables-taken");
pub const CHANGED: Key = Key("tables-changed");
pub const TRUST_CHANGED: Key = Key("tables-trust-changed");
pub const CE_CLOSED: Key = Key("tables-ce-closed");
pub const SET_REFUSED: Key = Key("tables-set-refused");
pub const UNREACHED: Key = Key("tables-unreached");
pub const TEXT_LONG: Key = Key("tables-text-long");
pub const BYTES_LONG: Key = Key("tables-bytes-long");
pub const BYTES_BAD: Key = Key("tables-bytes-bad");
pub const UNGROUPED: Key = Key("tables-ungrouped");
pub const FREEZE: Key = Key("tables-freeze");
pub const LUA_ABOUT: Key = Key("tables-lua-about");
pub const LUA_ABOUT_START: Key = Key("tables-lua-about-start");
pub const UNSUPPORTED_LUA: Key = Key("tables-unsupported-lua");
pub const UNSUPPORTED_OTHER: Key = Key("tables-unsupported-other");

/// In the app's domain: an engine's texts show while its source is off.
pub fn app_text(key: Key) -> Text {
    Text::app(key.0)
}

pub fn text(key: Key) -> Text {
    Text::key(&crate::source(), key.0)
}
