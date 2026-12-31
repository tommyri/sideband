//! Joins in flight. A join waits for its server without holding a lock that
//! leaving needs. Whatever ends it (leaving, choosing another room, leaving
//! the server) says so here instead of waiting for it.
use crate::types::ApiError;
use ss_core::Id;
use ss_net::pins::ServerId;
use tokio::sync::{Mutex, MutexGuard, watch};

/// The last choice of a voice room.
#[derive(Default)]
struct Choice {
    /// Changes when someone chooses another room or leaves. A join goes on
    /// only while this is the number it started with.
    number: u64,
    room: Option<(ServerId, Id)>,
    /// Someone asked for it just now; see [`Joins::begin_if_idle`].
    asked: bool,
    /// Joins that have not ended.
    joins: usize,
}

#[derive(Default)]
pub(crate) struct Joins {
    choice: watch::Sender<Choice>,
    turn: Mutex<()>,
}

impl Joins {
    /// Choose a room, which ends every join for another one. Call this before
    /// the first wait, so that the order of the choices is the order in which
    /// the person made them.
    pub fn begin(&self, server: &ServerId, channel: Id) -> Join<'_> {
        let room = Some((server.clone(), channel));
        let mut number = 0;
        let ended = self.choice.subscribe();
        self.choice.send_modify(|choice| {
            // A second request for the room that is being joined shares its fate.
            if choice.joins == 0 || choice.room != room {
                choice.number += 1;
                choice.room = room;
            }
            choice.asked = true;
            choice.joins += 1;
            number = choice.number;
        });
        Join {
            joins: self,
            ended,
            number,
        }
    }

    /// Like [`Self::begin`], for a join that nobody asked for just now. It
    /// never ends another one.
    pub fn begin_if_idle(&self, server: &ServerId, channel: Id) -> Option<Join<'_>> {
        let mut number = None;
        let ended = self.choice.subscribe();
        self.choice.send_if_modified(|choice| {
            if choice.joins > 0 {
                return false;
            }
            choice.number += 1;
            choice.room = Some((server.clone(), channel));
            choice.asked = false;
            choice.joins = 1;
            number = Some(choice.number);
            true
        });
        number.map(|number| Join {
            joins: self,
            ended,
            number,
        })
    }

    /// End every join, or those on one server.
    pub fn cancel(&self, only_server: Option<&str>) {
        self.cancel_if(only_server, |_| true);
    }

    /// Like [`Self::cancel`], for a join that nobody asked for. A leave that
    /// had to wait ends one that began meanwhile, but never a later choice.
    pub fn cancel_unasked(&self, only_server: Option<&str>) {
        self.cancel_if(only_server, |choice| !choice.asked);
    }

    fn cancel_if(&self, only_server: Option<&str>, ends: impl Fn(&Choice) -> bool) {
        self.choice.send_if_modified(|choice| {
            let named = ends(choice)
                && choice.room.as_ref().is_some_and(|(server, _)| {
                    only_server.is_none_or(|only| only == server.as_str())
                });
            if named {
                choice.number += 1;
                choice.room = None;
            }
            named
        });
    }

    /// One join at a time has the audio devices, and none while they are
    /// tested or their settings change. This also waits for a session that was
    /// given up to close them, which leaving does not. It can take as long as
    /// a server needs to answer, so nothing that ends a join may wait here.
    /// Take it before `operations`, never after.
    pub async fn turn(&self) -> MutexGuard<'_, ()> {
        let turn = self.turn.lock().await;
        ss_client_core::voice::released().await;
        turn
    }

    /// Whether a join has the turn or waits for it.
    pub fn any(&self) -> bool {
        self.choice.borrow().joins > 0
    }

    pub fn try_turn(&self) -> Option<MutexGuard<'_, ()>> {
        self.turn.try_lock().ok()
    }
}

/// One request to be in a voice room.
pub(crate) struct Join<'a> {
    joins: &'a Joins,
    ended: watch::Receiver<Choice>,
    number: u64,
}

