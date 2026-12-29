const OPEN: &str = "<krad-ade-instructions>";
const CLOSE: &str = "</krad-ade-instructions>";
const LINE_BREAK: &str = "\n";
const PARAGRAPH_BREAK: &str = "\n\n";

pub(crate) fn with_instructions(instructions: Option<&str>, text: &str) -> String {
    match instructions.map(str::trim).filter(|kept| !kept.is_empty()) {
        Some(kept) => {
            format!("{OPEN}{LINE_BREAK}{kept}{LINE_BREAK}{CLOSE}{PARAGRAPH_BREAK}{text}")
        }
        None => text.to_owned(),
    }
}

pub(crate) fn without_instructions(text: &str) -> &str {
    text.trim_start()
        .strip_prefix(OPEN)
        .and_then(|rest| rest.split_once(CLOSE))
        .map_or(text, |(_, after)| after.trim_start())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_prompt_carries_the_app_instructions_ahead_of_the_user_text() {
        assert_eq!(
            with_instructions(Some("You lead this session.\n"), "fix the build"),
            "<krad-ade-instructions>\nYou lead this session.\n</krad-ade-instructions>\n\nfix the build"
        );
        assert_eq!(with_instructions(Some("  "), "hi"), "hi");
        assert_eq!(with_instructions(None, "hi"), "hi");
    }

    #[test]
    fn the_user_text_comes_back_without_the_instructions() {
        let sent = with_instructions(Some("You lead this session."), "fix the build");
        assert_eq!(without_instructions(&sent), "fix the build");
        assert_eq!(without_instructions("fix the build"), "fix the build");
        assert_eq!(
            without_instructions("quote </krad-ade-instructions> as text"),
            "quote </krad-ade-instructions> as text"
        );
    }
}
