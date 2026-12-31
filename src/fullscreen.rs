//! Full screen: who asked for it, and when it ends. The person asks for the window (F11), a page for one
//! of its elements (a video). A page can ask while the window is in full screen already, and then its end
//! leaves the window as it was.

use crate::tabs::TabId;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct FullScreen {
    window: bool,
    page: Option<TabId>,
}

impl FullScreen {
    /// Whether the window fills the monitor, without the top bar and the sidebar.
    pub fn is_on(&self) -> bool {
        self.window || self.page.is_some()
    }

    /// The tab whose page fills the window by itself.
    pub fn page(&self) -> Option<TabId> {
        self.page
    }

    /// F11 ends whatever is on. Returns the tab whose page has to be told.
    pub fn toggle(&mut self) -> Option<TabId> {
        self.window = !self.is_on();
        self.page.take()
    }

    /// The page of a tab says that an element of it fills the page, or no longer does.
    pub fn page_says(&mut self, tab: TabId, on: bool) {
        if on {
            self.page = Some(tab);
        } else if self.page == Some(tab) {
            self.page = None;
        }
    }

    /// Escape ends the full screen of the window. That of a page is ended by the engine. Returns whether
    /// something changed.
    pub fn escape(&mut self) -> bool {
        self.page.is_none() && std::mem::take(&mut self.window)
    }

    /// Another tab comes to the front (`active`): the page that filled the window has to stop. Returns it.
    pub fn leave_other_than(&mut self, active: Option<TabId>) -> Option<TabId> {
        self.page.take_if(|page| Some(*page) != active)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn f11_is_turned_on_and_off_and_escape_ends_it() {
        let mut full = FullScreen::default();
        assert!(!full.escape(), "nothing to end");
        assert_eq!((full.toggle(), full.is_on()), (None, true));
        assert_eq!((full.toggle(), full.is_on()), (None, false));
        full.toggle();
        assert!(full.escape() && !full.is_on());
    }

    #[test]
    fn a_video_fills_the_window_until_its_page_says_otherwise() {
        let mut full = FullScreen::default();
        full.page_says(7, true);
        assert_eq!((full.is_on(), full.page()), (true, Some(7)));
        // Another quality of the same video, or another element in it.
        full.page_says(7, true);
        full.page_says(8, false);
        assert!(full.is_on(), "another tab has nothing to say");
        assert!(!full.escape() && full.is_on(), "the engine ends it and tells");
        full.page_says(7, false);
        assert_eq!(full, FullScreen::default());
    }

    #[test]
    fn a_video_in_a_window_in_full_screen_leaves_it_so() {
        let mut full = FullScreen::default();
        full.toggle();
        full.page_says(7, true);
        full.page_says(7, false);
        assert!(full.is_on() && full.page().is_none());
        full.page_says(7, true);
        assert_eq!((full.toggle(), full.is_on()), (Some(7), false), "F11 ends both");
    }

    #[test]
    fn another_tab_or_the_end_of_the_tab_ends_the_video() {
        let mut full = FullScreen::default();
        full.page_says(7, true);
        assert_eq!((full.leave_other_than(Some(7)), full.is_on()), (None, true));
        assert_eq!((full.leave_other_than(Some(9)), full.is_on()), (Some(7), false));
        full.page_says(7, false);
        assert!(!full.is_on(), "its answer comes later");
        full.page_says(7, true);
        assert_eq!((full.leave_other_than(None), full.is_on()), (Some(7), false));
    }
}
