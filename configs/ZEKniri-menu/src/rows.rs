pub const PAGE_SIZE: usize = 6;
pub const WIDTH: i32 = 164;
pub const HEIGHT: i32 = 42;
pub const GAP: i32 = 6;
pub const SLIDE: i32 = 32;

pub fn anchor(x: i32, y: i32, width: i32, height: i32, count: usize) -> (i32, i32) {
    // Reserve room for the slide as well as the resting button.
    let max_x = (width - WIDTH - SLIDE).max(0);
    let clearance = HEIGHT / 2 + GAP;
    let left = if x + clearance <= max_x {
        x + clearance
    } else {
        x - clearance - WIDTH - SLIDE
    };
    let total_height = count as i32 * (HEIGHT + GAP) - GAP;
    (
        left.clamp(0, max_x),
        (y - HEIGHT / 2).clamp(0, (height - total_height).max(0)),
    )
}

pub fn position(index: usize, (left, top): (i32, i32), progress: f64) -> (i32, i32) {
    (
        left + ((1.0 - progress) * SLIDE as f64).round() as i32,
        top + index as i32 * (HEIGHT + GAP),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rows_slide_left_and_stay_on_screen_near_corner() {
        let a = anchor(1919, 1079, 1920, 1080, PAGE_SIZE);
        for row in 0..PAGE_SIZE {
            let (start, y) = position(row, a, 0.0);
            let (end, final_y) = position(row, a, 1.0);
            assert!(start > end && start + WIDTH <= 1920 && end >= 0);
            assert_eq!(y, final_y);
            assert!(y >= 0 && y + HEIGHT <= 1080);
            assert_eq!(y, a.1 + row as i32 * (HEIGHT + GAP));
        }
        assert!(anchor(100, 100, 1920, 1080, 1).0 > 100);
    }
}
