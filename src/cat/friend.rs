//! Now and then a visiting cat brings a friend, in another coat: it walks out from behind Play
//! after the first, sits a little further along the bar, and goes home when the first does.
//! Once in a while during a visit the two make a heart: the first turns round, the friend comes
//! over and sits back to back with it, and their tails rise and cross into a heart. After Joeypc6's Sunny Lyrics cats (`src/game/cats.rs`).
use super::outing::{FRAME, SPEED, STEP_FRAME, STRIDE};
use super::talk::{lasts, next_line, Bubble, Talk, FRIEND_LINES};
use super::*;

/// How often a visit brings a friend, and how often a visit with one has a heart.
const COMES_ALONG: f32 = 0.35;
const HEARTS: f32 = 0.6;
/// For the heart the friend sits this far further out than the first cat (34 sprite pixels:
/// back to back, their tails start 10 sprite pixels apart).
const HEART_GAP: f32 = 34. * SIZE;
/// How long the heart lasts: the `heart` action's length.
const HEART_LENGTH: f32 = 4250.;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Place {
    /// `from` and `to` are how far out of hiding it is, in px, as the first cat's are.
    Walk {
        from: f32,
        to: f32,
        since: f32,
    },
    Sit {
        at: f32,
    },
    /// Back to back with the first cat, playing the heart since `since`.
    Heart {
        at: f32,
        since: f32,
    },
}

pub(super) struct Friend {
    pub(super) cat: Cat,
    /// Where it sits for the visit.
    seat: f32,
    place: Place,
    /// When it may come over for the heart (never, for a visit without one).
    heart_at: f32,
    /// How it answers clicks, and the bubble it is saying one in.
    talk: Talk,
    pub(super) bubble: Option<Bubble>,
}

/// What to draw of the friend: how far out it is, its pose, and whether it faces left.
pub(super) struct FriendView {
    pub(super) out: f32,
    pub(super) pose: Pose,
    pub(super) left: bool,
}

impl Friend {
    /// A friend for the cat in `host` visiting at `at`, if this visit brings one and there is
    /// room for it beyond the first cat in `room`.
    pub(super) fn maybe(host: &mut Outing, at: f32, room: f32, now: f32) -> Option<Friend> {
        if host.cat.random.next() >= COMES_ALONG {
            return None;
        }
        let seat = (at + WIDTH + host.cat.random.span([8., 60.])).min(room);
        if seat < at + WIDTH {
            return None;
        }
        // Another coat than the first cat's.
        let first = CATS
            .iter()
            .position(|w| std::ptr::eq(w.coat, host.cat.ways.coat))
            .unwrap_or(0);
        let pick = 1 + (host.cat.random.next() * (CATS.len() - 1) as f32) as usize;
        let ways = &CATS[(first + pick.min(CATS.len() - 1)) % CATS.len()];
        let heart_at = if host.cat.random.next() < HEARTS {
            now + host.cat.random.span([9000., 24000.])
        } else {
            f32::INFINITY
        };
        let seed = (host.cat.random.next() * 1e9) as u64;
        Some(Friend {
            cat: Cat::new(ways, seed),
            seat: (seat / SIZE).round() * SIZE,
            place: Place::Walk {
                from: 0.,
                to: (seat / SIZE).round() * SIZE,
                since: now,
            },
            heart_at,
            talk: Talk::default(),
            bubble: None,
        })
    }

    /// Whether a click reaches it: only while it sits (not on its way, nor in the heart).
    pub(super) fn listens(&self) -> bool {
        matches!(self.place, Place::Sit { .. })
    }

    /// A click on the friend at `now`: it says one of its lines. The last of an escalation
    /// sends it home, and the heart is off.
    pub(super) fn speak(&mut self, now: f32) {
        let Place::Sit { at } = self.place else {
            return;
        };
        let roll = self.cat.random.next();
        let (said, talk) = next_line(self.talk, now, roll, FRIEND_LINES);
        self.talk = talk;
        self.bubble = Some(Bubble {
            line: said.line,
            since: now,
            lasts: lasts(crate::i18n::tr(said.line).chars().count()),
        });
        self.cat.pet(now);
        if said.leaves {
            self.heart_at = f32::INFINITY;
            self.walk_to(at, 0., now);
        }
    }

