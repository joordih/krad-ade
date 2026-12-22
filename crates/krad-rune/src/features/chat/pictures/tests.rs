use super::*;

fn draft(text: &str) -> TextEdit {
    let mut draft = TextEdit::new(text);
    draft.set_caret(text.len());
    draft
}

#[test]
fn a_picture_sits_at_the_caret_and_goes_out_numbered() {
    let mut edit = draft("compare with this");
    edit.set_caret("compare".len());
    insert(&mut edit, "a.png", "first.png");
    append(&mut edit, " and");
    insert(&mut edit, "b.png", "image.png");
    assert_eq!(edit.text, "compare first.png with this and image.png ");
    assert_eq!(ids(&edit), ["a.png", "b.png"]);
    let text = outgoing(&edit);
    assert_eq!(
        text,
        "compare [Image #1: first.png] with this and [Image #2: image.png] "
    );
    let names: Vec<&str> = tokens(&text).map(|token| token.name).collect();
    assert_eq!(names, ["first.png", "image.png"]);
}

#[test]
fn removing_a_picture_keeps_the_text_and_can_be_undone() {
    let mut edit = draft("see");
    insert(&mut edit, "a", "a.png");
    insert(&mut edit, "b", "b.png");
    remove(&mut edit, "a");
    assert_eq!(edit.text, "see b.png ");
    assert_eq!(ids(&edit), ["b"]);
    edit.undo();
    assert_eq!(ids(&edit), ["a", "b"]);
}

#[test]
fn a_numbered_place_is_filled_or_dropped() {
    let mut edit = draft("see [Image #1: a.png] and [Image #2: b.png] now");
    assert!(fill(&mut edit, 1, "saved-a"));
    assert!(!fill(&mut edit, 1, "again"));
    drop_number(&mut edit, 2);
    assert_eq!(edit.text, "see a.png and now");
    assert_eq!(ids(&edit), ["saved-a"]);
}

#[test]
fn odd_names_stay_readable_in_the_text() {
    let mut edit = draft("");
    insert(&mut edit, "a", "shot [2].png");
    assert_eq!(outgoing(&edit), "[Image #1: shot (2).png] ");
    let long = shown_name(&format!("{}.png", "x".repeat(90)));
    assert_eq!(long.chars().count(), NAME_LENGTH);
    assert_eq!(long.rsplit('.').next(), Some("png"));
    assert_eq!(tokens("[Image #1] [Image #x: a] [Image #2: ]").count(), 0);
}
