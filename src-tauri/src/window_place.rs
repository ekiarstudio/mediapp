//! Where the main window opens (S002-R22 to R26). Pure functions over
//! made-up screens, so every rule is tested without a real desktop.

use crate::settings::WindowPlace;

/// A rectangle in physical pixels of the whole desktop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    fn overlap(&self, other: &Rect) -> (i32, i32) {
        let width = (self.x + self.width).min(other.x + other.width) - self.x.max(other.x);
        let height = (self.y + self.height).min(other.y + other.height) - self.y.max(other.y);
        (width.max(0), height.max(0))
    }
}

/// One connected screen: its usable area (without the taskbar) and its
/// scale factor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub work: Rect,
    pub scale: f64,
}

/// The first window's inner size, in scaled pixels (S002-R22).
pub const FIRST_SIZE: (f64, f64) = (960.0, 640.0);
/// The smallest window, in scaled pixels (S002-R26).
pub const MIN_SIZE: (f64, f64) = (800.0, 560.0);
/// The part of the title bar that must be reachable, in scaled pixels
/// (S002-R24): its top strip, at least this wide and this high.
const TITLE_BAR_HEIGHT: f64 = 32.0;
const REACHABLE_WIDTH: f64 = 100.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// Nothing usable kept: the first size, centred on the main screen.
    First,
    /// The kept size (outer, scaled pixels), centred on the main screen.
    Centred { width: f64, height: f64 },
    /// The outer rectangle in physical pixels.
    At(Rect),
}

/// Where to open the window, then whether to maximise it afterwards.
pub fn open_place(kept: Option<&WindowPlace>, screens: &[Screen], main: usize) -> (Place, bool) {
    let Some(kept) = kept else {
        return (Place::First, false);
    };
    let Some(main_screen) = screens.get(main) else {
        return (Place::First, false);
    };
    // The screen holding the largest part of the title bar strip, if that
    // part is big enough to grab (S002-R24).
    let reachable = screens
        .iter()
        .filter_map(|screen| {
            let strip = Rect {
                x: kept.x,
                y: kept.y,
                width: (kept.width * screen.scale).round() as i32,
                height: (TITLE_BAR_HEIGHT * screen.scale).round() as i32,
            };
            let (width, height) = strip.overlap(&screen.work);
            let enough = f64::from(width) >= REACHABLE_WIDTH * screen.scale
                && f64::from(height) >= TITLE_BAR_HEIGHT * screen.scale - 0.5;
            enough.then_some((screen, i64::from(width) * i64::from(height)))
        })
        .max_by_key(|(_, area)| *area)
        .map(|(screen, _)| screen);
    let Some(screen) = reachable else {
        let (width, height) = fit_logical(kept.width, kept.height, main_screen);
        return (Place::Centred { width, height }, kept.maximized);
    };
    // The kept size on this screen, reduced to fit its usable area (R25),
    // then moved so the whole window lies inside it.
    let work = screen.work;
    let width = ((kept.width * screen.scale).round() as i32).min(work.width);
    let height = ((kept.height * screen.scale).round() as i32).min(work.height);
    let x = kept.x.clamp(work.x, work.x + work.width - width);
    let y = kept.y.clamp(work.y, work.y + work.height - height);
    (
        Place::At(Rect {
            x,
            y,
            width,
            height,
        }),
        kept.maximized,
    )
}

/// A size in scaled pixels reduced to fit a screen's usable area.
fn fit_logical(width: f64, height: f64, screen: &Screen) -> (f64, f64) {
    let max_width = f64::from(screen.work.width) / screen.scale;
    let max_height = f64::from(screen.work.height) / screen.scale;
    (width.min(max_width), height.min(max_height))
}

/// The first window's inner size on the main screen, in scaled pixels: 960
/// by 640, reduced so that with its frame (also in scaled pixels) it fits
/// the usable area (S002-R22).
pub fn first_size(screen: &Screen, frame: (f64, f64)) -> (f64, f64) {
    let (width, height) = fit_logical(FIRST_SIZE.0 + frame.0, FIRST_SIZE.1 + frame.1, screen);
    ((width - frame.0).max(1.0), (height - frame.1).max(1.0))
}

/// The minimum window size on a screen, in scaled pixels: 800 by 560, or
/// the usable area when that is smaller (S002-R26).
pub fn min_size(screen: &Screen) -> (f64, f64) {
    fit_logical(MIN_SIZE.0, MIN_SIZE.1, screen)
}

