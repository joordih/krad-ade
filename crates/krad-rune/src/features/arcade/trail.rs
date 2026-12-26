mod scene;

use std::collections::VecDeque;
use std::time::Duration;

use super::board::{
    Board, Cell, Dice, Dot, Heading, Play, Span, Steer, CELLS_Y, CELL_COUNT, MAX_STEP,
};

const START_LENGTH: i32 = 4;
const START_ROW: i32 = CELLS_Y / 2;
const START_PERIOD: f32 = 0.12;
const MIN_PERIOD: f32 = 0.055;
const SPEEDUP_PER_TOKEN: f32 = 0.985;
const GROWTH: u32 = 2;
const QUEUED_TURNS: usize = 2;
const TOKENS_PER_MOTH: u32 = 5;
const MOTH_POINTS: u32 = 5;
const MOTH_LIFE: f32 = 9.0;
const MOTH_FADE: f32 = 2.5;
const MOTH_BLINK: f32 = 0.2;
const MOTH_FLAP: f32 = 0.12;
const MOTH_HOP: f32 = 0.55;
const TOKENS_PER_ROCK: u32 = 6;
const ROCK_LENGTH: i32 = 3;
const MAX_ROCKS: usize = 24;
const ROCK_CLEARANCE: u32 = 10;

fn blinks(time: f32, period: f32) -> bool {
    time.rem_euclid(period * 2.0) < period
}

struct Moth {
    cell: Cell,
    left: f32,
    hop: f32,
}

impl Moth {
    const fn at(cell: Cell) -> Self {
        Self {
            cell,
            left: MOTH_LIFE,
            hop: MOTH_HOP,
        }
    }

    fn fades(&self) -> bool {
        self.left < MOTH_FADE && blinks(self.left, MOTH_BLINK)
    }

    fn flaps(&self) -> bool {
        blinks(self.left, MOTH_FLAP)
    }
}

pub(super) struct Trail {
    play: Play,
    span: Span,
    body: VecDeque<Cell>,
    heading: Heading,
    moved: Heading,
    vacated: Option<(Cell, Heading)>,
    turns: VecDeque<Heading>,
    growing: u32,
    token: Option<Cell>,
    moth: Option<Moth>,
    rocks: Vec<Cell>,
    eaten: u32,
    clock: f32,
    points: u32,
    dice: Dice,
}

impl Trail {
    pub(super) fn new() -> Self {
        Self::with_dice(Dice::new(), Span::default())
    }

    fn with_dice(dice: Dice, span: Span) -> Self {
        let body = (1..=START_LENGTH)
            .rev()
            .map(|x| Cell::new(x, START_ROW))
            .collect();
        let mut trail = Self {
            play: Play::Demo,
            span,
            body,
            heading: Heading::Right,
            moved: Heading::Right,
            vacated: None,
            turns: VecDeque::new(),
            growing: 0,
            token: None,
            moth: None,
            rocks: Vec::new(),
            eaten: 0,
            clock: 0.0,
            points: 0,
            dice,
        };
        trail.place_token();
        trail
    }

    fn width(&self) -> i32 {
        self.span.cells()
    }

    fn head(&self) -> Cell {
        self.body
            .front()
            .copied()
            .unwrap_or(Cell::new(0, START_ROW))
    }

    fn occupied(&self) -> Vec<bool> {
        let mut occupied = vec![false; CELL_COUNT];
        let keeps_tail = self.growing > 0;
        let len = self.body.len();
        for (at, cell) in self.body.iter().enumerate() {
            if keeps_tail || at + 1 < len {
                occupied[cell.index()] = true;
            }
        }
        for rock in &self.rocks {
            occupied[rock.index()] = true;
        }
        occupied
    }

    fn free_cells(&self) -> Vec<Cell> {
        let mut taken = vec![false; CELL_COUNT];
        let moth = self.moth.as_ref().map(|moth| moth.cell);
        let held = self.body.iter().chain(&self.rocks);
        for cell in held.copied().chain(moth).chain(self.token) {
            taken[cell.index()] = true;
        }
        (0..CELLS_Y)
            .flat_map(|y| (0..self.width()).map(move |x| Cell::new(x, y)))
            .filter(|cell| !taken[cell.index()])
            .collect()
    }

    fn any_free_cell(&mut self) -> Option<Cell> {
        let free = self.free_cells();
        free.get(self.dice.below(free.len())).copied()
    }

    fn place_token(&mut self) {
        self.token = None;
        self.token = self.any_free_cell();
    }

    fn place_rock(&mut self) {
        if self.rocks.len() >= MAX_ROCKS {
            return;
        }
        let free = self.free_cells();
        let head = self.head();
        let spots: Vec<Cell> = free
            .iter()
            .copied()
            .filter(|cell| cell.distance(head) > ROCK_CLEARANCE)
            .filter(|cell| {
                (-1..=ROCK_LENGTH).all(|dx| {
                    (-1..=1).all(|dy| {
                        let near = Cell::new(cell.x + dx, cell.y + dy);
                        free.contains(&near)
                    })
                })
            })
            .collect();
        if let Some(spot) = spots.get(self.dice.below(spots.len())) {
            self.rocks
                .extend((0..ROCK_LENGTH).map(|dx| Cell::new(spot.x + dx, spot.y)));
        }
    }

