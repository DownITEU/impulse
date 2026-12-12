use std::path::PathBuf;

/// An image: a public URL, or a file on this PC. Kept apart because a Windows path also parses as a URI.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Image {
    Url(String),
    File(PathBuf),
}

/// What a launcher records of a game's look.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Art {
    /// Portrait.
    pub cover: Option<Image>,
    /// Wide, behind the title.
    pub hero: Option<Image>,
    /// Small and square; a file may be an executable, its first icon taken.
    pub icon: Option<Image>,
}

impl Art {
    /// Each field still empty, taken from `other`.
    pub fn fill(&mut self, other: &Art) {
        for (mine, theirs) in [(&mut self.cover, &other.cover), (&mut self.hero, &other.hero), (&mut self.icon, &other.icon)] {
            if mine.is_none() {
                mine.clone_from(theirs);
            }
        }
    }
}

/// An anti-cheat an install shows signs of: positive evidence only, never proof that a game has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum AntiCheat {
    EasyAntiCheat,
    BattlEye,
    EaAntiCheat,
    PunkBuster,
    GameGuard,
    Xigncode,
    /// Tencent's Anti-Cheat Expert.
    Ace,
    Equ8,
    NetEase,
    BlackCipher,
    Ricochet,
    HackShield,
    /// Valve Anti-Cheat.
    Vac,
}
