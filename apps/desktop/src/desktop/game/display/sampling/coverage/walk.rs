//! `aaa_walk_edges`: the analytic antialiasing of an outline that is not
//! convex, by the nonzero winding rule. The edges are kept in a list
//! sorted by `x` (a sentinel at each end holding the clip's sides); each
//! step goes down to the next whole row, or to the next quarter where an
//! edge starts, ends or two edges may cross, and blits the trapezoid
//! between each edge where the winding becomes nonzero and the edge
//! where it returns to zero. A full row is added rather than written
//! where two edges come within a pixel of each other in it.
use crate::desktop::game::display::sampling::coverage::curves::Curve;
use crate::desktop::game::display::sampling::coverage::{
    ACCURACY, Alphas, Edge, FIXED_ONE, MAX_S32, MIN_S32, Trapezoid, ceil_to_fixed, ceil_to_int,
    fixed_alpha, floor_to_int, int_to_fixed, saturating_add, trapezoid_row,
};

/// No neighbor: before the head sentinel.
const NONE: usize = usize::MAX;

/// `SLACK` of `edges_too_close`, a pixel.
const SLACK: i32 = FIXED_ONE;

/// The edges in a doubly linked list over a vector, the head sentinel at
/// 0 and the tail sentinel last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EdgeList {
    /// The sentinels and the edges.
    edges: Vec<Edge>,
    /// `fPrev` of each, [`NONE`] for the head.
    previous: Vec<usize>,
    /// `fNext` of each, [`NONE`] for the tail.
    next: Vec<usize>,
}

impl EdgeList {
    /// The list of `sorted` edges between the head and tail sentinels of
    /// `aaa_fill_path`.
    pub(crate) fn new(sorted: Vec<Edge>) -> Self {
        let head = Edge {
            current_x: MIN_S32,
            dx: 0,
            upper_x: MIN_S32,
            current_y: MIN_S32,
            upper_y: MIN_S32,
            lower_y: MIN_S32,
            dy: MAX_S32,
            winding: 1,
            curve: Curve::Line,
        };
        let mut edges = vec![head];
        edges.extend(sorted);
        edges.push(Edge::tail());
        let count = edges.len();
        let previous = (0..count)
            .map(|index| index.checked_sub(1).unwrap_or(NONE))
            .collect();
        let mut next: Vec<usize> = (1..count).collect();
        next.push(NONE);
        Self {
            edges,
            previous,
            next,
        }
    }

    /// The edge at `index`, a sentinel where there is none.
    fn edge(&self, index: usize) -> Edge {
        self.edges.get(index).copied().unwrap_or(Edge::tail())
    }

    /// The edge at `index` to change.
    fn edge_mut(&mut self, index: usize) -> Option<&mut Edge> {
        self.edges.get_mut(index)
    }

    /// `fPrev` of `index`.
    fn previous(&self, index: usize) -> usize {
        self.previous.get(index).copied().unwrap_or(NONE)
    }

    /// `fNext` of `index`.
    fn next(&self, index: usize) -> usize {
        self.next.get(index).copied().unwrap_or(NONE)
    }

    /// Set `fPrev` of `index`.
    fn set_previous(&mut self, index: usize, value: usize) {
        if let Some(slot) = self.previous.get_mut(index) {
            *slot = value;
        }
    }

    /// Set `fNext` of `index`.
    fn set_next(&mut self, index: usize, value: usize) {
        if let Some(slot) = self.next.get_mut(index) {
            *slot = value;
        }
    }

    /// `remove_edge`.
    fn remove(&mut self, index: usize) {
        let (before, after) = (self.previous(index), self.next(index));
        self.set_next(before, after);
        self.set_previous(after, before);
    }

    /// `insert_edge_after`.
    fn insert_after(&mut self, index: usize, after_me: usize) {
        let following = self.next(after_me);
        self.set_previous(index, after_me);
        self.set_next(index, following);
        self.set_previous(following, index);
        self.set_next(after_me, index);
    }

    /// `backward_insert_edge_based_on_x`.
    fn backward_insert(&mut self, index: usize) {
        let place = self.edge(index).current_x;
        let mut before = self.previous(index);
        while self.previous(before) != NONE && self.edge(before).current_x > place {
            before = self.previous(before);
        }
        if self.next(before) != index {
            self.remove(index);
            self.insert_after(index, before);
        }
    }

    /// `backward_insert_start`.
    fn insert_start(&self, mut before: usize, place: i32) -> usize {
        while self.previous(before) != NONE && self.edge(before).current_x > place {
            before = self.previous(before);
        }
        before
    }

