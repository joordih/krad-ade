use std::collections::HashSet;
use std::sync::LazyLock;

use super::rider::{Fate, Form, Rider, BLOCK};

const TICKS_PER_CHOICE: usize = 5;
const CRUISE: i32 = 3 * BLOCK - BLOCK / 2;
const FORESIGHT: i32 = 14;

static ROUTE: LazyLock<Vec<bool>> = LazyLock::new(route);

struct Moment {
    before: Rider,
    tried: usize,
}

fn preferred(rider: &Rider) -> bool {
    rider.form == Form::Ship && rider.height + rider.velocity * FORESIGHT < CRUISE
}

fn route() -> Vec<bool> {
    let mut seen = HashSet::new();
    let mut choices: Vec<bool> = Vec::new();
    let mut moments = vec![Moment {
        before: Rider::new(),
        tried: 0,
    }];
    while !moments.is_empty() {
        choices.truncate(moments.len() - 1);
        let Some(moment) = moments.last_mut().filter(|moment| moment.tried < 2) else {
            moments.pop();
            continue;
        };
        let hold = preferred(&moment.before) != (moment.tried == 1);
        moment.tried += 1;
        let mut rider = moment.before;
        let fate = (0..TICKS_PER_CHOICE)
            .map(|_| rider.step(hold))
            .find(|fate| *fate != Fate::Alive)
            .unwrap_or(Fate::Alive);
        choices.push(hold);
        match fate {
            Fate::Finished => return choices,
            Fate::Alive if seen.insert(rider) => moments.push(Moment {
                before: rider,
                tried: 0,
            }),
            Fate::Alive | Fate::Crashed => {}
        }
    }
    Vec::new()
}

pub(super) fn holds(tick: usize) -> bool {
    ROUTE
        .get(tick / TICKS_PER_CHOICE)
        .copied()
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_whole_level_can_be_beaten() {
        let mut rider = Rider::new();
        let mut tick = 0;
        let fate = loop {
            let fate = rider.step(holds(tick));
            tick += 1;
            if fate != Fate::Alive {
                break fate;
            }
        };
        assert_eq!(fate, Fate::Finished, "stopped at block {}", rider.x / BLOCK);
    }
}
