//! Where the overlay window goes.

use rollguard_core::config::OverlayPlacement;
use rollguard_core::gate::Point;
use rollguard_win::window::Rect;

/// Overlay size in thousandths of the game window's height. The overlay's
/// contents are sized relative to the overlay window, so everything scales
/// with the game's resolution.
const WIDTH_PERMILLE: u32 = 460;
const HEIGHT_PERMILLE: u32 = 330;

/// The overlay rectangle for a game window occupying `game`.
///
/// The placement gives the overlay's horizontal centre and its top edge; the
/// result is shifted as needed to stay inside the game window.
pub(crate) fn overlay_rect(game: Rect, placement: OverlayPlacement) -> Rect {
    let scale = |length: u32, permille: u32| {
        u32::try_from(u64::from(length) * u64::from(permille) / 1000).unwrap_or(u32::MAX)
    };

    let width = scale(game.height, WIDTH_PERMILLE).min(game.width);
    let height = scale(game.height, HEIGHT_PERMILLE).min(game.height);

    let percent = |length: u32, percent: u8| scale(length, u32::from(percent.min(100)) * 10);
    let left =
        percent(game.width, placement.x_percent).saturating_sub(width / 2).min(game.width - width);
    let top = percent(game.height, placement.y_percent).min(game.height - height);

    let offset =
        |origin: i32, by: u32| origin.saturating_add(i32::try_from(by).unwrap_or(i32::MAX));

    Rect {
        origin: Point { x: offset(game.origin.x, left), y: offset(game.origin.y, top) },
        width,
        height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAME: Rect = Rect { origin: Point { x: 100, y: 50 }, width: 1920, height: 1080 };

    fn place(x_percent: u8, y_percent: u8) -> Rect {
        overlay_rect(GAME, OverlayPlacement { x_percent, y_percent })
    }

    #[test]
    fn the_overlay_scales_with_the_game_height() {
        let rect = place(50, 0);
        assert_eq!((rect.width, rect.height), (496, 356));

        let small = overlay_rect(
            Rect { width: 1280, height: 720, ..GAME },
            OverlayPlacement { x_percent: 50, y_percent: 0 },
        );

        assert_eq!((small.width, small.height), (331, 237));
    }

    #[test]
    fn the_placement_is_the_horizontal_centre_and_the_top_edge() {
        let rect = place(50, 10);
        assert_eq!(rect.origin, Point { x: 100 + 960 - 248, y: 50 + 108 });
    }

    #[test]
    fn the_overlay_stays_inside_the_game_window() {
        assert_eq!(place(0, 0).origin, GAME.origin);

        let corner = place(100, 100);
        assert_eq!(corner.origin, Point { x: 100 + 1920 - 496, y: 50 + 1080 - 356 });
        // Percentages beyond 100 are treated as 100.
        assert_eq!(place(200, 250), corner);
    }

    #[test]
    fn a_tiny_game_window_caps_the_overlay() {
        let tiny = Rect { origin: Point { x: 0, y: 0 }, width: 100, height: 1000 };
        let rect = overlay_rect(tiny, OverlayPlacement { x_percent: 50, y_percent: 50 });
        assert_eq!((rect.origin.x, rect.width), (0, 100));
    }
}
