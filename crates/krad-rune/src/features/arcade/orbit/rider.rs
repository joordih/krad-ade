use super::level::{length, tile, Tile, HEIGHT};

pub(super) const BLOCK: i32 = 720;
pub(super) const TICKS_PER_SECOND: u16 = 120;
pub(super) const JUMP_TICKS: i16 = 50;
const SPEED: i32 = 64;
const GRAVITY: i32 = 5;
const JUMP: i32 = 126;
const PAD_JUMP: i32 = 170;
const LIFT: i32 = 2;
const CLIMB: i32 = 44;
const LANDING: i32 = 260;
const INSET: i32 = 120;
const HEAD: i32 = 600;
const SPIKE_LEFT: i32 = 180;
const SPIKE_RIGHT: i32 = 540;
const SPIKE_TOP: i32 = 480;
const TOP_ROW: i32 = 6;
const CEILING: i32 = TOP_ROW * BLOCK;

const _: () = assert!(HEIGHT == 7);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) enum Form {
    Cube,
    Ship,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Fate {
    Alive,
    Crashed,
    Finished,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) struct Rider {
    pub(super) x: i32,
    pub(super) height: i32,
    pub(super) velocity: i32,
    pub(super) form: Form,
    pub(super) flipped: bool,
    pub(super) airborne: i16,
    held: bool,
    fresh: bool,
    used: i32,
}

impl Rider {
    pub(super) const fn new() -> Self {
        Self {
            x: 0,
            height: 0,
            velocity: 0,
            form: Form::Cube,
            flipped: false,
            airborne: 0,
            held: false,
            fresh: false,
            used: -1,
        }
    }

    pub(super) const fn rises(&self) -> bool {
        self.held
    }

    pub(super) const fn altitude(&self) -> i32 {
        if self.flipped {
            CEILING - self.height
        } else {
            self.height
        }
    }

    pub(super) fn step(&mut self, hold: bool) -> Fate {
        self.fresh = hold && (self.fresh || !self.held);
        self.held = hold;
        self.x += SPEED;
        if self.x >= length() * BLOCK {
            return Fate::Finished;
        }
        self.pass_portal();
        match self.form {
            Form::Cube => self.hop(),
            Form::Ship => self.fly(),
        }
        self.settle();
        if self.form == Form::Cube {
            self.launch();
        }
        if self.crashed() {
            Fate::Crashed
        } else {
            Fate::Alive
        }
    }

    fn hop(&mut self) {
        self.velocity -= GRAVITY;
        self.height += self.velocity;
        self.airborne = self.airborne.saturating_add(1);
    }

    fn fly(&mut self) {
        let lift = if self.held { LIFT } else { -LIFT };
        self.velocity = (self.velocity + lift).clamp(-CLIMB, CLIMB);
        self.height += self.velocity;
        self.airborne = 0;
    }

    fn land(&mut self, height: i32) {
        self.height = height;
        self.velocity = 0;
        self.airborne = 0;
    }

    fn settle(&mut self) {
        if self.height <= 0 {
            self.land(0);
        }
        if self.height >= CEILING && self.form == Form::Ship {
            self.land(CEILING);
        }
        for (column, row) in self.around() {
            if self.tile(column, row) != Tile::Block {
                continue;
            }
            let (bottom, top) = (row * BLOCK, (row + 1) * BLOCK);
            if self.velocity <= 0 && (top - LANDING..=top).contains(&self.height) {
                self.land(top);
            }
            let head = self.height + BLOCK;
            let bumps = (bottom..=bottom + LANDING).contains(&head);
            if self.form == Form::Ship && self.velocity >= 0 && bumps {
                self.land(bottom - BLOCK);
            }
        }
    }

    fn launch(&mut self) {
        if self.held && self.airborne == 0 {
            self.velocity = JUMP;
            self.fresh = false;
            return;
        }
        for (column, row) in self.around() {
            match self.tile(column, row) {
                Tile::Pad if self.airborne == 0 => self.velocity = PAD_JUMP,
                Tile::Ring if self.fresh && self.used != column => {
                    self.velocity = JUMP;
                    self.used = column;
                    self.fresh = false;
                }
                _ => {}
            }
        }
    }

    fn pass_portal(&mut self) {
        let front = self.x + BLOCK / 2;
        let column = front.div_euclid(BLOCK);
        if self.used == column || front.rem_euclid(BLOCK) < BLOCK / 2 {
            return;
        }
        let portal = (0..=TOP_ROW)
            .map(|row| tile(column, row))
            .find(|tile| tile.is_portal());
        match portal {
            Some(Tile::Ship) => self.form = Form::Ship,
            Some(Tile::Cube) => {
                self.form = Form::Cube;
                self.airborne = 1;
            }
            Some(Tile::Flip) => {
                self.flipped = !self.flipped;
                self.height = CEILING - self.height;
                self.velocity = -self.velocity;
                self.airborne = 1;
            }
            _ => return,
        }
        self.used = column;
    }

    fn crashed(&self) -> bool {
        let (left, right) = (self.x + INSET, self.x + BLOCK - INSET);
        let (feet, head) = match self.form {
            Form::Cube => (self.height + LANDING + 1, self.height + HEAD),
            Form::Ship => (self.height + LANDING + 1, self.height + BLOCK - LANDING - 1),
        };
        self.around().any(|(column, row)| {
            let (x, y) = (column * BLOCK, row * BLOCK);
            let meets = |from: i32, to: i32| left < x + to && right > x + from;
            match self.tile(column, row) {
                Tile::Block => meets(0, BLOCK) && feet < y + BLOCK && head > y,
                Tile::Spike => meets(SPIKE_LEFT, SPIKE_RIGHT) && self.over(y, y + SPIKE_TOP),
                Tile::Fang => {
                    meets(SPIKE_LEFT, SPIKE_RIGHT) && self.over(y + BLOCK - SPIKE_TOP, y + BLOCK)
                }
                _ => false,
            }
        })
    }

    const fn over(&self, bottom: i32, top: i32) -> bool {
        self.height < top && self.height + BLOCK > bottom
    }

    fn around(&self) -> impl Iterator<Item = (i32, i32)> + use<> {
        let column = self.x.div_euclid(BLOCK);
        let row = self.height.div_euclid(BLOCK);
        (column..=column + 1)
            .flat_map(move |column| (row - 1..=row + 1).map(move |row| (column, row)))
    }

    fn tile(&self, column: i32, row: i32) -> Tile {
        if self.flipped {
            match tile(column, row) {
                Tile::Spike => Tile::Fang,
                Tile::Fang => Tile::Spike,
                other => other,
            }
        } else {
            tile(column, TOP_ROW - row)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_jump_clears_two_blocks_and_lands_where_the_level_expects() {
        let mut rider = Rider::new();
        rider.step(true);
        let mut highest = 0;
        let start = rider.x;
        while rider.airborne > 0 || rider.velocity > 0 {
            assert_eq!(rider.step(false), Fate::Alive);
            highest = highest.max(rider.height);
        }
        assert!(highest > 2 * BLOCK && highest < 3 * BLOCK);
        assert!((4 * BLOCK..5 * BLOCK).contains(&(rider.x - start)));
    }

    #[test]
    fn a_cube_that_never_jumps_dies_on_the_first_spike() {
        let mut rider = Rider::new();
        let fate = std::iter::repeat_with(|| rider.step(false)).find(|fate| *fate != Fate::Alive);
        assert_eq!(fate, Some(Fate::Crashed));
        assert_eq!(rider.x / BLOCK, 17);
    }

    #[test]
    fn a_ship_climbs_while_held_and_sinks_when_released() {
        let mut ship = Rider {
            form: Form::Ship,
            height: 2 * BLOCK,
            ..Rider::new()
        };
        ship.step(true);
        assert!(ship.velocity > 0);
        ship.step(false);
        ship.step(false);
        assert!(ship.velocity < 0);
    }

    #[test]
    fn a_flipped_rider_is_drawn_from_the_ceiling() {
        let rider = Rider {
            flipped: true,
            ..Rider::new()
        };
        assert_eq!(rider.altitude(), CEILING);
    }
}