    /// Whether this visit will have a heart.
    #[cfg(test)]
    pub(super) fn hearts(&self) -> bool {
        self.heart_at.is_finite()
    }

    fn out(&self, now: f32) -> f32 {
        match self.place {
            Place::Walk { from, to, since } => {
                let gone = ((now - since) * SPEED).min((to - from).abs());
                from + gone * (to - from).signum()
            }
            Place::Sit { at } | Place::Heart { at, .. } => at,
        }
    }

    /// Moves the friend on to `now`, beside `host`. False once it has gone home.
    pub(super) fn step(&mut self, host: &mut Outing, now: f32) -> bool {
        if self.bubble.is_some_and(|b| now - b.since >= b.lasts) {
            self.bubble = None;
        }
        let Scene::Visit { at: host_at, .. } = host.scene else {
            // The first cat is leaving or gone: the friend walks home too, unless the first
            // left without a walk (it hid at once), when so does the friend.
            host.turned = false;
            if !matches!(host.scene, Scene::Walk { .. }) {
                return false;
            }
            return match self.place {
                Place::Walk { to, .. } if to <= 0. => !self.arrived(now),
                _ => {
                    self.place = Place::Walk {
                        from: self.out(now),
                        to: 0.,
                        since: now,
                    };
                    true
                }
            };
        };
        match self.place {
            Place::Walk { to, .. } if self.arrived(now) => {
                if to <= 0. {
                    return false;
                }
                self.cat.state = State::Sit;
                self.cat.playing = None;
                if to == host_at + HEART_GAP && host.turned {
                    // Back to back: both play the heart, in step.
                    if host.cat.play("heart", now) && self.cat.play("heart", now) {
                        self.place = Place::Heart { at: to, since: now };
                    } else {
                        host.turned = false;
                        self.walk_to(to, self.seat, now);
                    }
                } else {
                    self.cat.next_at = now + self.cat.random.span([900., 2200.]);
                    self.place = Place::Sit { at: to };
                }
            }
            Place::Walk { .. } => {}
            Place::Sit { at } => {
                self.cat.advance(now);
                if now >= self.heart_at && host.cat.ready() && self.cat.ready() {
                    self.heart_at = f32::INFINITY;
                    host.turned = true;
                    self.walk_to(at, host_at + HEART_GAP, now);
                }
            }
            Place::Heart { at, since } => {
                self.cat.advance(now);
                if now - since >= HEART_LENGTH {
                    host.turned = false;
                    self.walk_to(at, self.seat, now);
                }
            }
        }
        true
    }

    fn walk_to(&mut self, from: f32, to: f32, now: f32) {
        self.place = Place::Walk {
            from,
            to,
            since: now,
        };
    }

    fn arrived(&self, now: f32) -> bool {
        match self.place {
            Place::Walk { from, to, since } => (now - since) * SPEED >= (to - from).abs(),
            _ => false,
        }
    }

    pub(super) fn view(&self, now: f32) -> FriendView {
        match self.place {
            Place::Walk { from, to, since } => {
                let t = now - since;
                FriendView {
                    out: self.out(now),
                    pose: with(
                        SIT,
                        &[(WALK, t * STRIDE), (TAIL_SWAY, (t * STRIDE * 0.5).sin())],
                    ),
                    left: to > from,
                }
            }
            Place::Sit { at } | Place::Heart { at, .. } => FriendView {
                out: at,
                pose: self.cat.pose(now),
                left: true,
            },
        }
    }

    /// How long until the friend next needs a look.
    pub(super) fn next_change(&self, now: f32) -> Duration {
        // A bubble fading in or out wants a frame at the walking pace.
        if self.bubble.is_some() {
            return STEP_FRAME;
        }
        match self.place {
            Place::Walk { .. } => STEP_FRAME,
            Place::Heart { .. } => FRAME,
            Place::Sit { .. } => {
                let at = self.cat.next_change().map(|at| at.min(self.heart_at));
                at.map_or(FRAME, |at| {
                    Duration::from_secs_f32((at - now).max(0.) / 1000.)
                })
            }
        }
    }
}
