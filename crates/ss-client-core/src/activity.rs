//! What the user is doing, as other members see it: their own words, or the
//! game that this computer found. Nothing is shown on a server until the user
//! turns that server on.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use ss_core::Id;

use crate::v1;

/// The longest activity a server takes, in characters.
pub const MAX_CHARS: usize = 128;

/// The user's choices on this computer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Preferences {
    /// What the user typed. It goes before a game.
    pub custom: Option<Custom>,
    /// Where members see the activity, by [`audience`].
    shown_to: BTreeSet<String>,
    /// Look for games, and show the one being played.
    pub share_games: bool,
    /// Names of games never to show.
    pub hidden_games: BTreeSet<String>,
    /// What the user typed before, newest first, to pick again.
    pub recent: Vec<Recent>,
    /// Games that no store knows, as the user named them.
    pub added_games: Vec<Added>,
}

/// A program that the user says is a game. The path never leaves this
/// computer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Added {
    pub name: String,
    pub program: String,
}

/// How many activities to offer again.
const RECENT: usize = 3;

/// When an activity clears, as the user picks it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Clears {
    HalfHour,
    Hour,
    FourHours,
    Today,
    Never,
}

/// An activity to pick again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recent {
    pub text: String,
    pub clears: Clears,
}

/// A game that is open on this computer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Playing {
    pub name: String,
    pub seconds: u32,
}

/// An activity in the user's own words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Custom {
    pub text: String,
    pub clears: Clears,
    /// When it clears, Unix milliseconds. Absent when the user clears it.
    pub until: Option<i64>,
}

/// The members of `server`, as `account` there. Another profile on the same
/// server starts out hidden.
fn audience(server: &str, account: Id) -> String {
    format!("{server}/{account}")
}

impl Preferences {
    /// Whether members of `server` see the activity of `account`.
    pub fn shows_on(&self, server: &str, account: Id) -> bool {
        self.shown_to.contains(&audience(server, account))
    }

    pub fn show_on(&mut self, server: &str, account: Id, show: bool) {
        let audience = audience(server, account);
        if show {
            self.shown_to.insert(audience);
        } else {
            self.shown_to.remove(&audience);
        }
    }

    /// Hide the activity from `server` for every account.
    pub fn forget(&mut self, server: &str) {
        self.shown_to.retain(|audience| {
            audience
                .rsplit_once('/')
                .is_none_or(|(shown, _)| shown != server)
        });
    }

    /// Show the user's own words from now on, and offer them again later.
    pub fn set_custom(&mut self, custom: Custom) {
        self.recent.retain(|recent| recent.text != custom.text);
        self.recent.insert(
            0,
            Recent {
                text: custom.text.clone(),
                clears: custom.clears,
            },
        );
        self.recent.truncate(RECENT);
        self.custom = Some(custom);
    }

    /// Call `program` the game `name` from now on, and show it.
    pub fn add_game(&mut self, name: String, program: String) {
        self.remove_game(&program);
        self.hidden_games.remove(&name);
        self.added_games.push(Added { name, program });
    }

    pub fn remove_game(&mut self, program: &str) {
        self.added_games.retain(|added| added.program != program);
    }

    /// The user's own words, until they expire.
    pub fn custom(&self, now: i64) -> Option<&Custom> {
        self.custom
            .as_ref()
            .filter(|custom| custom.until.is_none_or(|until| now < until))
    }

    /// The game to show out of the one `found`.
    pub fn game<'a>(&self, found: Option<&'a Playing>) -> Option<&'a Playing> {
        found.filter(|game| self.share_games && !self.hidden_games.contains(&game.name))
    }

    /// The presence to send to `server`, signed in there as `account`.
    pub fn presence(
        &self,
        server: &str,
        account: Option<Id>,
        dnd: bool,
        found: Option<&Playing>,
        now: i64,
    ) -> v1::SetPresence {
        let shown = account.is_some_and(|account| self.shows_on(server, account));
        let custom = self.custom(now).filter(|_| shown);
        let game = self.game(found).filter(|_| shown && custom.is_none());
        v1::SetPresence {
            status: if dnd {
                v1::PresenceStatus::Dnd
            } else {
                v1::PresenceStatus::Online
            } as i32,
            activity: custom
                .map(|custom| custom.text.as_str())
                .or(game.map(|game| game.name.as_str()))
                .unwrap_or_default()
                .to_owned(),
            game_seconds: game.map(|game| game.seconds),
        }
    }
}

/// The presence of a connection that has sent none.
pub fn online() -> v1::SetPresence {
    v1::SetPresence {
        status: v1::PresenceStatus::Online as i32,
        ..v1::SetPresence::default()
    }
}

