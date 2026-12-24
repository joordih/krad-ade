use krad_domain::{
    AcpPermissionKind, AcpPermissionOption, AcpPermissionOptionId, Question, QuestionOption,
    ToolCall, ToolKind,
};
use std::collections::HashSet;

use crate::live::control::{AskAnswer, AskKind};

const FEWEST_ANSWERS: usize = 2;
const ONLY_OFFERED_TEXT: &str = "This agent only takes one of the answers it offers.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct NotOffered;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Pick {
    question: Question,
    options: Vec<AcpPermissionOption>,
}

impl Pick {
    pub(super) fn from_permission(
        tool: &ToolCall,
        options: &[AcpPermissionOption],
    ) -> Option<Self> {
        let asks = matches!(tool.kind, ToolKind::Question | ToolKind::Other)
            && options.len() >= FEWEST_ANSWERS
            && options
                .iter()
                .all(|option| option.kind == AcpPermissionKind::AllowOnce);
        let mut names = HashSet::new();
        let mut ids = HashSet::new();
        let told_apart = options.iter().all(|option| {
            !option.name.trim().is_empty() && names.insert(&option.name) && ids.insert(&option.id)
        });
        if !asks || !told_apart || !tool.edits.is_empty() {
            return None;
        }
        let text = [&tool.summary, &tool.name]
            .into_iter()
            .find(|text| !text.trim().is_empty())?
            .clone();
        Some(Self {
            question: Question {
                text,
                header: None,
                options: options
                    .iter()
                    .map(|option| QuestionOption {
                        label: option.name.clone(),
                        description: None,
                    })
                    .collect(),
                multi_select: false,
            },
            options: options.to_vec(),
        })
    }

    pub(super) fn kind(&self) -> AskKind {
        AskKind::Questions(vec![self.question.clone()])
    }

    pub(super) fn reasked(&self) -> AskKind {
        AskKind::Questions(vec![Question {
            header: Some(ONLY_OFFERED_TEXT.to_owned()),
            ..self.question.clone()
        }])
    }

    pub(super) fn picked(
        &self,
        answer: &AskAnswer,
    ) -> Result<Option<&AcpPermissionOptionId>, NotOffered> {
        let AskAnswer::Answers(answers) = answer else {
            return Ok(None);
        };
        let [answer] = answers.as_slice() else {
            return Err(NotOffered);
        };
        let [label] = answer.labels.as_slice() else {
            return Err(NotOffered);
        };
        self.options
            .iter()
            .find(|option| option.name == *label)
            .map(|option| Some(&option.id))
            .ok_or(NotOffered)
    }
}