    /// `goY(y, yShift)` of the edge at `index`.
    fn go_y_shifted(&mut self, index: usize, target: i32, shift: i32) {
        if let Some(edge) = self.edge_mut(index) {
            edge.current_y = target;
            edge.current_x = saturating_add(edge.current_x, edge.dx >> shift);
        }
    }

    /// `check_intersection`.
    fn check_intersection(&self, index: usize, next_y: i32, next_next_y: &mut i32) {
        let before = self.previous(index);
        let (earlier, edge) = (self.edge(before), self.edge(index));
        if self.previous(before) != NONE
            && earlier.current_x.wrapping_add(earlier.dx) > edge.current_x.wrapping_add(edge.dx)
        {
            *next_next_y = next_y + (FIXED_ONE >> ACCURACY);
        }
    }

    /// `check_intersection_fwd`.
    fn check_intersection_forward(&self, index: usize, next_y: i32, next_next_y: &mut i32) {
        let after = self.next(index);
        let (edge, later) = (self.edge(index), self.edge(after));
        if self.next(after) != NONE
            && edge.current_x.wrapping_add(edge.dx) > later.current_x.wrapping_add(later.dx)
        {
            *next_next_y = next_y + (FIXED_ONE >> ACCURACY);
        }
    }

    /// `edges_too_close(prev, next, lowerY)`.
    fn too_close(&self, (before, after): (usize, usize), lower_y: i32) -> bool {
        if before == NONE || after == NONE {
            return false;
        }
        let (earlier, later) = (self.edge(before), self.edge(after));
        later.upper_y < lower_y
            && earlier.current_x.wrapping_add(SLACK) >= later.current_x - later.dx.abs()
    }

    /// `insert_new_edges` from `index` at `scan_y`.
    fn insert_new_edges(&mut self, mut index: usize, scan_y: i32, next_next_y: &mut i32) {
        if self.edge(index).upper_y > scan_y {
            update_next_next_y(self.edge(index).upper_y, scan_y, next_next_y);
            return;
        }
        let before = self.previous(index);
        if self.edge(before).current_x <= self.edge(index).current_x {
            while self.edge(index).upper_y <= scan_y {
                self.check_intersection(index, scan_y, next_next_y);
                update_next_next_y(self.edge(index).lower_y, scan_y, next_next_y);
                index = self.next(index);
            }
            update_next_next_y(self.edge(index).upper_y, scan_y, next_next_y);
            return;
        }
        let mut start = self.insert_start(before, self.edge(index).current_x);
        loop {
            let following = self.next(index);
            let mut is_in_place = false;
            loop {
                if self.next(start) == index {
                    is_in_place = true;
                    break;
                }
                let after = self.next(start);
                if self.edge(after).current_x >= self.edge(index).current_x {
                    break;
                }
                start = after;
            }
            if !is_in_place {
                self.remove(index);
                self.insert_after(index, start);
            }
            self.check_intersection(index, scan_y, next_next_y);
            self.check_intersection_forward(index, scan_y, next_next_y);
            update_next_next_y(self.edge(index).lower_y, scan_y, next_next_y);
            start = index;
            index = following;
            if self.edge(index).upper_y > scan_y {
                break;
            }
        }
        update_next_next_y(self.edge(index).upper_y, scan_y, next_next_y);
    }
}

/// `update_next_next_y`.
fn update_next_next_y(scan_y: i32, next_y: i32, next_next_y: &mut i32) {
    if scan_y > next_y && scan_y < *next_next_y {
        *next_next_y = scan_y;
    }
}

/// `edges_too_close(prevRite, ul, ll)`.
const fn rite_too_close(previous_rite: i32, upper: i32, lower: i32) -> bool {
    previous_rite > floor_to_int(upper) || previous_rite > floor_to_int(lower)
}

