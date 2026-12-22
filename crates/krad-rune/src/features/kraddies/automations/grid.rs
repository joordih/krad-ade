use super::{card, col, row, small, space, El, KraddieRecord, LocalMoment, State, SystemTime};

pub(super) fn view(records: &[KraddieRecord], columns: usize) -> El {
    let mut count = 0;
    let ends = records
        .iter()
        .map(|record| {
            count += record.routines.len();
            count
        })
        .collect::<Vec<_>>();
    if count == 0 {
        return small("No saved automations");
    }
    let now = LocalMoment::utc(SystemTime::now());
    col()
        .key("automation-grid")
        .gap(10.)
        .w_full()
        .growth(rune::GrowthSpec::default())
        .virtual_rows_version((count, columns))
        .virtual_rows(
            count.div_ceil(columns),
            110.,
            |_: &State, i| format!("routine-row-{i}").into(),
            move |s: &State, i| {
                let m = &s.home.kraddies;
                let records = super::current_records(s);
                let mut cards = row().w_full().gap(10.);
                for n in i * columns..(i + 1) * columns {
                    let index = ends.partition_point(|end| *end <= n);
                    let start = index.checked_sub(1).map_or(0, |j| ends[j]);
                    let cell = records
                        .get(index)
                        .and_then(|owner| {
                            owner
                                .routines
                                .get(n - start)
                                .map(|routine| card(m, owner, routine, now))
                        })
                        .unwrap_or_else(|| space().w(0.));
                    cards = cards.child(cell);
                }
                cards
            },
        )
}