    fn eat(&mut self) {
        let head = self.head();
        if self.moth.as_ref().is_some_and(|moth| moth.cell == head) {
            self.moth = None;
            self.points += MOTH_POINTS;
            self.growing += GROWTH;
        }
        if Some(head) != self.token {
            return;
        }
        self.points += 1;
        self.eaten += 1;
        self.growing += GROWTH;
        self.place_token();
        if self.eaten.is_multiple_of(TOKENS_PER_ROCK) {
            self.place_rock();
        }
        if self.moth.is_none() && self.eaten.is_multiple_of(TOKENS_PER_MOTH) {
            self.moth = self.any_free_cell().map(Moth::at);
        }
    }

    fn flutter(&mut self, dt: f32) {
        let Some(mut moth) = self.moth.take() else {
            return;
        };
        moth.left -= dt;
        moth.hop -= dt;
        if moth.left <= 0.0 {
            return;
        }
        if moth.hop <= 0.0 {
            moth.hop += MOTH_HOP;
            let free = self.free_cells();
            let ways: Vec<Cell> = Heading::ALL
                .into_iter()
                .map(|heading| moth.cell.toward(heading).wrapped(self.width()))
                .filter(|cell| free.contains(cell))
                .collect();
            if let Some(next) = ways.get(self.dice.below(ways.len())) {
                moth.cell = *next;
            }
        }
        self.moth = Some(moth);
    }

    fn period(&self) -> f32 {
        (0..self.eaten)
            .fold(START_PERIOD, |period, _| period * SPEEDUP_PER_TOKEN)
            .max(MIN_PERIOD)
    }

    fn room_after(&self, heading: Heading, occupied: &[bool]) -> usize {
        let start = self.head().toward(heading).wrapped(self.width());
        if occupied[start.index()] {
            return 0;
        }
        let mut seen = vec![false; CELL_COUNT];
        let mut queue = VecDeque::from([start]);
        seen[start.index()] = true;
        let mut room = 0;
        while let Some(at) = queue.pop_front() {
            room += 1;
            for next in Heading::ALL.map(|heading| at.toward(heading).wrapped(self.width())) {
                if !occupied[next.index()] && !seen[next.index()] {
                    seen[next.index()] = true;
                    queue.push_back(next);
                }
            }
        }
        room
    }

    fn path_to_token(&self, occupied: &[bool]) -> Option<Heading> {
        let token = self.token?;
        let head = self.head();
        let mut first: Vec<Option<Heading>> = vec![None; CELL_COUNT];
        let mut seen = vec![false; CELL_COUNT];
        let mut queue = VecDeque::from([head]);
        seen[head.index()] = true;
        while let Some(at) = queue.pop_front() {
            if at == token {
                return first[at.index()];
            }
            for heading in Heading::ALL {
                let next = at.toward(heading).wrapped(self.width());
                if occupied[next.index()] || seen[next.index()] {
                    continue;
                }
                seen[next.index()] = true;
                first[next.index()] = first[at.index()].or(Some(heading));
                queue.push_back(next);
            }
        }
        None
    }

    fn autopilot(&self) -> Heading {
        let occupied = self.occupied();
        let length = self.body.len();
        if let Some(heading) = self
            .path_to_token(&occupied)
            .filter(|heading| self.room_after(*heading, &occupied) > length)
        {
            return heading;
        }
        Heading::ALL
            .into_iter()
            .filter(|heading| *heading != self.heading.reverse())
            .max_by_key(|heading| self.room_after(*heading, &occupied))
            .unwrap_or(self.heading)
    }

    fn advance(&mut self) {
        if self.play == Play::Demo {
            self.heading = self.autopilot();
        } else if let Some(turn) = self.turns.pop_front() {
            self.heading = turn;
        }
        let next = self.head().toward(self.heading).wrapped(self.width());
        if self.occupied()[next.index()] {
            match self.play {
                Play::Demo => self.restart(Play::Demo),
                Play::Playing | Play::Crashed => self.play = Play::Crashed,
            }
            return;
        }
        self.moved = self.heading;
        self.body.push_front(next);
        self.eat();
        if self.growing > 0 {
            self.growing -= 1;
            self.vacated = None;
        } else {
            let tail = self.body.pop_back();
            self.vacated = tail.zip(self.body.back()).and_then(|(tail, last)| {
                Heading::ALL
                    .into_iter()
                    .find(|heading| tail.toward(*heading).wrapped(self.width()) == *last)
                    .map(|heading| (tail, heading))
            });
        }
        if self.token.is_none() {
            let points = self.points;
            self.restart(self.play);
            self.points = points;
        }
    }
}

impl Board for Trail {
    fn play(&self) -> Play {
        self.play
    }

    fn points(&self) -> u32 {
        self.points
    }

    fn restart(&mut self, play: Play) {
        let dice = std::mem::replace(&mut self.dice, Dice::seeded(0));
        *self = Self::with_dice(dice, self.span);
        self.play = play;
    }

    fn steer(&mut self, steer: Steer) {
        let Steer::Turn(heading) = steer else {
            return;
        };
        let last = self.turns.back().copied().unwrap_or(self.heading);
        if heading == last || heading == last.reverse() || self.turns.len() >= QUEUED_TURNS {
            return;
        }
        self.turns.push_back(heading);
    }

    fn resize(&mut self, span: Span) {
        if self.span != span {
            self.span = span;
            self.restart(self.play);
        }
    }

    fn step(&mut self, elapsed: Duration) {
        if self.play == Play::Crashed {
            return;
        }
        let dt = elapsed.min(MAX_STEP).as_secs_f32();
        self.flutter(dt);
        self.clock += dt;
        let mut period = self.period();
        while self.clock >= period && self.play != Play::Crashed {
            self.clock -= period;
            self.advance();
            period = self.period();
        }
    }

    fn dots(&self, out: &mut Vec<Dot>) {
        self.scene(out);
    }
}

#[cfg(test)]
mod tests;