/// `aaa_walk_edges` of a path that is not inverse, by the nonzero
/// winding rule, from `start_y` to `stop_y`, within `left_clip` and
/// `right_clip` in 16.16; `skips_intersections` where the path has more
/// points than twice its rows; `forced_runs` (`forceRLE`, under an
/// antialiased clip) adds every row rather than writing full ones. The flush of the run blitter at each row
/// is the target's at the end ([`Alphas::flush_runs`]).
#[expect(
    clippy::too_many_lines,
    reason = "One function of the original, statement by statement"
)]
pub(crate) fn walk_edges(
    list: &mut EdgeList,
    target: &mut Alphas,
    (start_y, stop_y): (i32, i32),
    (left_clip, right_clip): (i32, i32),
    (skips_intersections, forced_runs): (bool, bool),
) {
    let head = 0;
    let tail = list.edges.len() - 1;
    for (index, place) in [(head, left_clip), (tail, right_clip)] {
        if let Some(edge) = list.edge_mut(index) {
            edge.current_x = place;
            edge.upper_x = place;
        }
    }
    let mut scan_y = list
        .edge(list.next(head))
        .upper_y
        .max(int_to_fixed(start_y));
    let mut next_next_y = MAX_S32;
    let mut edge_index = list.next(head);
    while list.edge(edge_index).upper_y <= scan_y {
        if let Some(edge) = list.edge_mut(edge_index) {
            edge.go_y(scan_y);
        }
        update_next_next_y(list.edge(edge_index).lower_y, scan_y, &mut next_next_y);
        edge_index = list.next(edge_index);
    }
    update_next_next_y(list.edge(edge_index).upper_y, scan_y, &mut next_next_y);
    loop {
        let mut winding = 0_i32;
        let mut in_interval = false;
        let mut previous_x = list.edge(head).current_x;
        let mut next_y = next_next_y.min(ceil_to_fixed(scan_y + 1));
        let mut current = list.next(head);
        let mut left_edge = head;
        let mut left = left_clip;
        let mut left_slope = 0;
        let mut previous_rite = floor_to_int(left_clip);
        next_next_y = MAX_S32;
        let mut shift = 0;
        if (next_y - scan_y) & (FIXED_ONE >> 2) != 0 {
            shift = 2;
            next_y = scan_y + (FIXED_ONE >> 2);
        } else if (next_y - scan_y) & (FIXED_ONE >> 1) != 0 {
            shift = 1;
        }
        let full = fixed_alpha(next_y - scan_y);
        while list.edge(current).upper_y <= scan_y {
            winding += i32::from(list.edge(current).winding);
            let was_in_interval = in_interval;
            in_interval = winding != 0;
            let is_left = in_interval && !was_in_interval;
            let is_rite = !in_interval && was_in_interval;
            if is_rite {
                let rite = list.edge(current).current_x;
                list.go_y_shifted(current, next_y, shift);
                let next_left = left_clip.max(list.edge(left_edge).current_x);
                let rite = right_clip.min(rite);
                let next_rite = right_clip.min(list.edge(current).current_x);
                let is_close = full == u8::MAX
                    && (rite_too_close(previous_rite, left, list.edge(left_edge).current_x)
                        || list.too_close((current, list.next(current)), next_y));
                target.no_real_blitter = forced_runs || is_close;
                trapezoid_row(
                    target,
                    scan_y >> 16,
                    Trapezoid {
                        upper_left: left,
                        upper_right: rite,
                        lower_left: next_left,
                        lower_right: next_rite,
                        left_slope,
                        right_slope: list.edge(current).dy,
                    },
                    full,
                );
                target.no_real_blitter = false;
                previous_rite = ceil_to_int(rite.max(list.edge(current).current_x));
            } else {
                if is_left {
                    left = list.edge(current).current_x.max(left_clip);
                    left_slope = list.edge(current).dy;
                    left_edge = current;
                }
                list.go_y_shifted(current, next_y, shift);
            }
            let following = list.next(current);
            while list.edge(current).lower_y <= next_y {
                let is_stepped = list.edge_mut(current).is_some_and(Edge::step_curve);
                if !is_stepped {
                    break;
                }
            }
            if list.edge(current).lower_y <= next_y {
                list.remove(current);
            } else {
                update_next_next_y(list.edge(current).lower_y, next_y, &mut next_next_y);
                let new_x = list.edge(current).current_x;
                if new_x < previous_x {
                    list.backward_insert(current);
                } else {
                    previous_x = new_x;
                }
                if !skips_intersections {
                    list.check_intersection(current, next_y, &mut next_next_y);
                }
            }
            current = following;
        }
        if in_interval {
            let is_close =
                full == u8::MAX && list.too_close((list.previous(left_edge), left_edge), next_y);
            target.no_real_blitter = forced_runs || is_close;
            trapezoid_row(
                target,
                scan_y >> 16,
                Trapezoid {
                    upper_left: left,
                    upper_right: right_clip,
                    lower_left: left_clip.max(list.edge(left_edge).current_x),
                    lower_right: right_clip,
                    left_slope,
                    right_slope: 0,
                },
                full,
            );
            target.no_real_blitter = false;
        }
        scan_y = next_y;
        if scan_y >= int_to_fixed(stop_y) {
            break;
        }
        list.insert_new_edges(current, scan_y, &mut next_next_y);
    }
}
