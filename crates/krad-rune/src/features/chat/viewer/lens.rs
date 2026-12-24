const FITTED: f32 = 1.;
const CLOSEST: f32 = 8.;
const TOGGLED: f32 = 2.;
const SIDE_MARGIN: f32 = 64.;
const EDGE_MARGIN: f32 = 16.;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Area {
    stage: [f32; 2],
    picture: [f32; 2],
}

impl Area {
    pub(super) fn new(stage: [f32; 2], natural: [f32; 2]) -> Option<Self> {
        let room = [stage[0] - 2. * SIDE_MARGIN, stage[1] - 2. * EDGE_MARGIN];
        if room.into_iter().chain(natural).any(|side| side <= 0.) {
            return None;
        }
        let fit = (room[0] / natural[0]).min(room[1] / natural[1]).min(FITTED);
        Some(Self {
            stage,
            picture: natural.map(|side| side * fit),
        })
    }

    fn centre(self) -> [f32; 2] {
        self.stage.map(|side| side / 2.)
    }

    fn travel(self, zoom: f32) -> [f32; 2] {
        [0, 1].map(|axis| ((self.picture[axis] * zoom - self.stage[axis]) / 2.).max(0.))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Lens {
    zoom: f32,
    offset: [f32; 2],
}

impl Default for Lens {
    fn default() -> Self {
        Self {
            zoom: FITTED,
            offset: [0.; 2],
        }
    }
}

impl Lens {
    pub(super) const fn offset(self) -> [f32; 2] {
        self.offset
    }

    pub(super) fn is_fitted(self) -> bool {
        self.zoom <= FITTED
    }

    pub(super) fn can_pan(self, area: Area) -> bool {
        area.travel(self.zoom).into_iter().any(|side| side > 0.)
    }

    pub(super) fn bounds(self, area: Area) -> [f32; 4] {
        let centre = area.centre();
        let offset = self.placed(area, self.offset).offset;
        let [w, h] = area.picture.map(|side| side * self.zoom);
        [
            centre[0] + offset[0] - w / 2.,
            centre[1] + offset[1] - h / 2.,
            w,
            h,
        ]
    }

    pub(super) fn covers(self, area: Area, [x, y]: [f32; 2]) -> bool {
        let [left, top, w, h] = self.bounds(area);
        (left..=left + w).contains(&x) && (top..=top + h).contains(&y)
    }

    pub(super) fn placed(self, area: Area, offset: [f32; 2]) -> Self {
        let travel = area.travel(self.zoom);
        Self {
            offset: [0, 1].map(|axis| offset[axis].clamp(-travel[axis], travel[axis])),
            ..self
        }
    }

    pub(super) fn panned(self, area: Area, by: [f32; 2]) -> Self {
        self.placed(area, [0, 1].map(|axis| self.offset[axis] + by[axis]))
    }

    pub(super) fn scaled(self, area: Area, factor: f32, anchor: Option<[f32; 2]>) -> Self {
        let zoom = (self.zoom * factor).clamp(FITTED, CLOSEST);
        let grown = zoom / self.zoom;
        let centre = area.centre();
        let anchor = anchor.map_or([0.; 2], |at| [0, 1].map(|axis| at[axis] - centre[axis]));
        let offset = [0, 1].map(|axis| anchor[axis] - (anchor[axis] - self.offset[axis]) * grown);
        Self { zoom, ..self }.placed(area, offset)
    }

    pub(super) fn toggled(self, area: Area, anchor: Option<[f32; 2]>) -> Self {
        if self.is_fitted() {
            self.scaled(area, TOGGLED, anchor)
        } else {
            Self::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STAGE: [f32; 2] = [1128., 832.];
    const TOLERANCE: f32 = 0.01;

    fn area(natural: [f32; 2]) -> Area {
        let Some(area) = Area::new(STAGE, natural) else {
            unreachable!("the stage has room for {natural:?}");
        };
        area
    }

    fn assert_near(left: [f32; 4], right: [f32; 4]) {
        for (a, b) in left.into_iter().zip(right) {
            assert!((a - b).abs() < TOLERANCE, "{left:?} is not {right:?}");
        }
    }

    #[test]
    fn a_large_picture_fits_and_a_small_one_keeps_its_size() {
        let lens = Lens::default();
        assert_near(lens.bounds(area([2000., 1000.])), [64., 166., 1000., 500.]);
        assert_near(lens.bounds(area([100., 50.])), [514., 391., 100., 50.]);
    }

    #[test]
    fn nothing_can_be_placed_without_room_or_a_size() {
        assert_eq!(Area::new([100., 100.], [10., 10.]), None);
        assert_eq!(Area::new(STAGE, [0., 10.]), None);
    }

    #[test]
    fn the_point_under_the_pointer_stays_while_zooming() {
        let area = area([2000., 1600.]);
        let at = [700., 300.];
        let share = |lens: Lens| {
            let [x, y, w, h] = lens.bounds(area);
            [(at[0] - x) / w, (at[1] - y) / h, 0., 0.]
        };
        let near = Lens::default().scaled(area, 4., Some(at));
        assert_near(share(near), share(Lens::default()));
        assert_near(share(near.scaled(area, 1.5, Some(at))), share(near));
    }

    #[test]
    fn zoom_stops_at_the_fit_and_at_eight_times() {
        let area = area([2000., 1000.]);
        let lens = Lens::default();
        assert_eq!(lens.scaled(area, 0.1, None), lens);
        assert_near(
            lens.scaled(area, 100., None).bounds(area),
            [-3436., -1584., 8000., 4000.],
        );
    }

    #[test]
    fn panning_stops_at_the_edges_of_the_picture() {
        let area = area([2000., 1000.]);
        let lens = Lens::default();
        assert!(!lens.can_pan(area));
        assert_eq!(lens.panned(area, [500., 500.]), lens);
        let near = lens.toggled(area, None);
        assert!(near.can_pan(area));
        assert_near(
            near.panned(area, [5000., 5000.]).bounds(area),
            [0., 0., 2000., 1000.],
        );
        assert_eq!(near.toggled(area, None), lens);
    }
}
