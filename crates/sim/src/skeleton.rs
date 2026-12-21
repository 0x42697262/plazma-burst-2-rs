#[derive(Debug, Clone, Copy)]
pub(crate) enum Point {
    Toe,
    First,
    Second,
    Front,
    Back,
    Torso,
    Head,
    End,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Limit {
    Fixed,
    Min,
    Max,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Link(
    pub(crate) Point,
    pub(crate) Point,
    pub(crate) Limit,
    pub(crate) f64,
    pub(crate) f64,
);

/// `flash/pb2_re34_fla/MainTimeline.as:9919–9938`.
/// Player constraints in creation order at game/scripts/frame2.js:7804–7834.
/// Default strength follows lines 7154–7157. Torso and neck lengths follow 363–364.
pub(crate) const LINKS: [Link; 20] = {
    use crate::skeleton::{
        Limit::{Fixed, Max, Min},
        Point::{Back, End, First, Front, Head, Second, Toe, Torso},
    };
    [
        Link(Toe, First, Max, 31., 1.),
        Link(Toe, Second, Max, 31., 1.),
        Link(Toe, First, Min, 20., 1.),
        Link(Toe, Second, Min, 20., 1.),
        Link(Toe, First, Fixed, 29., 0.1),
        Link(Toe, Second, Fixed, 29., 0.1),
        Link(Torso, Front, Max, 30., 1.),
        Link(Torso, Back, Max, 30., 1.),
        Link(Torso, Front, Min, 15., 1.),
        Link(Torso, Back, Min, 15., 1.),
        Link(Toe, Torso, Fixed, 23., 1.),
        Link(Toe, Head, Fixed, 27., 1.),
        Link(Torso, Head, Fixed, 4., 1.),
        Link(Head, End, Fixed, 9., 1.),
        Link(Torso, First, Min, 50., 1.),
        Link(Torso, Second, Min, 50., 1.),
        Link(First, Second, Min, 5., 0.4),
        Link(First, Second, Max, 30., 1.),
        Link(First, Second, Max, 30., 0.4),
        Link(Toe, End, Min, 36., 1.),
    ]
};