/// `text` on one line without spaces around it, cut to what a server takes.
pub fn tidy(text: &str) -> String {
    let words = text
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let cut: String = words.chars().take(MAX_CHARS).collect();
    cut.trim_end().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: &str = "home.example:443";

    fn hades() -> Playing {
        Playing {
            name: "Hades II".into(),
            seconds: 60,
        }
    }

    fn dinner(until: Option<i64>) -> Custom {
        Custom {
            text: "Dinner".into(),
            clears: Clears::Hour,
            until,
        }
    }

    fn sent(
        prefs: &Preferences,
        account: Id,
        found: Option<&Playing>,
        now: i64,
    ) -> (String, Option<u32>) {
        let presence = prefs.presence(HOME, Some(account), false, found, now);
        (presence.activity, presence.game_seconds)
    }

    #[test]
    fn nothing_is_shown_until_a_server_is_turned_on_for_that_account() {
        let [own, other] = [(); 2].map(|()| Id::generate());
        let mut prefs = Preferences {
            custom: Some(dinner(None)),
            share_games: true,
            ..Preferences::default()
        };
        assert_eq!(sent(&prefs, own, Some(&hades()), 0), (String::new(), None));
        prefs.show_on(HOME, own, true);
        assert_eq!(sent(&prefs, own, None, 0), ("Dinner".into(), None));
        assert_eq!(sent(&prefs, other, None, 0), (String::new(), None));
        let elsewhere = prefs.presence("elsewhere.example:443", Some(own), false, None, 0);
        assert_eq!(elsewhere.activity, "");
        assert_eq!(prefs.presence(HOME, None, false, None, 0).activity, "");
        prefs.show_on(HOME, other, true);
        prefs.forget("me.example:443");
        assert!(prefs.shows_on(HOME, own));
        prefs.forget(HOME);
        assert_eq!(prefs.shown_to, BTreeSet::new());
    }

    #[test]
    fn own_words_go_before_a_game_until_they_expire() {
        let own = Id::generate();
        let mut prefs = Preferences {
            custom: Some(dinner(Some(100))),
            ..Preferences::default()
        };
        prefs.show_on(HOME, own, true);
        let playing = hades();
        let game = Some(&playing);
        assert_eq!(sent(&prefs, own, game, 99), ("Dinner".into(), None));
        assert_eq!(sent(&prefs, own, game, 100), (String::new(), None), "off");
        prefs.share_games = true;
        assert_eq!(sent(&prefs, own, game, 100), ("Hades II".into(), Some(60)));
        prefs.hidden_games.insert("Hades II".into());
        assert_eq!(sent(&prefs, own, game, 100), (String::new(), None));
    }

    #[test]
    fn do_not_disturb_and_the_activity_leave_each_other_alone() {
        let own = Id::generate();
        let mut prefs = Preferences {
            custom: Some(dinner(None)),
            ..Preferences::default()
        };
        prefs.show_on(HOME, own, true);
        for (dnd, status) in [
            (true, v1::PresenceStatus::Dnd),
            (false, v1::PresenceStatus::Online),
        ] {
            let presence = prefs.presence(HOME, Some(own), dnd, None, 0);
            assert_eq!(presence.status, status as i32);
            assert_eq!(presence.activity, "Dinner");
        }
    }

    #[test]
    fn text_is_one_line_and_fits_a_server() {
        assert_eq!(
            tidy("  Dinner,\n back\u{7} at nine "),
            "Dinner, back at nine"
        );
        assert_eq!(tidy(&"å".repeat(200)).chars().count(), MAX_CHARS);
        assert_eq!(tidy(" \n"), "");
    }

    #[test]
    fn the_last_few_activities_are_offered_again_once_each() {
        let mut prefs = Preferences::default();
        for text in ["one", "two", "three", "one", "four"] {
            prefs.set_custom(Custom {
                text: text.into(),
                ..dinner(None)
            });
        }
        let recent: Vec<_> = prefs.recent.iter().map(|r| r.text.as_str()).collect();
        assert_eq!(recent, ["four", "one", "three"]);
        assert_eq!(prefs.custom(0).unwrap().text, "four");
    }

    #[test]
    fn a_program_has_one_name_and_adding_it_shows_it() {
        let mut prefs = Preferences::default();
        prefs.hidden_games.insert("RuneScape".into());
        prefs.add_game("RuneLite".into(), "c:/runelite.exe".into());
        prefs.add_game("RuneScape".into(), "c:/runelite.exe".into());
        assert_eq!(prefs.added_games.len(), 1);
        assert_eq!(prefs.added_games[0].name, "RuneScape");
        assert_eq!(prefs.hidden_games, BTreeSet::new());
        prefs.remove_game("c:/runelite.exe");
        assert_eq!(prefs.added_games, []);
    }
}
