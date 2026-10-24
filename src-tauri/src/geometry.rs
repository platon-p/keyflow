//! Pure panel geometry: default placement, clamping and snapping to the alignment guides.
//!
//! Everything is in logical points in the global, top-left-origin coordinate space that tauri uses
//! for monitors and windows.

/// Fraction of the monitor height between its top edge and the panel's default top edge.
pub const TOP_OFFSET: f64 = 0.2;

/// Distance within which the panel snaps to a guide.
pub const SNAP_DISTANCE: f64 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Size {
    pub w: f64,
    pub h: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn contains(&self, p: Point) -> bool {
        p.x >= self.x && p.x < self.x + self.w && p.y >= self.y && p.y < self.y + self.h
    }
}

/// The alignment guides for a panel of `size` on `monitor`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Guides {
    /// Panel origin x when centered horizontally (the left vertical guide).
    pub center_x: f64,
    /// The horizontal guide: the panel's default top edge.
    pub top_y: f64,
}

pub fn guides(size: Size, monitor: Rect) -> Guides {
    Guides {
        center_x: monitor.x + (monitor.w - size.w) / 2.0,
        top_y: monitor.y + monitor.h * TOP_OFFSET,
    }
}

/// Default panel origin: centered horizontally, top edge on the horizontal guide.
pub fn default_origin(size: Size, monitor: Rect) -> Point {
    let g = guides(size, monitor);
    Point {
        x: g.center_x,
        y: g.top_y,
    }
}

/// Moves `origin` so a panel of `size` lies fully inside `monitor` (top-left wins if it can't fit).
pub fn clamp(origin: Point, size: Size, monitor: Rect) -> Point {
    let x = origin.x.min(monitor.x + monitor.w - size.w).max(monitor.x);
    let y = origin.y.min(monitor.y + monitor.h - size.h).max(monitor.y);
    Point { x, y }
}

/// Which guides the panel is snapped to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SnapState {
    /// Snapped to the two vertical guides (centered).
    pub x: bool,
    /// Snapped to the horizontal guide.
    pub y: bool,
}

/// Snaps each axis of `origin` independently to the guides when within [`SNAP_DISTANCE`].
pub fn snap(origin: Point, size: Size, monitor: Rect) -> (Point, SnapState) {
    let g = guides(size, monitor);
    let snap_x = (origin.x - g.center_x).abs() <= SNAP_DISTANCE;
    let snap_y = (origin.y - g.top_y).abs() <= SNAP_DISTANCE;
    let snapped = Point {
        x: if snap_x { g.center_x } else { origin.x },
        y: if snap_y { g.top_y } else { origin.y },
    };
    (
        snapped,
        SnapState {
            x: snap_x,
            y: snap_y,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const PANEL: Size = Size { w: 750.0, h: 475.0 };
    // A secondary monitor left of the primary one, to make sure offsets are monitor-relative.
    const MONITOR: Rect = Rect {
        x: -1920.0,
        y: 0.0,
        w: 1920.0,
        h: 1080.0,
    };

    #[test]
    fn snaps_to_center_when_near() {
        let center_x = -1920.0 + (1920.0 - 750.0) / 2.0;
        let (p, s) = snap(
            Point {
                x: center_x + 5.0,
                y: 600.0,
            },
            PANEL,
            MONITOR,
        );
        assert_eq!(
            p,
            Point {
                x: center_x,
                y: 600.0
            }
        );
        assert_eq!(s, SnapState { x: true, y: false });
    }

    #[test]
    fn snaps_to_top_guide_when_near() {
        let (p, s) = snap(
            Point {
                x: -1800.0,
                y: 216.0 - 7.0,
            },
            PANEL,
            MONITOR,
        );
        assert_eq!(
            p,
            Point {
                x: -1800.0,
                y: 216.0
            }
        );
        assert_eq!(s, SnapState { x: false, y: true });
    }

    #[test]
    fn no_snap_40pt_away() {
        let center_x = -1920.0 + (1920.0 - 750.0) / 2.0;
        let origin = Point {
            x: center_x + 40.0,
            y: 216.0 + 40.0,
        };
        let (p, s) = snap(origin, PANEL, MONITOR);
        assert_eq!(p, origin);
        assert_eq!(s, SnapState::default());
    }
}
