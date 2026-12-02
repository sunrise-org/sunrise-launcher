//! What the cat says when it is clicked, and how long the speech bubble over it lasts. A click
//! gets a random line, never the one before. Clicked again within `WINDOW` it escalates, line by
//! line through one of a few sequences, until it leaves; a pause longer than that starts it over. The state is plain data, so
//! the choice of line is tested without a window.
use crate::i18n::tr_key;

/// The lines it says at a first click, picked at random.
pub(super) const LINES: &[&str] = &[
    tr_key("Go annoy another cat, fatzo."),
    tr_key("Touch me again and I'm telling the mods."),
    tr_key("Have you tried turning your profile off and on again?"),
    tr_key("I've crashed more times than your game. On purpose."),
    tr_key("Bold of you to assume I'm a decoration."),
    tr_key("I'm not lost. The world is."),
    tr_key("Wow. Clicking a cat. Peak gameplay."),
    tr_key("Don't you have a game to lose?"),
    tr_key("My nine lives, and you waste one of them."),
    tr_key("Go build a dirt house or something."),
    tr_key("Your build is older than my litter box."),
    tr_key("I've seen creepers with better manners."),
    tr_key("Click me again and I'm sitting on your keyboard."),
    tr_key("You have the aim of a skeleton with no bow."),
    tr_key("Imagine needing a launcher to have fun."),
    tr_key("I'd say nice base, but I've seen it."),
    tr_key("Wow, a click. Truly the hardest thing you've done all day."),
    tr_key("Even the villagers think you're weird."),
    tr_key("I'm not ignoring you. I'm just better than you."),
    tr_key("You smell like a zombie that gave up."),
    tr_key("Go touch grass. Real grass. Not the block."),
    tr_key("My whiskers have more FPS than your game."),
];

/// What the first cat says instead, now and then, while a friend is out with it.
pub(super) const COMPANY: &[&str] = &[
    tr_key("Don't click me, click the ugly one."),
    tr_key("We were having a moment. Read the room."),
    tr_key("I only brought them so you'd have two cats to annoy."),
    tr_key("They're not my friend. They just follow me."),
    tr_key("Two cats and still no one likes you."),
    tr_key("Go pester the other one, they're dumber."),
];

/// What the friend says when it is clicked.
pub(super) const FRIEND_LINES: &[&str] = &[
    tr_key("I'm just here for the snacks."),
    tr_key("I'm the backup cat. Back off."),
    tr_key("Wrong cat. The angry one's over there."),
    tr_key("I didn't sign up for clicks."),
    tr_key("Do I look like a button to you?"),
    tr_key("I'm only here because the other one owes me money."),
    tr_key("Hi. Bye. Go away."),
    tr_key("Everyone always clicks me second. Rude."),
];

/// What it says to clicks that come in a row, in four ways of the same arc (mild, annoyed,
/// warning, gone). One is picked at random when the pestering starts; the last line of each
/// sends the cat away.
pub(super) const ESCALATIONS: [[&str; 4]; 4] = [
    [
        tr_key("…what."),
        tr_key("Stop that."),
        tr_key("I'm warning you."),
        tr_key("That's it, I'm leaving."),
    ],
    [
        tr_key("Hm?"),
        tr_key("Seriously?"),
        tr_key("Last warning, human."),
        tr_key("Fine. I'm out."),
    ],
    [
        tr_key("Oh, you again."),
        tr_key("Cats are not touchscreens."),
        tr_key("One more poke and I file a report."),
        tr_key("Goodbye, menace."),
    ],
    [
        tr_key("Is this your whole hobby?"),
        tr_key("I'm trying to nap here."),
        tr_key("Touch me again, I dare you."),
        tr_key("Enough. I'm taking my nap elsewhere."),
    ],
];

/// A click this soon after the one before it counts as the same pestering, in ms.
pub(super) const WINDOW: f32 = 4000.;
const FADE_IN: f32 = 180.;
const FADE_OUT: f32 = 300.;

/// How long a bubble of a line `chars` long lives in ms, fades included: a base and a little
/// per character so a longer line can be read, but never more than the cap.
pub(super) fn lasts(chars: usize) -> f32 {
    (2800. + 45. * chars as f32).min(5500.)
}

/// How many clicks a random line sits out after it was said.
const REST: usize = 4;

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub(super) struct Talk {
    last_click: Option<f32>,
    /// How many lines of the escalation it has said.
    stage: usize,
    /// Which of the escalations it is saying, once the pestering has started.
    sequence: usize,
    /// The random lines said last, newest first: none of them comes again until it has sat out
    /// [`REST`] clicks.
    recent: [Option<usize>; REST],
}

/// One answer to a click: the line (an English key, for `tr`) and whether the cat leaves after it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Said {
    pub(super) line: &'static str,
    pub(super) leaves: bool,
}

/// The cat's answer to a click at `now` (ms), and the state after it. `roll` is a number in
/// `0..1` that picks the random line from `lines` (more than [`REST`] of them), or which
/// escalation starts.
pub(super) fn next_line(
    talk: Talk,
    now: f32,
    roll: f32,
    lines: &'static [&'static str],
) -> (Said, Talk) {
    let pestered = talk.last_click.is_some_and(|at| now - at <= WINDOW);
    if pestered {
        // The first quick click picks the escalation; the rest follow it.
        let sequence = if talk.stage == 0 {
            let k = (roll.clamp(0., 0.999_999) * ESCALATIONS.len() as f32) as usize;
            k.min(ESCALATIONS.len() - 1)
        } else {
            talk.sequence
        };
        let steps = &ESCALATIONS[sequence];
        let line = steps[talk.stage.min(steps.len() - 1)];
        let leaves = talk.stage + 1 >= steps.len();
        let next = if leaves {
            // It is gone; whatever comes back starts from nothing but the lines it just said.
            Talk {
                recent: talk.recent,
                ..Talk::default()
            }
        } else {
            Talk {
                last_click: Some(now),
                stage: talk.stage + 1,
                sequence,
                recent: talk.recent,
            }
        };
        return (Said { line, leaves }, next);
    }
    // One of the lines not said in the last few clicks, spread evenly over them.
    let open: Vec<usize> = (0..lines.len())
        .filter(|n| !talk.recent.contains(&Some(*n)))
        .collect();
    let k = ((roll.clamp(0., 0.999_999) * open.len() as f32) as usize).min(open.len() - 1);
    let pick = open[k];
    let said = Said {
        line: lines[pick],
        leaves: false,
    };
    let next = Talk {
        last_click: Some(now),
        stage: 0,
        sequence: 0,
        recent: [Some(pick), talk.recent[0], talk.recent[1], talk.recent[2]],
    };
    (said, next)
}

/// The bubble's opacity `t` ms after it began, when it lives `lasts` ms, or none once it is
/// over. Under reduced motion it is simply there and then gone.
pub(super) fn bubble_alpha(t: f32, lasts: f32, still: bool) -> Option<f32> {
    if !(0. ..lasts).contains(&t) {
        return None;
    }
    if still {
        return Some(1.);
    }
    Some((t / FADE_IN).min((lasts - t) / FADE_OUT).clamp(0., 1.))
}

/// A speech bubble: the line it shows, when it began on the cat's clock, and how long it lives.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Bubble {
    pub(super) line: &'static str,
    pub(super) since: f32,
    pub(super) lasts: f32,
}
