use super::{
    col, ink, label, review, row, send, target, AskAnswer, ChatAsk, El, Field, PickedAnswer,
    Question, Response, ScrollSpec, State, DARK, DIM, FG, SOFT,
};

impl Field {
    fn toggle(&mut self, choice: &str, multi: bool) {
        if !multi {
            self.choices.clear();
            self.own = None;
        }
        if let Some(i) = self.choices.iter().position(|v| v == choice) {
            self.choices.remove(i);
        } else {
            self.choices.push(choice.to_owned());
        }
    }

    fn custom(&self) -> Option<&str> {
        self.own
            .as_ref()
            .map(|t| t.text.trim())
            .filter(|s| !s.is_empty())
    }
    pub(super) fn labels(&self, multi: bool) -> Vec<String> {
        let mut labels = self.choices.clone();
        if let Some(own) = self.custom() {
            if !multi {
                return vec![own.to_owned()];
            }
            if !labels.iter().any(|l| l == own) {
                labels.push(own.to_owned());
            }
        }
        labels
    }
}

impl Response {
    fn question(&self, request: &ChatAsk, index: usize, q: &Question) -> El {
        let mut card = col().gap(6.);
        if let Some(header) = &q.header {
            card = card.child(label(header, 12., DIM).wrap());
        }
        card = card.child(label(&q.text, 14., FG).wrap().selectable(true));
        if q.multi_select {
            card = card.child(label("Choose all that apply", 12., SOFT));
        }
        let field = self.field(request, index);
        for (i, option) in q.options.iter().enumerate() {
            let name = &option.label;
            if name.trim().is_empty()
                || name
                    .trim()
                    .trim_end_matches(['.', '…'])
                    .eq_ignore_ascii_case("Other")
            {
                continue;
            }
            let picked = field.is_some_and(|f| {
                (q.multi_select || f.custom().is_none()) && f.choices.contains(name)
            });
            let mut description = col()
                .gap(2.)
                .grow(1.)
                .min_w(0.)
                .child(label(name, 14., FG).wrap());
            if let Some(detail) = &option.description {
                description = description.child(label(detail, 13., SOFT).wrap());
            }
            let choice = name.clone();
            let id = target(request);
            let multi = q.multi_select;
            card = card.child(
                row()
                    .gap(8.)
                    .padding(8.)
                    .radius(6.)
                    .focusable(true)
                    .role("button")
                    .label(name.clone())
                    .key(format!("chat-option-{}-{index}-{i}", request.ask.0))
                    .fill(crate::ui::theme::wash().alpha(if picked { 0.11 } else { 0.03 }))
                    .hover_fill(crate::ui::theme::wash().alpha(0.09))
                    .child(label(
                        match (multi, picked) {
                            (true, true) => "☑",
                            (true, false) => "☐",
                            (false, true) => "◉",
                            (false, false) => "○",
                        },
                        14.,
                        SOFT,
                    ))
                    .child(description)
                    .on_press(move |s: &mut State| {
                        s.home
                            .asked_chat(&id.0)
                            .response
                            .bind(&id)
                            .fields
                            .entry(index)
                            .or_default()
                            .toggle(&choice, multi);
                    }),
            );
        }
        card.child(self.input(request, index, "Your answer…"))
    }

    fn answers(&self, request: &ChatAsk, questions: &[Question]) -> Vec<PickedAnswer> {
        questions
            .iter()
            .enumerate()
            .map(|(i, q)| PickedAnswer {
                question: q.text.clone(),
                labels: self
                    .field(request, i)
                    .map_or_else(Vec::new, |field| field.labels(q.multi_select)),
            })
            .collect()
    }

    pub(in crate::features::chat::permission) fn questions(
        &self,
        request: &ChatAsk,
        questions: &[Question],
    ) -> El {
        let answers = self.answers(request, questions);
        let ready = super::complete(questions, &answers);
        let confirming = ready && self.reviewing && self.current(request);
        let mut scroll = col()
            .key(format!("chat-questions-{}-{confirming}", request.ask.0))
            .gap(14.)
            .padding(10.)
            .fill(ink(DARK))
            .border(1., crate::ui::theme::wash().alpha(0.08))
            .radius(6.)
            .max_h(256.)
            .scroll(ScrollSpec::default());
        let mut actions = row().gap(8.);
        if confirming {
            for answer in &answers {
                let mut summary = col()
                    .gap(4.)
                    .child(label(&answer.question, 14., SOFT).wrap());
                for value in &answer.labels {
                    summary = summary.child(label(value, 14., FG).wrap());
                }
                scroll = scroll.child(summary);
            }
            actions = actions.child(review(request, "Back", false)).child(send(
                request,
                "Send answers",
                AskAnswer::Answers(answers),
            ));
        } else {
            for (i, q) in questions.iter().enumerate() {
                scroll = scroll.child(self.question(request, i, q));
            }
            actions = actions.child(if ready {
                review(request, "Review answers", true)
            } else if questions.is_empty() || answers.iter().all(|a| !a.labels.is_empty()) {
                label(
                    "This questionnaire has missing or repeated questions.",
                    13.,
                    SOFT,
                )
                .wrap()
            } else {
                label("Answer each question to continue.", 13., SOFT)
            });
            actions = actions.center_y().child(super::skip(request));
        }
        col().gap(10.).child(scroll).child(actions)
    }
}
