//! Page zoom: the levels Ctrl+= and Ctrl+- step through, and the zoom each
//! site keeps (ADR 0020).

use std::collections::HashMap;
use std::rc::Rc;

use vb_storage::{Database, Site, ZoomPercent};

/// The zoom levels, in percent, that zooming in and out steps through.
const LEVELS: [u16; 13] = [30, 50, 67, 80, 90, 100, 110, 125, 150, 175, 200, 250, 300];

/// Wheel scrolling, in pixels, that makes one zoom step (touchpads send
/// many small deltas; a mouse wheel notch is usually larger).
const PIXELS_PER_STEP: f64 = 50.0;

/// A change of zoom the user asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ZoomStep {
    /// The next larger level (Ctrl+=, Ctrl+wheel up).
    In,
    /// The next smaller level (Ctrl+-, Ctrl+wheel down).
    Out,
    /// The page's own size (Ctrl+0, the zoom indicator).
    Reset,
}

/// The zoom after `step` from `current`. A zoom between levels moves to
/// the nearest level in that direction; past the last level it stays.
pub(crate) fn step(current: ZoomPercent, step: ZoomStep) -> ZoomPercent {
    let percent = current.get();
    let level = match step {
        ZoomStep::In => LEVELS.into_iter().find(|level| *level > percent),
        ZoomStep::Out => LEVELS.into_iter().rev().find(|level| *level < percent),
        ZoomStep::Reset => return ZoomPercent::DEFAULT,
    };
    level.and_then(ZoomPercent::new).unwrap_or(current)
}

/// The zoom of an engine zoom factor (1.0 is 100%), rounded to a whole
/// percent; out of range factors count as 100%.
pub(crate) fn from_factor(factor: f32) -> ZoomPercent {
    let percent = (factor * 100.0).round();
    let in_range = percent >= f32::from(ZoomPercent::MIN) && percent <= f32::from(ZoomPercent::MAX);
    // In range, the value fits a u16 exactly.
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let percent = percent as u16;
    in_range
        .then(|| ZoomPercent::new(percent))
        .flatten()
        .unwrap_or(ZoomPercent::DEFAULT)
}

/// The engine zoom factor of `zoom`.
pub(crate) fn factor(zoom: ZoomPercent) -> f32 {
    f32::from(zoom.get()) / 100.0
}

/// Turns Ctrl+wheel scrolling into zoom steps.
#[derive(Debug, Default)]
pub(crate) struct WheelZoom {
    /// Pixels scrolled toward the next step, positive zooming in.
    pending: f64,
}

impl WheelZoom {
    /// The step for one wheel event, if it completes one. `lines` is true
    /// for a mouse wheel (each notch a step), false for pixel scrolling.
    /// Scrolling up (`delta_y` > 0) zooms in.
    pub(crate) fn scroll(&mut self, delta_y: f64, lines: bool) -> Option<ZoomStep> {
        if lines {
            self.pending = 0.0;
            return direction(delta_y);
        }
        if self.pending.signum() != delta_y.signum() {
            self.pending = 0.0;
        }
        self.pending += delta_y;
        if self.pending.abs() < PIXELS_PER_STEP {
            return None;
        }
        let step = direction(self.pending);
        self.pending = 0.0;
        step
    }
}

fn direction(delta_y: f64) -> Option<ZoomStep> {
    if delta_y > 0.0 {
        Some(ZoomStep::In)
    } else if delta_y < 0.0 {
        Some(ZoomStep::Out)
    } else {
        None
    }
}

/// The zoom each site keeps, saved in the profile. A temporary profile
/// (no database) keeps them until the browser closes.
#[derive(Debug)]
pub(crate) struct SiteZooms {
    database: Option<Rc<Database>>,
    zooms: HashMap<Site, ZoomPercent>,
}

impl SiteZooms {
    /// The zooms saved in `database`.
    pub(crate) fn load(database: Option<Rc<Database>>) -> Self {
        let saved = database.as_deref().map(Database::site_zooms);
        let zooms = match saved {
            Some(Ok(zooms)) => zooms.into_iter().collect(),
            Some(Err(error)) => {
                tracing::warn!(%error, "could not read the zoom of each site");
                HashMap::new()
            }
            None => HashMap::new(),
        };
        Self { database, zooms }
    }

    /// The zoom of `site`: its own, or 100%.
    pub(crate) fn get(&self, site: &Site) -> ZoomPercent {
        self.zooms
            .get(site)
            .copied()
            .unwrap_or(ZoomPercent::DEFAULT)
    }

