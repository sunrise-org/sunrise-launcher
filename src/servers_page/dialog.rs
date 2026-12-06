//! The Create a server dialog's state: the friend list it keeps and who on it is an operator
//! (its view is in `hosting/create/players.rs`), and the check a friend's name has to pass.
use super::*;

/// A player name Minecraft accepts: 3 to 16 letters, digits or underscores.
pub(super) fn valid_name(name: &str) -> bool {
    (3..=16).contains(&name.len()) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

impl Launcher {
    /// The name typed in the friend field joins the list, if Minecraft would take it.
    pub(super) fn add_create_friend(&mut self) {
        let typed = self.servers.value(Field::Players).trim().to_string();
        let Some(c) = &mut self.servers.create else {
            return;
        };
        if valid_name(&typed) && !c.friends.contains(&typed) {
            c.friends.push(typed);
            self.servers.text(Field::Players).set(String::new());
        }
    }

    /// Friend `name` leaves the list, and the operators with it.
    pub(super) fn remove_create_friend(&mut self, name: &str) {
        if let Some(c) = &mut self.servers.create {
            c.friends.retain(|f| f != name);
            c.operators.retain(|f| f != name);
            c.menu = None;
        }
    }

    /// Friend `name` becomes an operator, or stops being one.
    pub(super) fn flip_create_operator(&mut self, name: &str) {
        if let Some(c) = &mut self.servers.create {
            if c.operators.iter().any(|o| o == name) {
                c.operators.retain(|o| o != name);
            } else if c.friends.iter().any(|f| f == name) {
                c.operators.push(name.to_string());
            }
            c.menu = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::valid_name;

    #[test]
    fn friend_names_follow_minecrafts_rules() {
        assert!(valid_name("Player46008"));
        assert!(valid_name("oak_leaf"));
        assert!(!valid_name("ab"));
        assert!(!valid_name("seventeen_letters"));
        assert!(!valid_name("no spaces"));
        assert!(!valid_name("dash-name"));
    }
}
