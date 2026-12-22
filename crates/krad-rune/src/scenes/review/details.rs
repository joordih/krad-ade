use super::parts::{
    c, dot, hair, heading, label, mono, space, strip, ACTIVE, BODY, GREEN, MUTED, RED, SUB, WHITE,
};
use rune::{col, el, row, Color, El, Icon, LoopSpec};

static RUNNING: Icon = Icon::svg(
    "review-running",
    r##"<svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke-width="1"><circle cx="5" cy="5" r="4.5" stroke="#3a3a3a"/><path d="M1.82 1.82A4.5 4.5 0 0 1 8.18 1.82" stroke="#aeaeae"/></svg>"##,
);

pub(super) fn commits() -> El {
    let mut list = col().px(16.).py(12.);
    for (hash, title, when) in [
        ("3f2c1a9", "Changelog: runtime owns session state", "2h"),
        ("a81e004", "Client drops to snapshot after one page", "3h"),
        ("77b9d12", "Batch events by 32 per frame", "5h"),
        ("c0e5f31", "Event bus with backpressure", "6h"),
        ("19ad7e2", "Move chat store to krad-runtime", "1d"),
        ("e4b0c88", "Snapshot and seq for clients", "1d"),
    ] {
        list = list
            .child(
                strip(12.)
                    .h(36.)
                    .px(8.)
                    .child(mono(hash, 12., MUTED).w(64.))
                    .child(label(title, 13., WHITE))
                    .child(space())
                    .child(label(when, 13., MUTED)),
            )
            .child(el().h(1.).fill(Color::srgba(0xff_ff_ff_0a)));
    }
    list
}
pub(super) fn pipeline() -> El {
    let mut stages = row().gap(32.).py(20.).px(24.);
    for (title, jobs) in [
        ("Check", &[("fmt", "8s"), ("clippy", "1m 12s")][..]),
        (
            "Test",
            &[
                ("unit", "2m 40s"),
                ("headless snapshots", "3m 02s"),
                ("web client", "1m 50s"),
            ][..],
        ),
        (
            "Package",
            &[
                ("macos-arm64", ""),
                ("linux-x64", ""),
                ("windows-x64", "4m 11s"),
            ][..],
        ),
    ] {
        let mut stage = col().w(200.).gap(6.).child(label(title, 13., MUTED).mb(4.));
        for (job, time) in jobs {
            let icon = if time.is_empty() {
                rune::icon(&RUNNING, 10.)
                    .key(job.to_owned())
                    .looping(LoopSpec::rotation(0.8))
            } else {
                dot(GREEN).ml(2.).mr(2.)
            };
            stage = stage.child(
                strip(10.)
                    .h(38.)
                    .px(13.)
                    .border(1., hair())
                    .radius(8.)
                    .child(icon)
                    .child(
                        label(job, 13., if time.is_empty() { MUTED } else { BODY })
                            .grow(1.)
                            .min_w(0.)
                            .shrink()
                            .wrap(),
                    )
                    .child(mono(time, 12., MUTED)),
            );
        }
        stages = stages.child(stage);
    }
    stages
}
pub(super) fn changes() -> El {
    let mut files = col().w(256.).px(8.).py(10.).gap(2.);
    for (mark, name, delta) in [
        ("M", "client.rs", "+48 −12"),
        ("A", "events.rs", "+120"),
        ("M", "session.rs", "+30 −97"),
        ("M", "sidebar.rs", "+64 −50"),
        ("M", "window.rs", "+22 −41"),
        ("M", "CHANGELOG.md", "+3"),
    ] {
        let active = name == "client.rs";
        files = files.child(
            strip(8.)
                .h(28.)
                .px(8.)
                .radius(6.)
                .fill(c(if active { ACTIVE } else { crate::ui::SURFACE }))
                .child(label(mark, 12., if mark == "A" { GREEN } else { 0xfd_e2_80 }).w(10.))
                .child(label(name, 13., if active { WHITE } else { SUB }))
                .child(space())
                .child(mono(delta, 11.5, MUTED)),
        );
    }
    let mut diff = col().grow(1.).pt(8.);
    for (line, code, ink) in [
        ("30", "impl Client {", MUTED),
        ("31", "    pub fn follow(&mut self, from: Seq) {", MUTED),
        ("32", "        let events = self.rt.poll();", RED),
        (
            "32",
            "        let events = self.rt.events_after(from);",
            GREEN,
        ),
        ("33", "        for batch in events.chunks(32) {", GREEN),
        ("34", "            self.apply(batch);", GREEN),
        ("35", "        }", GREEN),
        ("36", "    }", MUTED),
        ("37", "}", MUTED),
    ] {
        let (bg, bar) = match ink {
            GREEN => (0x00_14_01, 0x49_c9_70),
            RED => (0x24_02_00, RED),
            _ => (crate::ui::SURFACE, crate::ui::SURFACE),
        };
        diff = diff.child(
            strip(0.)
                .h(22.)
                .fill(c(bg))
                .child(el().w(2.).h(22.).fill(c(bar)))
                .child(mono(line, 12.5, ink).ml(31.).w(29.))
                .child(mono(code, 12.5, if ink == MUTED { SUB } else { WHITE })),
        );
    }
    let comment = col()
        .key("diff-comment")
        .transition(rune::Transition::offset(0., 6.))
        .transition_motion(crate::ui::motion::SETTLE, crate::ui::motion::SETTLE_EXIT)
        .ml(48.)
        .mr(16.)
        .mt(8.)
        .px(13.)
        .py(11.)
        .radius(8.)
        .fill(c(0x1f_1f_1f))
        .border(1., hair())
        .gap(4.)
        .child(strip(8.).child(heading("Diff comment", 13.)).child(label(
            "for the session agent",
            13.,
            MUTED,
        )))
        .child(label(
            "Batch size should come from settings, not a constant.",
            13.,
            BODY,
        ));
    row()
        .grow(1.)
        .child(files)
        .child(el().w(1.).fill(hair()))
        .child(diff.child(comment))
}
