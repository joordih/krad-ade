use super::{code, document, files, Load, Model, SourceLine};
use crate::{features::session::PreparedDetail, runtime::bridge::files::Project};
use crate::{
    shell as home,
    ui::widgets::{label, MUTED, SUB},
    Page, State,
};
use krad_domain::{FileView, OpenFile};
use krad_host::HostLink;
use rune::{col, row, El, Tx};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

enum Content {
    Code(Vec<SourceLine>),
    Patch(Option<Arc<PreparedDetail>>),
}

fn load(link: &HostLink, root: &Path, file: &OpenFile) -> Result<Content, String> {
    let commit = match &file.view {
        FileView::Edit => return files::read_on(link, root, &file.path).map(Content::Code),
        FileView::Changes => None,
        FileView::Commit(id) => Some(
            id.0.parse::<krad_domain::GitObjectId>()
                .map_err(|error| error.to_string())?,
        ),
    };
    if !link.is_local() {
        crate::runtime::files::checked_path(link, root, Path::new(""))?;
    }
    let patch = krad_repo::pinned_patch(link, root, &file.path, commit.as_ref())
        .map_err(|error| error.to_string())?;
    Ok(Content::Patch(
        patch.map(|patch| Arc::new(PreparedDetail::from(patch))),
    ))
}

#[derive(Default)]
pub(crate) struct Preview {
    target: Option<(Project, OpenFile)>,
    document: Option<(Project, PathBuf)>,
    source: Load<Content>,
}

impl Preview {
    pub(crate) fn poll(&mut self, tx: &mut Tx) -> bool {
        self.source.poll(tx)
    }

    pub(crate) fn sync_document(&self, drafts: &mut crate::features::drafts::Model) {
        if let Some((project, path)) = &self.document {
            if drafts.is_in(&project.root) {
                drafts.show(path);
            }
        }
    }

    pub(crate) fn document_path(&self, drafts: &crate::features::drafts::Model) -> Option<&Path> {
        self.document
            .as_ref()
            .filter(|(project, _)| drafts.is_in(&project.root))
            .map(|(_, path)| path.as_path())
    }

    fn matches(&self, root: &Project, path: &OpenFile) -> bool {
        self.target
            .as_ref()
            .is_some_and(|(project, file)| project == root && file == path)
    }

    fn open(&mut self, root: Project, path: OpenFile, link: HostLink) {
        self.target = Some((root.clone(), path.clone()));
        self.source.start(move || load(&link, &root.root, &path));
    }

    pub(crate) fn view(&self, root: &Path, file: &OpenFile, home: &home::Model) -> El {
        let path = &file.path;
        let drafts = &home.drafts;
        let editor = &home.editor;
        let Some((scope, _)) = home.project_files().filter(|(p, _)| p.root == root) else {
            return label(home.remote_editor_status(), 13., MUTED).key("session-file-offline");
        };
        let project = scope.clone();
        let relative = path.to_owned();
        let open = label("Open in Editor", 13., SUB)
            .key("session-file-editor")
            .label("Open in Editor")
            .role("button")
            .focusable(true)
            .press_on_return()
            .px(8.)
            .py(5.)
            .radius(5.)
            .hover_fill(crate::ui::theme::wash().alpha(0.08))
            .on_press(move |s: &mut State| {
                let home = &mut s.home;
                if !home
                    .project_files()
                    .is_some_and(|(active, _)| active == project)
                {
                    return;
                }
                home.navigate(Page::Editor);
                home.editor
                    .open_project_file(&project.root, relative.clone(), &home.drafts);
            });
        let mut bar = row()
            .center_y()
            .px(12.)
            .gap(8.)
            .child(super::file_icon(home, path).key("session-file-icon"))
            .child(
                label(&path.to_string_lossy(), 13., MUTED)
                    .min_w(0.)
                    .grow(1.)
                    .truncate_fade(),
            )
            .child(open);
        let body = if file.view == FileView::Edit {
            bar = bar.child(drafts.button(path));
            let shown = (scope.clone(), path.to_owned());
            let hidden = shown.clone();
            col()
                .key(format!("session-document-{}", path.display()))
                .grow(1.)
                .min_w(0.)
                .min_h(0.)
                .on_mount(move |s: &mut State, tx: &mut Tx| {
                    let home = &mut s.home;
                    home.session_file.document = Some(shown.clone());
                    if home.drafts.is_in(&shown.0.root) {
                        home.drafts.refresh(&shown.1);
                    }
                    tx.request_poll();
                })
                .on_unmount(move |s: &mut State, _: &mut Tx| {
                    if s.home.session_file.document.as_ref() == Some(&hidden) {
                        s.home.session_file.document = None;
                    }
                })
                .child(
                    document::view(editor, path, drafts)
                        .unwrap_or_else(|| self.preview(&scope, file, editor)),
                )
        } else {
            let title = if let FileView::Commit(id) = &file.view {
                id.short()
            } else {
                "Working tree"
            };
            bar = bar.child(label(title, 13., SUB).key("pinned-revision"));
            if home.bridge.connected() {
                self.preview(&scope, file, editor)
            } else {
                label("Connect to Krad to view changes", 13., MUTED)
            }
        };
        col()
            .key("session-file")
            .grow(1.)
            .min_h(0.)
            .min_w(0.)
            .gap(6.)
            .child(bar)
            .child(body)
    }

    fn preview(&self, root: &Project, path: &OpenFile, editor: &Model) -> El {
        let project = root.to_owned();
        let relative = path.to_owned();
        let target = (project.clone(), relative.clone());
        let body = col()
            .key(format!("session-source-{target:?}"))
            .grow(1.)
            .min_w(0.)
            .min_h(0.)
            .on_mount(move |s: &mut State, _: &mut Tx| {
                if let Some((current, link)) = s.home.project_files().filter(|(p, _)| p == &project)
                {
                    s.home.session_file.open(current, relative.clone(), link);
                }
            })
            .on_unmount(move |s: &mut State, _: &mut Tx| {
                if s.home.session_file.matches(&target.0, &target.1) {
                    let document = s.home.session_file.document.take();
                    s.home.session_file = Self {
                        document,
                        ..Self::default()
                    };
                }
            });
        let message = match &self.source {
            _ if !self.matches(root, path) => "Opening file…",
            Load::Ready(Content::Patch(Some(detail))) => return body.child(detail.pinned()),
            Load::Ready(Content::Patch(None)) => "No changes in this file",
            Load::Ready(Content::Code(lines)) if !lines.is_empty() => {
                let gutter = code::gutter_width(editor, lines.len());
                return body.scroll_xy().child(
                    col()
                        .key("session-file-lines")
                        .selection_group(true)
                        .growth(rune::GrowthSpec::default())
                        .virtual_rows_version((lines.len(), editor.font_size))
                        .virtual_rows(
                            lines.len(),
                            editor.line_height(),
                            |_: &State, i| i.to_string().into(),
                            move |s: &State, i| {
                                let Load::Ready(Content::Code(lines)) = &s.home.session_file.source
                                else {
                                    return rune::el();
                                };
                                lines.get(i).map_or_else(rune::el, |line| {
                                    code::source_row(&s.home.editor, line, i, MUTED, gutter, None)
                                })
                            },
                        ),
                );
            }
            Load::Ready(_) => "Empty file",
            Load::Failed(message) => message,
            _ => "Opening file…",
        };
        body.center().child(label(message, 13., MUTED))
    }
}