    /// Remembers `zoom` for `site`. If saving fails, the zoom still holds
    /// until the browser closes.
    pub(crate) fn set(&mut self, site: &Site, zoom: ZoomPercent) {
        if zoom == ZoomPercent::DEFAULT {
            self.zooms.remove(site);
        } else {
            self.zooms.insert(site.clone(), zoom);
        }
        if let Some(database) = &self.database
            && let Err(error) = database.set_site_zoom(site, zoom)
        {
            tracing::warn!(%error, "could not save the zoom of a site");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zoom(percent: u16) -> ZoomPercent {
        ZoomPercent::new(percent).unwrap()
    }

    fn site(host: &str) -> Site {
        Site::from_host(host).unwrap()
    }

    #[test]
    fn steps_follow_the_levels() {
        assert_eq!(step(zoom(100), ZoomStep::In), zoom(110));
        assert_eq!(step(zoom(100), ZoomStep::Out), zoom(90));
        assert_eq!(step(zoom(250), ZoomStep::Reset), ZoomPercent::DEFAULT);
    }

    #[test]
    fn between_levels_moves_to_the_nearest_in_that_direction() {
        assert_eq!(step(zoom(105), ZoomStep::In), zoom(110));
        assert_eq!(step(zoom(105), ZoomStep::Out), zoom(100));
    }

    #[test]
    fn the_ends_stay_put() {
        assert_eq!(step(zoom(300), ZoomStep::In), zoom(300));
        assert_eq!(step(zoom(30), ZoomStep::Out), zoom(30));
        // A zoom beyond the levels (an edited profile) only moves back in.
        assert_eq!(step(zoom(500), ZoomStep::In), zoom(500));
        assert_eq!(step(zoom(500), ZoomStep::Out), zoom(300));
        assert_eq!(step(zoom(10), ZoomStep::In), zoom(30));
    }

    #[test]
    fn factors_round_to_percent() {
        assert_eq!(from_factor(1.0), ZoomPercent::DEFAULT);
        assert_eq!(from_factor(0.67), zoom(67));
        assert_eq!(from_factor(1.249_9), zoom(125));
        assert_eq!(from_factor(0.05), ZoomPercent::DEFAULT);
        assert_eq!(from_factor(f32::NAN), ZoomPercent::DEFAULT);
        assert!((factor(zoom(125)) - 1.25).abs() < f32::EPSILON);
    }

    #[test]
    fn each_wheel_notch_is_a_step() {
        let mut wheel = WheelZoom::default();
        assert_eq!(wheel.scroll(1.0, true), Some(ZoomStep::In));
        assert_eq!(wheel.scroll(-1.0, true), Some(ZoomStep::Out));
        assert_eq!(wheel.scroll(0.0, true), None);
    }

    #[test]
    fn touchpad_pixels_add_up_to_a_step() {
        let mut wheel = WheelZoom::default();
        assert_eq!(wheel.scroll(20.0, false), None);
        assert_eq!(wheel.scroll(20.0, false), None);
        assert_eq!(wheel.scroll(20.0, false), Some(ZoomStep::In));
        assert_eq!(wheel.scroll(20.0, false), None, "starts again");
        // Turning back drops what was pending.
        assert_eq!(wheel.scroll(-40.0, false), None);
        assert_eq!(wheel.scroll(-10.0, false), Some(ZoomStep::Out));
    }

    #[test]
    fn site_zooms_are_kept_and_saved() {
        let database = Rc::new(Database::in_memory().unwrap());
        let mut zooms = SiteZooms::load(Some(database.clone()));
        zooms.set(&site("a.example"), zoom(150));
        zooms.set(&site("b.example"), zoom(80));
        zooms.set(&site("b.example"), ZoomPercent::DEFAULT);
        assert_eq!(zooms.get(&site("a.example")), zoom(150));
        assert_eq!(zooms.get(&site("b.example")), ZoomPercent::DEFAULT);

        let reloaded = SiteZooms::load(Some(database));
        assert_eq!(reloaded.get(&site("a.example")), zoom(150));
        assert_eq!(reloaded.get(&site("b.example")), ZoomPercent::DEFAULT);
    }

    #[test]
    fn a_temporary_profile_keeps_zooms_in_memory() {
        let mut zooms = SiteZooms::load(None);
        zooms.set(&site("a.example"), zoom(125));
        assert_eq!(zooms.get(&site("a.example")), zoom(125));
    }
}
