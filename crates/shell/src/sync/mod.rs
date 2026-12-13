//! Keeping the user's maps and hotkeys the same on their PCs through a store (their Google Drive): the account, when a
//! round runs and how it went. A round merges into the maps through `Maps::merge` and the hotkeys through
//! `Hotkeys::merge`; this slice knows no board.

mod account;
mod chip;
mod choices;
mod rounds;
mod view;

use std::{sync::Arc, time::Duration};

use client::{
    storage::Paths,
    sync::{Held, Step},
};
use gpui_kit::{Context, Entity, EventEmitter, Task};
use i18n::Key;
use model::{Cloud, CloudAccount, FailureKind};

use self::rounds::{EDITED, Rounds, START};
pub use self::{
    chip::{OpenSync, SyncChip},
    choices::Choices,
    view::SyncView,
};
use crate::{
    hotkeys::{Hotkeys, KeysEdited},
    map::{Maps, MapsEvent},
    settings::Settings,
    ui::key,
};

/// What the tab says of the sync.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// No account.
    Off,
    /// The browser has the sign-in.
    Waiting,
    Syncing,
    Synced,
    /// No round has ended well yet in this run: what the maps hold may not be sent.
    Unchecked,
    /// Rounds go on when the network is back.
    Offline,
    /// Google no longer accepts the sign-in.
    SignedOut,
    /// The store has no room: nothing goes on until it has.
    Full,
    Failed,
}

impl Status {
    /// Its name on the tab and the chip; none where neither shows one.
    fn caption(self) -> Option<Key> {
        Some(match self {
            Self::Off | Self::Waiting => return None,
            Self::Syncing => key::SYNC_STATE_SYNCING,
            Self::Synced => key::SYNC_STATE_SYNCED,
            Self::Unchecked => key::SYNC_STATE_UNCHECKED,
            Self::Offline => key::SYNC_STATE_OFFLINE,
            Self::SignedOut => key::SYNC_STATE_SIGNED_OUT,
            Self::Full => key::SYNC_STATE_FULL,
            Self::Failed => key::SYNC_STATE_FAILED,
        })
    }
}

/// How the last round went: what is known of the store, apart from whether one runs.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Health {
    #[default]
    Fine,
    Offline,
    SignedOut,
    Full,
    Failed,
}

/// A round may have brought pictures, clips or icons: what was drawn without them loads again.
pub struct FilesCame;

/// The store the user's maps are kept in and the account that reaches it, given by the app.
pub struct CloudSync {
    pub store: Arc<dyn Cloud>,
    pub account: Arc<dyn CloudAccount>,
}

pub struct Syncer {
    store: Arc<dyn Cloud>,
    account: Arc<dyn CloudAccount>,
    maps: Entity<Maps>,
    hotkeys: Entity<Hotkeys>,
    settings: Entity<Settings>,
    paths: Paths,
    /// The account's address: what `account` said when it could change, kept through a sign-in Google ended so the tab
    /// can ask for it again.
    email: Option<String>,
    /// The consent page's address while the browser has the sign-in.
    consent: Option<String>,
    /// The last sign-in that came to nothing.
    refused: Option<FailureKind>,
    /// `sync.media` as last seen: turned on, a round runs now.
    media_seen: bool,
    /// Counts connects and disconnects: a round of an earlier one is dropped.
    era: u64,
    /// This sign-in's rounds; a connect or a disconnect starts them over.
    rounds: Rounds,
    _consent: Task<()>,
}

impl EventEmitter<FilesCame> for Syncer {}

impl Syncer {
    pub fn new(
        store: Arc<dyn Cloud>,
        account: Arc<dyn CloudAccount>,
        maps: Entity<Maps>,
        hotkeys: Entity<Hotkeys>,
        settings: Entity<Settings>,
        paths: &Paths,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.subscribe(&maps, |sync, _, event: &MapsEvent, cx| {
            if matches!(event, MapsEvent::Edited) {
                sync.arm(EDITED, cx);
            }
        })
        .detach();
        cx.subscribe(&hotkeys, |sync, _, _: &KeysEdited, cx| {
            if sync.keys(cx) {
                sync.arm(EDITED, cx);
            }
        })
        .detach();
        cx.observe(&settings, |sync, _, cx| sync.choices_changed(cx)).detach();
        let (email, media_seen) = (account.account(), settings.read(cx).prefs().sync.media);
        let mut sync = Self {
            store,
            account,
            maps,
            hotkeys,
            settings,
            paths: paths.clone(),
            email,
            consent: None,
            refused: None,
            media_seen,
            era: 0,
            rounds: Rounds::default(),
            _consent: Task::ready(()),
        };
        sync.arm(START, cx);
        sync
    }

    pub(super) fn settings(&self) -> &Entity<Settings> {
        &self.settings
    }

    pub fn email(&self) -> Option<&str> {
        self.email.as_deref()
    }

    pub fn auto(&self, cx: &gpui_kit::App) -> bool {
        self.settings.read(cx).prefs().sync.auto
    }

    /// Pictures and clips go too.
    pub fn media(&self, cx: &gpui_kit::App) -> bool {
        self.settings.read(cx).prefs().sync.media
    }

    /// The hotkeys go too.
    pub fn keys(&self, cx: &gpui_kit::App) -> bool {
        self.settings.read(cx).prefs().sync.keys
    }

    pub fn refused(&self) -> Option<FailureKind> {
        self.refused
    }

    /// Where the round that runs is: none while it still asks the store what it holds.
    pub fn progress(&self) -> Option<Step> {
        self.rounds.progress
    }

    /// How long ago a round last ended well, in this run.
    pub fn age(&self) -> Option<Duration> {
        self.rounds.last.map(|(at, _)| at.elapsed())
    }

    /// What the store holds as the last good round left it; none before one.
    pub fn stored(&self) -> Option<Held> {
        self.rounds.last.map(|(_, bytes)| bytes)
    }

    /// The last good round found no room for a file.
    pub fn no_room(&self) -> bool {
        self.rounds.no_room
    }

    /// What the account may hold; none when unknown or unlimited.
    pub fn quota(&self) -> Option<u64> {
        self.rounds.quota.flatten()
    }

    /// The sign-in stands and Google accepts it: what shows beside the maps and in Resources is about the store.
    pub fn connected(&self) -> bool {
        self.email.is_some() && self.rounds.health != Health::SignedOut
    }

    pub fn status(&self) -> Status {
        if self.consent.is_some() {
            return Status::Waiting;
        }
        if self.email.is_none() {
            return Status::Off;
        }
        if self.rounds.running {
            return Status::Syncing;
        }
        match self.rounds.health {
            Health::Fine if self.rounds.last.is_none() => Status::Unchecked,
            Health::Fine => Status::Synced,
            Health::Offline => Status::Offline,
            Health::SignedOut => Status::SignedOut,
            Health::Full => Status::Full,
            Health::Failed => Status::Failed,
        }
    }
}
