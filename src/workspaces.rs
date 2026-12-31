//! Workspaces: the tabs of a window under a name, to close them and come back later.
//!
//! They are the sessions that `session.json` has, in a file of their own. Nothing of it stays in
//! memory: the panel reads the file when it opens, and the tabs of a workspace come back asleep.
//! It is saved when the person says so, never by itself.

use serde::{Deserialize, Serialize};

use crate::config::{Session, each_known, known};
use crate::downloads::is_direction_mark;

/// Letters in a name.
pub const NAME_LIMIT: usize = 60;
/// More than this and the list is no help any more.
pub const LIMIT: usize = 100;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Workspace {
    #[serde(deserialize_with = "known")]
    pub name: String,
    #[serde(deserialize_with = "known")]
    pub session: Session,
}

/// What `workspaces.json` has, in the order they were made.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Workspaces {
    #[serde(deserialize_with = "each_known")]
    pub list: Vec<Workspace>,
}

/// A name as it is kept: one line, without the characters that nobody sees. Empty when nothing is left.
pub fn clean_name(name: &str) -> String {
    let seen: String = name.chars().filter(|&c| !is_direction_mark(c) && c != '\u{200b}').collect();
    let words = seen.split_whitespace().collect::<Vec<_>>().join(" ");
    words.chars().take(NAME_LIMIT).collect::<String>().trim_end().to_string()
}

/// Two names that only differ in capital letters are the same one.
fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

impl Workspaces {
    pub fn find(&self, name: &str) -> Option<&Workspace> {
        self.list.iter().find(|w| same(&w.name, name))
    }

    /// Puts the tabs under `name`. One that has that name already gets them in its place. False when
    /// there is no name, no tab, or no room.
    pub fn save(&mut self, name: &str, mut session: Session) -> bool {
        let name = clean_name(name);
        if name.is_empty() || session.tabs.is_empty() {
            return false;
        }
        // A window has one. The name is that of the workspace itself.
        (session.windows, session.workspace) = (Vec::new(), None);
        if let Some(old) = self.list.iter_mut().find(|w| same(&w.name, &name)) {
            *old = Workspace { name, session };
            return true;
        }
        if self.list.len() >= LIMIT {
            return false;
        }
        self.list.push(Workspace { name, session });
        true
    }

    pub fn remove(&mut self, name: &str) -> bool {
        let before = self.list.len();
        self.list.retain(|w| !same(&w.name, name));
        self.list.len() < before
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::SessionTab;

    fn tabs(urls: &[&str]) -> Session {
        let tab = |url: &&str| SessionTab { url: (*url).to_string(), ..Default::default() };
        Session { tabs: urls.iter().map(tab).collect(), ..Default::default() }
    }

    #[test]
    fn a_name_has_one_set_of_tabs() {
        let mut all = Workspaces::default();
        assert!(all.save("  Trip to\n Lisbon ", tabs(&["https://a.example/"])));
        assert!(all.save("Work", tabs(&["https://b.example/"])));
        assert!(all.save("trip to lisbon", tabs(&["https://c.example/", "https://d.example/"])));
        let names: Vec<&str> = all.list.iter().map(|w| w.name.as_str()).collect();
        assert_eq!(names, ["trip to lisbon", "Work"], "in its place");
        assert_eq!(all.find("TRIP TO LISBON").map(|w| w.session.tabs.len()), Some(2));
        assert!(!all.save(" \u{202e}\u{200b} ", tabs(&["https://a.example/"])), "nothing that can be read");
        assert!(!all.save("Empty", Session::default()));
        assert!(all.remove("work") && !all.remove("work"));
        for n in 0..LIMIT {
            all.save(&format!("n {n}"), tabs(&["https://a.example/"]));
        }
        assert_eq!(all.list.len(), LIMIT);
        assert!(all.save("n 1", tabs(&["https://z.example/"])), "a full list can still be changed");
        assert_eq!(clean_name(&"é".repeat(200)).chars().count(), NAME_LIMIT);
    }

    #[test]
    fn a_file_of_another_version_loses_only_what_it_cannot_say() {
        let text = r#"{"list":[{"name":"A","color":"later",
            "session":{"tabs":[{"url":"https://a.example/","pinned":"?"}],"groups":7}},{"name":[]}]}"#;
        let read: Workspaces = serde_json::from_str(text).unwrap();
        assert_eq!((read.list.len(), read.list[0].name.as_str()), (2, "A"));
        assert_eq!(read.list[0].session, tabs(&["https://a.example/"]));
        let mut all = Workspaces::default();
        // Of a window that belongs to another one, with other windows next to it.
        let of_b = Session { workspace: Some("B".into()), windows: vec![tabs(&["x"])], ..tabs(&["https://a.example/"]) };
        all.save("A", of_b);
        let again: Workspaces = serde_json::from_str(&serde_json::to_string(&all).unwrap()).unwrap();
        assert_eq!(again, all);
        assert_eq!(again.list[0].session, tabs(&["https://a.example/"]));
    }
}