impl Join<'_> {
    /// Fails once the person left or chose another room. Check again under
    /// the voice lock before the session is published.
    pub fn check(&self) -> Result<(), ApiError> {
        if self.ended.borrow().number == self.number {
            Ok(())
        } else {
            Err(cancelled())
        }
    }

    /// Wait for `work` unless the join is ended first, which drops `work`.
    pub async fn run<T>(&self, work: impl Future<Output = T>) -> Result<T, ApiError> {
        let mut ended = self.ended.clone();
        tokio::select! {
            biased;
            // An error means the app state is gone, which ends the join too.
            _ = ended.wait_for(|choice| choice.number != self.number) => Err(cancelled()),
            result = work => Ok(result),
        }
    }
}

impl Drop for Join<'_> {
    fn drop(&mut self) {
        self.joins.choice.send_if_modified(|choice| {
            choice.joins -= 1;
            false
        });
    }
}

/// Not a failure: the webview shows nothing for this code.
fn cancelled() -> ApiError {
    ApiError::new("voice_cancelled", "You left voice or chose another room.")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(name: &str) -> ServerId {
        ServerId::new(name, 443).unwrap()
    }

    #[test]
    fn the_last_choice_ends_the_others() {
        let joins = Joins::default();
        let (home, away) = (server("home.example"), server("away.example"));
        let (one, two) = (Id::generate(), Id::generate());
        let first = joins.begin(&home, one);
        assert!(first.check().is_ok());
        let second = joins.begin(&home, two);
        assert!(first.check().is_err() && second.check().is_ok());
        let third = joins.begin(&away, two);
        assert!(second.check().is_err() && third.check().is_ok());
        // The first room again is a new choice, not the first join.
        let fourth = joins.begin(&home, one);
        assert!(first.check().is_err() && third.check().is_err());
        assert!(fourth.check().is_ok());
    }

    #[test]
    fn requests_for_one_room_share_a_join_until_someone_leaves() {
        let joins = Joins::default();
        let (home, room) = (server("home.example"), Id::generate());
        let first = joins.begin(&home, room);
        let again = joins.begin(&home, room);
        assert!(first.check().is_ok() && again.check().is_ok());
        joins.cancel(None);
        assert!(first.check().is_err() && again.check().is_err());
        let later = joins.begin(&home, room);
        assert!(first.check().is_err() && later.check().is_ok());
    }

    #[test]
    fn a_leave_that_waited_ends_a_follow_but_no_later_choice() {
        let joins = Joins::default();
        let (home, room) = (server("home.example"), Id::generate());
        let follow = joins.begin_if_idle(&home, room).unwrap();
        joins.cancel_unasked(Some(server("away.example").as_str()));
        assert!(follow.check().is_ok());
        joins.cancel_unasked(None);
        assert!(follow.check().is_err());
        drop(follow);
        // Someone chooses the room that voice was following to.
        let follow = joins.begin_if_idle(&home, room).unwrap();
        let chosen = joins.begin(&home, room);
        joins.cancel_unasked(None);
        assert!(follow.check().is_ok() && chosen.check().is_ok());
        joins.cancel(None);
        assert!(follow.check().is_err() && chosen.check().is_err());
    }

    #[test]
    fn leaving_a_server_ends_only_joins_there() {
        let joins = Joins::default();
        let join = joins.begin(&server("home.example"), Id::generate());
        joins.cancel(Some(server("away.example").as_str()));
        assert!(join.check().is_ok());
        joins.cancel(Some(server("home.example").as_str()));
        assert!(join.check().is_err());
    }

    #[test]
    fn a_join_nobody_asked_for_never_ends_another() {
        let joins = Joins::default();
        let (home, room) = (server("home.example"), Id::generate());
        let join = joins.begin(&home, room);
        assert!(joins.begin_if_idle(&home, room).is_none());
        assert!(join.check().is_ok());
        // One that was ended still holds the devices until it is gone.
        joins.cancel(None);
        assert!(joins.begin_if_idle(&home, room).is_none());
        drop(join);
        let idle = joins.begin_if_idle(&home, room).unwrap();
        let chosen = joins.begin(&home, Id::generate());
        assert!(idle.check().is_err() && chosen.check().is_ok());
    }

    #[tokio::test]
    async fn an_ended_join_stops_waiting_even_when_its_work_is_done() {
        let joins = Joins::default();
        let join = joins.begin(&server("home.example"), Id::generate());
        assert_eq!(join.run(std::future::ready(1)).await.unwrap(), 1);
        joins.cancel(None);
        let late = join.run(std::future::ready(1)).await;
        assert_eq!(late.unwrap_err().code, "voice_cancelled");
    }
}
