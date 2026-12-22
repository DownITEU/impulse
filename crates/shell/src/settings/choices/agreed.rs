//! What the user agreed to (`Prefs`): the risk of trainers, everyone's, and each account source's terms.

use std::collections::BTreeSet;

use gpui_kit::Context;
use model::{SourceId, Text};

use crate::settings::Settings;

/// What is still to agree to: the risk if not agreed, and each account source there without consent.
#[derive(Clone, PartialEq)]
pub struct Owed {
    pub risk: bool,
    pub accounts: Vec<(SourceId, Text)>,
}

impl Settings {
    /// What is owed now; `None`: nothing.
    pub fn owed(&self) -> Option<Owed> {
        let agreed = |id: &SourceId| self.prefs.accounts_agreed.as_ref().is_some_and(|agreed| agreed.contains(id.as_str()));
        let accounts: Vec<_> = self.registry.account_sources().into_iter().filter(|(id, _)| !agreed(id)).collect();
        let risk = !self.prefs.risk_agreed;
        (risk || !accounts.is_empty()).then_some(Owed { risk, accounts })
    }

    /// The account sources agreed to, by the names kept.
    pub fn agreed(&self) -> impl Iterator<Item = SourceId> + '_ {
        self.prefs.accounts_agreed.iter().flatten().filter_map(|name| SourceId::new(name))
    }

    /// Records exactly `owed`, what was shown: never what became owed since.
    pub fn agree(&mut self, owed: &Owed, cx: &mut Context<Self>) {
        let names = owed.accounts.iter().map(|(id, _)| id.as_str().to_owned());
        self.edit(
            |prefs| {
                prefs.risk_agreed |= owed.risk;
                prefs.accounts_agreed.get_or_insert_with(BTreeSet::new).extend(names);
            },
            cx,
        );
    }

    /// An older build's acceptance (the risk, no source named): of every account source there now.
    pub(in crate::settings) fn take_older_acceptance(&mut self) {
        if self.prefs.risk_agreed && self.prefs.accounts_agreed.is_none() {
            let names = self.registry.account_sources().into_iter().map(|(id, _)| id.as_str().to_owned()).collect();
            self.prefs.edit(|prefs| prefs.accounts_agreed = Some(names));
        }
    }
}
