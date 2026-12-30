//! Which game an executable stands for.
//!
//! Sources are tried in the order the product decided: what the player
//! ignores first, then their exact associations. Later sources (known
//! executables, game folders) belong after these two, in `find`.

use std::collections::{HashMap, HashSet};

use crate::engine::GameId;

/// Keys are normalized paths, see `path::normalize`.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Rules {
    pub ignored: HashSet<String>,
    pub exact: HashMap<String, GameId>,
}

impl Rules {
    pub fn find(&self, key: &str) -> Option<GameId> {
        if self.ignored.contains(key) {
            return None;
        }
        self.exact.get(key).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_ignored_file_wins_over_an_association() {
        let mut rules = Rules::default();
        rules.exact.insert(r"c:\a.exe".into(), 1);
        rules.exact.insert(r"c:\b.exe".into(), 2);
        rules.ignored.insert(r"c:\a.exe".into());
        assert_eq!(rules.find(r"c:\a.exe"), None);
        assert_eq!(rules.find(r"c:\b.exe"), Some(2));
        assert_eq!(rules.find(r"c:\c.exe"), None);
    }
}
