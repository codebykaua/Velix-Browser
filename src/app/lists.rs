//! The lists of the ad blocker as the window sees them: when it asks for them, and what Settings and
//! the shield say about them. The network and the file are in `filter_lists.rs`.

use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::overlay::PanelKind;
use super::{Browser, UserEvent, page_cap, unix_now};
use crate::adblock::{self, AdBlockTier};
use crate::filter_lists::{self, Checked};
use crate::protocol::InternalPage;
use crate::updater;

/// Only the built-in rules work until the first lists of a profile come.
const FIRST_LISTS_AFTER: Duration = Duration::from_secs(3);
/// When there are some already, the pages of the person come first.
const LISTS_AFTER: Duration = Duration::from_secs(updater::STARTUP_DELAY_SECS + 5);

#[derive(Debug, Default)]
pub(super) struct Lists {
    /// When to ask for them without the person.
    due: Option<Instant>,
    /// Another thread asks for them.
    checking: bool,
    /// Tries in a row that didn't bring everything.
    failures: u32,
}

impl Browser {
    fn lists_file(&self) -> std::path::PathBuf {
        self.paths.filters_dir().join(adblock::tier_rules_filename(self.config.adblock.tier))
    }

    pub(super) fn start_lists(&mut self) {
        self.plan_lists(if self.lists_file().is_file() { LISTS_AFTER } else { FIRST_LISTS_AFTER });
    }

    /// Decide when the lists are asked for without the person, `after` this long or later.
    pub(super) fn plan_lists(&mut self, after: Duration) {
        let mine = self.leads() && !self.is_private() && !self.lists.checking;
        let due = mine.then(|| filter_lists::due_in(&self.config.adblock, self.lists_file().is_file(), unix_now()));
        let pause = if self.lists.failures > 0 { filter_lists::pause_after(self.lists.failures) } else { after };
        self.lists.due = due.flatten().map(|wait| Instant::now() + wait.max(pause));
    }

    /// The person picked another tier: its lists are asked for at once.
    pub(super) fn other_lists(&mut self) {
        self.lists.failures = 0;
        self.plan_lists(Duration::ZERO);
    }

    pub(super) fn tick_lists(&mut self, now: Instant) -> Option<Instant> {
        if self.lists.due.is_some_and(|due| now >= due) {
            self.check_lists(false);
        }
        self.lists.due
    }

    /// Ask for the lists that are due, or for all of them when the person clicked.
    pub(super) fn check_lists(&mut self, by_hand: bool) {
        if self.lists.checking || self.is_private() {
            return;
        }
        let tier = self.config.adblock.tier;
        let only = filter_lists::wanted(&self.config.adblock, by_hand, unix_now());
        let (file, proxy, window) = (self.lists_file(), self.proxy.clone(), self.window_id());
        let started = std::thread::Builder::new().name("filter-lists".into()).spawn(move || {
            let checked = filter_lists::check(tier, only.as_deref(), &file);
            let _ = proxy.send_event(UserEvent::ListsChecked { window, tier, checked });
        });
        self.lists.checking = started.is_ok();
        if let Err(e) = started {
            tracing::warn!("no thread to ask for the filter lists: {e}");
            self.lists.failures += 1;
        }
        self.plan_lists(Duration::ZERO);
        self.tell_lists((!self.lists.checking).then_some("updateError"));
    }

    pub(super) fn on_lists_checked(&mut self, tier: AdBlockTier, checked: Checked) {
        self.lists.checking = false;
        if tier != self.config.adblock.tier {
            self.other_lists();
            return self.tell_lists(None);
        }
        let result = checked.result();
        let mut next = self.config.clone();
        if checked.all {
            next.adblock.lists_checked = unix_now();
        }
        if let Some(version) = checked.version {
            next.adblock.lists_version = version;
        }
        next.adblock.lists_missing = checked.missing;
        self.take_config(next, true);
        self.after_lists();
        self.tell_lists(Some(result));
    }

    /// The lists were asked for, by this window or by another: plan the next time.
    pub(super) fn after_lists(&mut self) {
        self.lists.failures = if self.config.adblock.lists_missing.is_empty() { 0 } else { self.lists.failures + 1 };
        self.plan_lists(Duration::ZERO);
        self.overlay.data_changed(PanelKind::Shield);
    }

    /// What Settings shows about the lists.
    pub(super) fn lists_status(&self) -> Value {
        let blocker = &self.config.adblock;
        let there = self.lists_file().is_file();
        let mut in_use = Vec::new();
        let mut missing = Vec::new();
        for source in filter_lists::sources(blocker.tier) {
            let failed = blocker.lists_missing.iter().find(|list| list.id == source.id);
            if there && failed.is_none_or(|list| list.kept) {
                in_use.push(source.name);
            }
            missing.extend(failed.map(|l| json!({ "name": source.name, "reason": l.reason, "kept": l.kept })));
        }
        json!({
            "inUse": in_use,
            "missing": missing,
            "rules": self.adblock.active_rule_count(),
            "checking": self.lists.checking,
            "triesAgain": self.lists.due.is_some(),
        })
    }

    /// Tell the open Settings pages. `result`: a check ended with it.
    pub(super) fn tell_lists(&self, result: Option<&str>) {
        let pages = self.tabs_showing(InternalPage::Settings);
        let Some(cap) = page_cap(InternalPage::Settings).filter(|_| !pages.is_empty()) else { return };
        let news = json!({ "type": "adblockLists", "lists": self.lists_status(), "result": result });
        for tab in pages {
            self.send_to_page(tab, cap, &news);
        }
    }

    /// Whether more gets through than the tier promises, for the shield.
    pub(super) fn lists_are_missing(&self) -> bool {
        let missing = self.config.adblock.lists_missing.iter().any(|list| !list.kept);
        let nobody_asks = self.lists.due.is_none() && !self.lists.checking;
        self.config.adblock.enabled && (missing || nobody_asks && !self.lists_file().is_file())
    }
}
