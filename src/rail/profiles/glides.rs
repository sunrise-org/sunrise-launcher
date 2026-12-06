//! How the sidebar's list moves: where each profile was last listed, the glide a move gives the
//! rows it swapped, and the runs of rows that glide together.
use super::*;

#[cfg(test)]
mod tests;

/// Where each profile was last listed, and the glide the last move gave the rows it swapped.
#[derive(Default)]
pub(super) struct Glides {
    /// The ids in the order the list was last drawn.
    order: Vec<String>,
    /// Counts the moves: a row's glide plays once under its own animation id.
    moves: usize,
    /// The groups in the order the list was last drawn.
    groups: Vec<String>,
    /// Per swapped row (and group heading, by `group:<name>`), the move that last glided it and
    /// how far above (negative) or below (positive) its new place it started, in px. Rows never
    /// moved are absent.
    started: HashMap<String, (usize, f32)>,
}

thread_local! {
    pub(super) static GLIDES: RefCell<Glides> = RefCell::new(Glides::default());
    /// The profile the list last scrolled to show: it scrolls again only when another is selected.
    pub(super) static SHOWN: RefCell<Option<String>> = const { RefCell::new(None) };
}

impl Glides {
    /// Notes the order even when glides are suppressed, so only later moves can animate.
    pub(super) fn note_frame(
        &mut self,
        ids: &[String],
        order: &[String],
        shown: &HashMap<String, (usize, Vec<String>)>,
        step: f32,
        head: f32,
        animate: bool,
    ) -> &HashMap<String, (usize, f32)> {
        if !animate {
            // The animation elements are absent on this frame. Keeping an old offset would
            // start it over when those elements are drawn again with fresh animation state.
            self.started.clear();
            if self.order != ids {
                self.order = ids.to_vec();
            }
            if self.groups != order {
                self.groups = order.to_vec();
            }
            return &self.started;
        }
        let before = self.moves;
        self.note(ids, step);
        // A group moved changes the profiles' order too: only the group's glide plays.
        if self.note_groups(order, shown, step, head) && self.moves > before + 1 {
            self.started.retain(|_, (moved, _)| *moved != before + 1);
        }
        &self.started
    }

    /// Notes the list drawn now as `ids`. When it is the last one with two neighbours swapped
    /// (a profile moved up or down), those two rows start a glide from where they were, `step` px
    /// per place. Any other change (a profile made, renamed, deleted) snaps, as before.
    fn note(&mut self, ids: &[String], step: f32) {
        let swapped = crate::widgets::glide::swapped(&self.order, ids);
        if let Some((first, second)) = swapped {
            self.moves += 1;
            // The one now above was below, so it starts `step` lower; the other the reverse.
            self.started.insert(ids[first].clone(), (self.moves, step));
            self.started
                .insert(ids[second].clone(), (self.moves, -step));
        }
        if self.order != ids {
            self.order = ids.to_vec();
        }
    }

    /// Notes the groups drawn now as `order`, each with the rows it shows and their ids in
    /// `shown`. When it is the last order with two neighbouring groups swapped (a group moved up
    /// or down), both groups, their headings and rows start a glide from where they were: the
    /// other group's rows (`step` px each) and heading (`head`) away. True for such a move.
    fn note_groups(
        &mut self,
        order: &[String],
        shown: &HashMap<String, (usize, Vec<String>)>,
        step: f32,
        head: f32,
    ) -> bool {
        let swapped = crate::widgets::glide::swapped(&self.groups, order);
        let moved = swapped.is_some();
        if let Some((first, second)) = swapped {
            self.moves += 1;
            let (upper, lower) = (&order[first], &order[second]);
            let extent =
                |group: &String| shown.get(group).map_or(0, |(rows, _)| *rows) as f32 * step + head;
            // The one now above was below, so it starts lower by the other's extent.
            for (group, from) in [(upper, extent(lower)), (lower, -extent(upper))] {
                self.started
                    .insert(format!("group:{group}"), (self.moves, from));
                for id in shown.get(group).into_iter().flat_map(|(_, ids)| ids) {
                    self.started.insert(id.clone(), (self.moves, from));
                }
            }
        }
        if self.groups != order {
            self.groups = order.to_vec();
        }
        moved
    }
}

/// `entry` held `from` px off its place at the start of a glide (`widgets::glide`).
pub(super) fn glide(entry: Stateful<Div>, id: &str, started: (usize, f32)) -> AnyElement {
    crate::widgets::glide::glide(entry, "profile-glide", id, started)
}

/// A group's rows while the list is built, until its last one is known.
pub(super) struct Run {
    pub(super) group: String,
    /// Where its heading is among the list's children.
    pub(super) heading_at: usize,
    pub(super) rows: Vec<AnyElement>,
    /// Which of `rows` is the selected profile's.
    pub(super) selected: Option<usize>,
    /// Folded and at rest, so its rows aren't built.
    pub(super) hidden: bool,
    /// Its fold is turning over: the rows sit in a box whose height follows this ease.
    pub(super) fade: Option<crate::motion::Fade>,
    /// How much of a folded group shows while the sidebar folds (its rows slide in as the
    /// sidebar shuts, where there is no heading to open them by): 1 for any other group.
    pub(super) part: f32,
    /// The height of all its rows, in px.
    pub(super) height: f32,
}

/// Puts a finished group's rows in the list: straight in, in one box whose height eases between
/// shut and full while its fold turns over, or not at all when it is folded. The box holds the
/// space of the list's gap above it with it as it shuts, so folded it takes none, and what comes
/// after follows its height with nothing overlapping.
pub(super) fn finish_run(
    run: Option<Run>,
    items: &mut Vec<AnyElement>,
    selected_at: &mut Option<usize>,
) {
    let Some(run) = run else {
        return;
    };
    let at = items.len();
    if let Some(fade) = run.fade {
        if run.selected.is_some() {
            *selected_at = Some(at);
        }
        let height = run.height;
        let rows = div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(ROW_GAP))
            .overflow_hidden()
            .children(run.rows);
        items.push(fade.play(
            &SharedString::from(format!("group-fold-{}", run.group)),
            rows,
            move |d, open| {
                let open = open.clamp(0., 1.);
                d.h(px(height * open)).mt(px(-ROW_GAP * (1. - open)))
            },
        ));
        return;
    }
    if let Some(row) = run.selected {
        *selected_at = Some(at + row);
    }
    if run.part < 1. {
        let (height, part) = (run.height, run.part.max(0.));
        items.push(
            div()
                .flex_none()
                .flex()
                .flex_col()
                .gap(px(ROW_GAP))
                .overflow_hidden()
                .h(px(height * part))
                .mt(px(-ROW_GAP * (1. - part)))
                .children(run.rows)
                .into_any_element(),
        );
        return;
    }
    items.extend(run.rows);
}
