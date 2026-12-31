//! Titles on their way to the history. Some pages change theirs without end (a counter, a line of
//! text that moves, "New message"), also behind another tab, and each change was a write to the disk.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::tabs::TabId;

/// How many titles of one address are saved at once: a page often starts with the name of the site
/// and finds its own a moment later.
const AT_ONCE: u8 = 3;

/// The others wait, and only the last one of them is saved.
const REST: Duration = Duration::from_secs(10);

struct Titles {
    url: String,
    saved: String,
    left: u8,
    waiting: Option<(Instant, String)>,
}

#[derive(Default)]
pub(super) struct TitleSaver {
    tabs: HashMap<TabId, Titles>,
}

impl TitleSaver {
    /// A page took another title. Returns whether to save it now.
    pub fn changed(&mut self, tab: TabId, url: &str, title: &str, now: Instant) -> bool {
        let known = self.tabs.get_mut(&tab).filter(|t| t.url == url);
        let Some(t) = known else {
            let first = Titles { url: url.into(), saved: title.into(), left: AT_ONCE - 1, waiting: None };
            self.tabs.insert(tab, first);
            return true;
        };
        if let Some((_, last)) = &mut t.waiting {
            title.clone_into(last);
        } else if t.saved != title {
            if t.left > 0 {
                t.left -= 1;
                title.clone_into(&mut t.saved);
                return true;
            }
            t.waiting = Some((now + REST, title.to_string()));
        }
        false
    }

    /// The titles that waited long enough, with their addresses, and when to ask again.
    pub fn due(&mut self, now: Instant) -> (Vec<(String, String)>, Option<Instant>) {
        let mut due = Vec::new();
        for t in self.tabs.values_mut() {
            if let Some((_, title)) = t.waiting.take_if(|(at, _)| now >= *at)
                && title != t.saved
            {
                due.push((t.url.clone(), title.clone()));
                t.saved = title;
            }
        }
        (due, self.tabs.values().filter_map(|t| t.waiting.as_ref()).map(|(at, _)| *at).min())
    }

    /// The tab has no page any more. Returns the title that still waited, with its address.
    pub fn forget(&mut self, tab: TabId) -> Option<(String, String)> {
        let t = self.tabs.remove(&tab)?;
        t.waiting.filter(|(_, title)| *title != t.saved).map(|(_, title)| (t.url, title))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const URL: &str = "https://chat.example/";

    #[test]
    fn a_title_that_never_rests_is_saved_now_and_then() {
        let (mut titles, start) = (TitleSaver::default(), Instant::now());
        let mut writes = 0;
        for ms in (0..60_000).step_by(16) {
            let now = start + Duration::from_millis(ms);
            writes += usize::from(titles.changed(1, URL, &format!("{ms} ms"), now)) + titles.due(now).0.len();
        }
        assert!((7..=9).contains(&writes), "{writes} writes in a minute, not 3,750");
    }

    #[test]
    fn a_title_that_blinks_and_returns_is_not_written_again() {
        let (mut titles, start) = (TitleSaver::default(), Instant::now());
        assert!(titles.changed(1, URL, "Chat", start));
        assert!(titles.changed(1, URL, "(1) Chat", start));
        assert!(titles.changed(1, URL, "Chat", start));
        assert!(!titles.changed(1, URL, "(1) Chat", start), "from here on they wait");
        assert!(!titles.changed(1, URL, "Chat", start));
        assert_eq!(titles.due(start).1, Some(start + REST));
        assert_eq!(titles.due(start + REST), (Vec::new(), None), "the same as the one that was saved");
    }

    #[test]
    fn nothing_is_lost_when_the_tab_closes() {
        let (mut titles, start) = (TitleSaver::default(), Instant::now());
        for title in ["Site", "Page", "Page 2"] {
            assert!(titles.changed(1, URL, title, start), "{title}");
        }
        assert!(!titles.changed(1, URL, "Page 3", start));
        assert_eq!(titles.forget(1), Some((URL.into(), "Page 3".into())));
        assert_eq!(titles.forget(1), None);
        assert!(titles.changed(1, URL, "Site", start), "another visit starts again");
        assert!(titles.changed(1, "https://chat.example/other", "Other", start), "and another address too");
    }
}
