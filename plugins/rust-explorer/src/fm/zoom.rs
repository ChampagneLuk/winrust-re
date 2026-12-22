//! How big the things in the folder are (Ctrl+wheel, Ctrl+Shift+1..4 and 6, upstream #780): the details list, then four sizes of
//! icons. Pure numbers; the window keeps the step and draws with it.

/// A size of the icons view (the design's `gz-*`), DIPs.
pub struct Tile {
    /// At least this wide (a line of them is stretched to the window), and this high.
    pub w: f32,
    pub h: f32,
    /// Between two tiles of a line, and between two lines.
    pub gap: f32,
    pub line_gap: f32,
    /// The icon and the picture against those of the large tile (56, and 72 x 54).
    pub k: f32,
    /// Inside the tile's edge, and between the icon and the name.
    pub pad: f32,
    pub inner: f32,
    pub radius: f32,
    /// The name stands beside the icon, in one line.
    pub beside: bool,
}

/// Small, medium, large, extra large.
pub const TILES: [Tile; 4] = [
    Tile { w: 200.0, h: 34.0, gap: 6.0, line_gap: 2.0, k: 0.36, pad: 8.0, inner: 8.0, radius: 8.0, beside: true },
    Tile { w: 92.0, h: 100.0, gap: 4.0, line_gap: 4.0, k: 0.72, pad: 6.0, inner: 6.0, radius: 12.0, beside: false },
    Tile { w: 112.0, h: 124.0, gap: 6.0, line_gap: 6.0, k: 1.0, pad: 8.0, inner: 8.0, radius: 12.0, beside: false },
    Tile { w: 176.0, h: 188.0, gap: 8.0, line_gap: 8.0, k: 1.75, pad: 8.0, inner: 8.0, radius: 12.0, beside: false },
];
/// Large: what the icons view was before it had sizes.
pub const DEFAULT: usize = 2;

/// The size of the pictures to ask the thumbnail workers for in tiles of step `tile`.
#[must_use]
pub fn thumb_px(tile: usize) -> i32 {
    (96.0 * TILES[tile.min(TILES.len() - 1)].k).round().max(48.0) as i32
}

/// Wheel notches into whole steps: a notch is a step, what is less than one waits for the rest (a touchpad's small deltas), and
/// turning the other way drops what was waiting. `rest` is the window's.
pub fn wheel_steps(rest: &mut f32, notches: f32) -> i32 {
    if *rest * notches < 0.0 {
        *rest = 0.0;
    }
    *rest += notches;
    let whole = rest.trunc();
    *rest -= whole;
    whole as i32
}

/// Where `by` steps (positive: bigger) lead from `at` (`None` is the details list): below the smallest icons is the details list,
/// and there is nothing above the biggest.
#[must_use]
pub fn step(at: Option<usize>, by: i32) -> Option<usize> {
    let to = (at.map_or(-1, |i| i as i32) + by).clamp(-1, TILES.len() as i32 - 1);
    usize::try_from(to).ok()
}

/// What the window keeps of the size for next time: "details", or the step as a number.
#[must_use]
pub fn encode(at: Option<usize>) -> String {
    at.map_or_else(|| "details".to_string(), |i| i.to_string())
}

#[must_use]
pub fn decode(s: &str) -> Option<Option<usize>> {
    let s = s.trim();
    if s == "details" {
        return Some(None);
    }
    s.parse::<usize>().ok().filter(|&i| i < TILES.len()).map(Some)
}

/// The name the size is kept under. v0.8.13 kept it as [`OLD_KEY`], with other sizes behind the numbers: 84, 112, 168 and 252 wide.
pub const KEY: &str = "view-step";
pub const OLD_KEY: &str = "view-size";

/// The size to open with: the one kept, or, when none was kept yet, the old one as the nearest of today's.
#[must_use]
pub fn kept(now: Option<&str>, old: Option<&str>) -> Option<Option<usize>> {
    match now {
        Some(s) => decode(s),
        None => decode(old?).map(|at| at.map(|i| [1, 2, 3, 3][i])),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_smaller_than_the_smallest_is_the_details_and_nothing_is_above_the_biggest() {
        assert_eq!(step(Some(1), 1), Some(2));
        assert_eq!(step(Some(1), -1), Some(0));
        assert_eq!(step(Some(0), -1), None, "below the small icons");
        assert_eq!(step(None, 1), Some(0), "the first step up from details");
        assert_eq!(step(None, -3), None);
        assert_eq!(step(Some(3), 1), Some(3));
        assert_eq!(step(None, 99), Some(3));
    }

    #[test]
    fn notches_add_up_and_turning_back_forgets_them() {
        let mut rest = 0.0;
        assert_eq!(wheel_steps(&mut rest, 1.0), 1);
        assert_eq!(wheel_steps(&mut rest, 0.4), 0);
        assert_eq!(wheel_steps(&mut rest, 0.4), 0);
        assert_eq!(wheel_steps(&mut rest, 0.4), 1, "three small deltas make one notch");
        assert_eq!(wheel_steps(&mut rest, -0.2), 0, "turning back forgets the 0.2 that waited");
        assert_eq!(wheel_steps(&mut rest, -2.0), -2);
    }

    #[test]
    fn a_size_kept_by_the_version_before_opens_as_the_nearest_of_todays() {
        assert_eq!(["0", "1", "2", "3"].map(|old| kept(None, Some(old))), [1, 2, 3, 3].map(|i| Some(Some(i))));
        assert_eq!(kept(None, Some("details")), Some(None));
        assert_eq!(kept(Some("0"), Some("3")), Some(Some(0)), "the new name wins, and is read as it is");
        assert_eq!((kept(None, None), kept(None, Some("17"))), (None, None));
    }

    #[test]
    fn the_size_is_kept_as_text_and_read_back_or_refused() {
        for at in [None, Some(0), Some(3)] {
            assert_eq!(decode(&encode(at)), Some(at));
        }
        assert_eq!(decode("4"), None);
        assert_eq!(decode("big"), None);
        assert_eq!(thumb_px(DEFAULT), 96, "the old size of a thumbnail");
    }
}