/// Turns a restored rectangle in Windows workspace coordinates into screen
/// coordinates, and gives the scale of the screen it belongs to.
///
/// Workspace coordinates differ from screen coordinates by the taskbar when
/// it sits at the top or left of the screen. Like Windows, the screen is the
/// one with the largest overlap, or the nearest one when the rectangle
/// touches none, so a window left past an edge still gets a screen and its
/// scale. `full` and `screens` describe the same screens, in the same order.
pub fn from_workspace(rect: Rect, full: &[Rect], screens: &[Screen]) -> (Rect, f64) {
    let overlap = |area: &Rect| {
        let (width, height) = rect.overlap(area);
        i64::from(width) * i64::from(height)
    };
    let distance = |area: &Rect| {
        let gap = |start: i32, length: i32, from: i32, size: i32| {
            i64::from((from - (start + length)).max(start - (from + size)).max(0))
        };
        let (dx, dy) = (
            gap(rect.x, rect.width, area.x, area.width),
            gap(rect.y, rect.height, area.y, area.height),
        );
        dx * dx + dy * dy
    };
    let holder = full
        .iter()
        .zip(screens)
        .max_by_key(|(area, _)| (overlap(area), -distance(area)));
    match holder {
        Some((area, screen)) => (
            Rect {
                x: rect.x + screen.work.x - area.x,
                y: rect.y + screen.work.y - area.y,
                ..rect
            },
            screen.scale,
        ),
        None => (rect, 1.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // A 1920 by 1080 screen at 100% with a 48-pixel taskbar, and a 2560 by
    // 1440 screen at 150% to its right.
    const LEFT: Screen = Screen {
        work: Rect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1032,
        },
        scale: 1.0,
    };
    const RIGHT: Screen = Screen {
        work: Rect {
            x: 1920,
            y: 0,
            width: 2560,
            height: 1392,
        },
        scale: 1.5,
    };

    fn kept(x: i32, y: i32, width: f64, height: f64, maximized: bool) -> WindowPlace {
        WindowPlace {
            x,
            y,
            width,
            height,
            maximized,
        }
    }

    #[test]
    fn s002_r22_first_place_is_centred_960_by_640() {
        assert_eq!(FIRST_SIZE, (960.0, 640.0));
        assert_eq!(open_place(None, &[LEFT, RIGHT], 0), (Place::First, false));
        // No screen reported: the same first place.
        assert_eq!(
            open_place(Some(&kept(0, 0, 900.0, 600.0, false)), &[], 0),
            (Place::First, false)
        );
    }

    #[test]
    fn s002_r22_first_window_fits_small_main_screen() {
        // Room to spare: exactly 960 by 640 inside the frame.
        assert_eq!(first_size(&LEFT, (16.0, 39.0)), (960.0, 640.0));
        // 1920 by 1080 at 175% with a 48-pixel taskbar: about 1097 by 590
        // scaled pixels usable, so the height is reduced to fit with the frame.
        let laptop = Screen {
            work: Rect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1032,
            },
            scale: 1.75,
        };
        let (width, height) = first_size(&laptop, (9.0, 22.0));
        assert_eq!(width, 960.0);
        assert!((height - (1032.0 / 1.75 - 22.0)).abs() < 1e-9, "{height}");
    }

    #[test]
    fn s002_r23_maximised_opens_at_normal_place_then_maximises() {
        let place = kept(100, 80, 1000.0, 700.0, true);
        assert_eq!(
            open_place(Some(&place), &[LEFT, RIGHT], 0),
            (
                Place::At(Rect {
                    x: 100,
                    y: 80,
                    width: 1000,
                    height: 700
                }),
                true
            )
        );
        let normal = kept(100, 80, 1000.0, 700.0, false);
        assert!(!open_place(Some(&normal), &[LEFT], 0).1);
    }

    #[test]
    fn s002_r23_mixed_scale_screens_convert_size() {
        // A window kept on the 150% screen: its logical size becomes 1.5
        // times as many physical pixels there.
        let place = kept(2000, 100, 1000.0, 700.0, false);
        assert_eq!(
            open_place(Some(&place), &[LEFT, RIGHT], 0),
            (
                Place::At(Rect {
                    x: 2000,
                    y: 100,
                    width: 1500,
                    height: 1050
                }),
                false
            )
        );
    }

    #[test]
    fn s002_r24_unreachable_title_bar_centres() {
        // On a screen that is no longer connected.
        let gone = kept(5000, 100, 1000.0, 700.0, false);
        assert_eq!(
            open_place(Some(&gone), &[LEFT], 0),
            (
                Place::Centred {
                    width: 1000.0,
                    height: 700.0
                },
                false
            )
        );
        // Only a sliver left: 60 pixels of the title bar on the screen.
        let sliver = kept(1860, 100, 1000.0, 700.0, false);
        assert!(matches!(
            open_place(Some(&sliver), &[LEFT], 0).0,
            Place::Centred { .. }
        ));
        // Title bar above the top of every screen, body still visible.
        let above = kept(100, -40, 1000.0, 700.0, false);
        assert!(matches!(
            open_place(Some(&above), &[LEFT], 0).0,
            Place::Centred { .. }
        ));
        // Enough of the title bar is on the screen: it opens there, moved inside.
        let edge = kept(1700, 100, 1000.0, 700.0, false);
        assert_eq!(
            open_place(Some(&edge), &[LEFT], 0),
            (
                Place::At(Rect {
                    x: 920,
                    y: 100,
                    width: 1000,
                    height: 700
                }),
                false
            )
        );
    }

    #[test]
    fn s002_r25_too_large_shrinks_to_screen() {
        // Kept from a large monitor, opened on a laptop screen.
        let large = kept(0, 0, 2400.0, 1300.0, false);
        assert_eq!(
            open_place(Some(&large), &[LEFT], 0),
            (
                Place::At(Rect {
                    x: 0,
                    y: 0,
                    width: 1920,
                    height: 1032
                }),
                false
            )
        );
        // Centred on the main screen, the size is reduced too.
        let gone = kept(9000, 0, 2400.0, 1300.0, false);
        assert_eq!(
            open_place(Some(&gone), &[RIGHT], 0),
            (
                Place::Centred {
                    width: 2560.0 / 1.5,
                    height: 928.0
                },
                false
            )
        );
    }

    #[test]
    fn s002_r26_minimum_size_fits_small_screen() {
        assert_eq!(min_size(&LEFT), (800.0, 560.0));
        // A 1920 by 1080 laptop at 200%: about 960 by 516 usable.
        let laptop = Screen {
            work: Rect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1032,
            },
            scale: 2.0,
        };
        assert_eq!(min_size(&laptop), (800.0, 516.0));
    }

    // The two screens' full areas, matching LEFT and RIGHT.
    const FULL: [Rect; 2] = [
        Rect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        },
        Rect {
            x: 1920,
            y: 0,
            width: 2560,
            height: 1440,
        },
    ];

    #[test]
    fn s002_r23_restored_rectangle_past_left_edge_keeps_its_scale() {
        // One screen at 150%: a window flush with its left edge starts a few
        // pixels outside it, and its scale is still that screen's.
        let screen = Screen {
            work: Rect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1032,
            },
            scale: 1.5,
        };
        let rect = Rect {
            x: -10,
            y: 50,
            width: 1500,
            height: 900,
        };
        assert_eq!(from_workspace(rect, &FULL[..1], &[screen]), (rect, 1.5));
        // Entirely past the edge: the nearest screen.
        let gone = Rect { x: -3000, ..rect };
        assert_eq!(from_workspace(gone, &FULL[..1], &[screen]).1, 1.5);
    }

    #[test]
    fn s002_r23_restored_rectangle_uses_screen_with_largest_overlap() {
        // Corner on the left screen, most of the window on the right one.
        let rect = Rect {
            x: 1800,
            y: 100,
            width: 1500,
            height: 900,
        };
        assert_eq!(from_workspace(rect, &FULL, &[LEFT, RIGHT]), (rect, 1.5));
    }

    #[test]
    fn s002_r23_restored_rectangle_corrects_top_taskbar() {
        // A 48-pixel taskbar at the top: workspace y 100 is screen y 148.
        let top = Screen {
            work: Rect {
                x: 0,
                y: 48,
                width: 1920,
                height: 1032,
            },
            scale: 1.0,
        };
        let rect = Rect {
            x: 100,
            y: 100,
            width: 1000,
            height: 700,
        };
        assert_eq!(
            from_workspace(rect, &FULL[..1], &[top]),
            (Rect { y: 148, ..rect }, 1.0)
        );
    }
}
