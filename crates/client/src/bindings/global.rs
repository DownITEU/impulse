//! The app's own hotkeys: one set for every game, the overlay's key and the actions beside it.

use model::{Key, Modifiers};

const CTRL_SHIFT: Modifiers = Modifiers { control: true, shift: true, alt: false, win: false };

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Global {
    Overlay,
    Minimap,
    ZoomIn,
    ZoomOut,
    PinHere,
    PinShot,
    MarkNearby,
    ShowNearby,
    TeleportNearby,
    TeleportBack,
    TrackNext,
}

impl Global {
    pub const ALL: [Global; 11] = [
        Global::Overlay,
        Global::Minimap,
        Global::ZoomIn,
        Global::ZoomOut,
        Global::PinHere,
        Global::PinShot,
        Global::MarkNearby,
        Global::ShowNearby,
        Global::TeleportNearby,
        Global::TeleportBack,
        Global::TrackNext,
    ];

    pub const fn default_key(self) -> Key {
        let letter = match self {
            Global::Overlay => b'O',
            Global::Minimap => b'M',
            // Plus and Minus of the main block.
            Global::ZoomIn => 0xBB,
            Global::ZoomOut => 0xBD,
            Global::PinHere => b'P',
            Global::PinShot => b'S',
            Global::MarkNearby => b'F',
            Global::ShowNearby => b'N',
            Global::TeleportNearby => b'T',
            Global::TeleportBack => b'B',
            Global::TrackNext => b'R',
        };
        Key::new(CTRL_SHIFT, letter)
    }

    /// The overlay's own key is never without one: it is the way into the overlay.
    pub fn required(self) -> bool {
        self == Global::Overlay
    }

    /// Its name in the files, kept across builds.
    pub fn name(self) -> &'static str {
        match self {
            Global::Overlay => "overlay",
            Global::Minimap => "minimap",
            Global::ZoomIn => "zoom-in",
            Global::ZoomOut => "zoom-out",
            Global::PinHere => "pin-here",
            Global::PinShot => "pin-shot",
            Global::MarkNearby => "mark-nearby",
            Global::ShowNearby => "show-nearby",
            Global::TeleportNearby => "teleport-nearby",
            Global::TeleportBack => "teleport-back",
            Global::TrackNext => "track-next",
        }
    }
}
