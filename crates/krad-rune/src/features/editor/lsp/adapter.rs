use super::super::Problem;
use krad_domain::ProblemSeverity;
use krad_host::HostLink;
use krad_lsp::lsp_types::{
    Diagnostic, DiagnosticSeverity, DocumentDiagnosticReport, DocumentDiagnosticReportResult, Uri,
};
use krad_lsp::uri_path;
use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
};

pub(super) struct Roots {
    root: PathBuf,
    canonical: Option<PathBuf>,
}

impl Roots {
    pub(super) fn new(link: &HostLink, root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
            canonical: link.canonicalize(root).ok().filter(|path| path != root),
        }
    }

    pub(super) fn relative(&self, uri: &Uri) -> Option<PathBuf> {
        self.within(&uri_path(uri)?)
    }

    pub(super) fn within(&self, absolute: &Path) -> Option<PathBuf> {
        [Some(&self.root), self.canonical.as_ref()]
            .into_iter()
            .flatten()
            .find_map(|root| absolute.strip_prefix(root).ok())
            .filter(|relative| !relative.as_os_str().is_empty())
            .map(Path::to_path_buf)
    }
}

pub(super) fn severity(diagnostic: &Diagnostic) -> ProblemSeverity {
    match diagnostic.severity {
        Some(DiagnosticSeverity::WARNING) => ProblemSeverity::Warning,
        Some(DiagnosticSeverity::INFORMATION) => ProblemSeverity::Info,
        Some(DiagnosticSeverity::HINT) => ProblemSeverity::Hint,
        _ => ProblemSeverity::Error,
    }
}

pub(super) fn problem(relative: &Path, diagnostic: &Diagnostic) -> Problem {
    let message = diagnostic
        .message
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default()
        .to_owned();
    Problem {
        severity: severity(diagnostic),
        message,
        path: Some(relative.to_path_buf()),
        line: usize::try_from(diagnostic.range.start.line)
            .ok()
            .map(|line| line.saturating_add(1)),
    }
}

pub(super) fn problems(relative: &Path, diagnostics: &[Diagnostic]) -> Vec<Problem> {
    let mut problems: Vec<Problem> = diagnostics
        .iter()
        .map(|diagnostic| problem(relative, diagnostic))
        .collect();
    problems.sort_by_key(|problem| (problem.line, problem.severity));
    problems
}

pub(super) fn pulled(report: DocumentDiagnosticReportResult) -> Option<Vec<Diagnostic>> {
    match report {
        DocumentDiagnosticReportResult::Report(DocumentDiagnosticReport::Full(full)) => {
            Some(full.full_document_diagnostic_report.items)
        }
        DocumentDiagnosticReportResult::Report(DocumentDiagnosticReport::Unchanged(_))
        | DocumentDiagnosticReportResult::Partial(_) => None,
    }
}

pub(super) struct Store<K> {
    files: HashMap<K, BTreeMap<PathBuf, Vec<Problem>>>,
}

impl<K> Default for Store<K> {
    fn default() -> Self {
        Self {
            files: HashMap::new(),
        }
    }
}

impl<K: Eq + std::hash::Hash> Store<K> {
    pub(super) fn set(&mut self, source: K, path: PathBuf, problems: Vec<Problem>) -> bool {
        let files = self.files.entry(source).or_default();
        if problems.is_empty() {
            return files.remove(&path).is_some();
        }
        if files.get(&path) == Some(&problems) {
            return false;
        }
        files.insert(path, problems);
        true
    }

    pub(super) fn forget_source(&mut self, source: &K) -> bool {
        self.files
            .remove(source)
            .is_some_and(|files| !files.is_empty())
    }

    pub(super) fn forget_path(&mut self, path: &Path) -> bool {
        let mut forgot = false;
        for files in self.files.values_mut() {
            forgot |= files.remove(path).is_some();
        }
        forgot
    }

    pub(super) fn clear(&mut self) -> bool {
        let had = self.files.values().any(|files| !files.is_empty());
        self.files.clear();
        had
    }

    pub(super) fn problems(&self) -> Vec<Problem> {
        let mut merged: BTreeMap<&Path, Vec<&Problem>> = BTreeMap::new();
        for (path, problems) in self.files.values().flatten() {
            merged.entry(path).or_default().extend(problems);
        }
        merged
            .into_values()
            .flat_map(|mut problems| {
                problems.sort_by_key(|problem| (problem.line, problem.severity));
                problems.into_iter().cloned()
            })
            .collect()
    }
}
