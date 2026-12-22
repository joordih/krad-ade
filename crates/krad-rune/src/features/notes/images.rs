use super::{caption, Model, State, INSET, MUTED, SUB};
use crate::ui::{theme::color, Load};
use krad_host::{sftp::FileKind, HostLink};
use rune::{col, el, row, El, ImageLimits, Pixels, SurfaceFit, Tx};
use std::{
    collections::HashMap,
    path::{Component, Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

const LIMIT: u64 = 12 * 1024 * 1024;
static NEXT_ID: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone)]
pub(super) struct Project {
    root: PathBuf,
    link: HostLink,
}

impl Project {
    fn read(&self, note: &Path, target: &str) -> Result<Pixels, String> {
        let mut relative = note.parent().ok_or("Missing note folder")?.to_owned();
        if target.contains([':', '\\', '\0']) || target.starts_with('/') {
            return Err("Only project images can be displayed".into());
        }
        for part in Path::new(target).components() {
            match part {
                Component::Normal(name) => relative.push(name),
                Component::CurDir => {}
                Component::ParentDir if relative.pop() => {}
                _ => return Err("Image outside this project".into()),
            }
        }
        let mut path = self.root.clone();
        let mut parts = relative.components().peekable();
        while let Some(part) = parts.next() {
            path.push(part);
            let meta = self
                .link
                .symlink_metadata(&path)
                .map_err(|_| "Image not found")?;
            if parts.peek().is_some() {
                if !meta.is_dir() {
                    return Err("Invalid image folder".into());
                }
            } else if meta.kind != FileKind::File {
                return Err("Not a regular image file".into());
            }
        }
        if path == self.root {
            return Err("Missing image path".into());
        }
        let bytes = self
            .link
            .read_range(&path, 0, LIMIT + 1)
            .map_err(|_| "Could not read image")?;
        if bytes.len() as u64 > LIMIT {
            return Err("Image exceeds 12 MiB".into());
        }
        let limits = ImageLimits::new()
            .with_max_pixels(16_777_216)
            .with_max_alloc(64 * 1024 * 1024);
        let (w, h, rgba) = rune::raster_rgba_contain(&bytes, 1440, 720, limits)
            .map_err(|_| "Unsupported or invalid image")?;
        Ok(Pixels::from_rgba(w, h, rgba))
    }
}

#[derive(Debug)]
pub(super) struct Image {
    id: u64,
    alt: String,
    target: String,
}

impl Image {
    pub(super) fn parse(text: &str) -> Option<Self> {
        let (alt, url) = text
            .strip_prefix("![")?
            .strip_suffix(')')?
            .split_once("](")?;
        let url = url.trim();
        let url = url
            .strip_suffix('"')
            .and_then(|v| v.rsplit_once(" \""))
            .map_or(url, |(path, _)| path.trim_end());
        let target = if let Some(path) = url.strip_prefix('<') {
            path.strip_suffix('>')?
        } else {
            url
        };
        if target.is_empty() || target.contains("](") || target.contains(") ") {
            return None;
        }
        Some(Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            alt: alt.to_owned(),
            target: target.replace("%20", " "),
        })
    }

    pub(super) fn view(&self, model: &Model) -> El {
        let id = self.id;
        let target = self.target.clone();
        let alt = if self.alt.is_empty() {
            "Image"
        } else {
            self.alt.as_str()
        };
        let frame = col()
            .key(format!("note-image-{id}"))
            .w_full()
            .h(220.)
            .radius(8.)
            .fill(color(INSET))
            .center()
            .gap(6.)
            .label(alt)
            .on_visible(move |s: &mut State, on, tx| {
                if let Some(m) = s.home.notes_mut() {
                    if on {
                        m.reader
                            .images
                            .rows
                            .entry(id)
                            .or_insert_with(|| (target.clone(), Load::Idle));
                        tx.wake_after(Duration::ZERO);
                    }
                }
            })
            .on_unmount(move |s: &mut State, _| {
                if let Some(m) = s.home.notes_mut() {
                    m.reader.images.rows.remove(&id);
                }
            });
        match model.reader.images.rows.get(&id).map(|(_, status)| status) {
            Some(Load::Ready(pixels)) => frame.child(
                el().key("note-image-preview")
                    .w_full()
                    .h_full()
                    .pixels_fit(pixels, SurfaceFit::Fit),
            ),
            Some(Load::Failed(reason)) => frame.h(66.).child(
                row()
                    .w_full()
                    .px(14.)
                    .gap(12.)
                    .center_y()
                    .child(
                        col()
                            .grow(1.)
                            .min_w(0.)
                            .gap(2.)
                            .child(caption(alt, 14., SUB).truncate())
                            .child(
                                caption(reason, 12., MUTED)
                                    .key("note-image-error")
                                    .truncate(),
                            ),
                    )
                    .child(
                        crate::ui::tokens::button("Retry image")
                            .key(format!("note-image-retry-{id}"))
                            .px(10.)
                            .child(caption("Retry", 13., SUB))
                            .on_press(move |s: &mut State, tx: &mut Tx| {
                                if let Some((_, status)) = s
                                    .home
                                    .notes_mut()
                                    .and_then(|m| m.reader.images.rows.get_mut(&id))
                                {
                                    *status = Load::Idle;
                                    tx.scroll_center(format!("note-image-{id}"));
                                    tx.wake_after(Duration::ZERO);
                                }
                            }),
                    ),
            ),
            _ => frame.child(caption(alt, 13., MUTED).truncate()),
        }
    }
}

#[derive(Default)]
pub(super) struct Visible {
    rows: HashMap<u64, (String, Load<Pixels>)>,
}

impl std::fmt::Debug for Visible {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Visible")
            .field("count", &self.rows.len())
            .finish()
    }
}

impl Model {
    pub(super) fn with_images(mut self, root: &Path, link: HostLink) -> Self {
        self.files = Some(Project {
            root: root.to_owned(),
            link,
        });
        self
    }
    pub(crate) fn poll_images(&mut self, tx: &mut Tx) -> bool {
        if self.editing || self.reader.images.rows.is_empty() {
            return false;
        }

        let mut changed = false;
        let mut running = 0;
        for (_, state) in self.reader.images.rows.values_mut() {
            changed |= state.poll(tx);
            running += usize::from(matches!(state, Load::Pending(_)));
        }
        if running >= 2
            || !self
                .reader
                .images
                .rows
                .values()
                .any(|(_, s)| matches!(s, Load::Idle))
        {
            return changed;
        }
        let Some(note) = self.selected_path() else {
            return changed;
        };
        for (url, state) in self.reader.images.rows.values_mut() {
            if running >= 2 {
                break;
            }
            if matches!(state, Load::Idle) {
                let Some(files) = self.files.clone() else {
                    *state = Load::Failed("Project unavailable".into());
                    changed = true;
                    continue;
                };
                let path = note.clone();
                let target = url.clone();
                state.start(move || files.read(&path, &target));
                running += 1;
                tx.wake_after(Duration::from_millis(16));
                changed |= matches!(state, Load::Failed(_));
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        features::notes::{load, VAULT_DIR},
        test_support::press,
        WINDOW,
    };
    use krad_domain::{EnvironmentData, EnvironmentName};
    use rune::{Env, Runtime};
    use std::{fs, time::Instant};

    struct Folder(PathBuf);
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn previews_follow_visible_rows_and_report_missing_files(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let root = Folder(
            std::env::temp_dir().join(format!("krad-note-images-{}", krad_domain::new_uuid())),
        );
        let vault = root.0.join(VAULT_DIR);
        fs::create_dir_all(vault.join("guide"))?;
        let png =
            rune::encode_png_rgba8(1, 1, &[50, 100, 150, 255]).map_err(|e| format!("{e:?}"))?;
        fs::write(vault.join("small chart.png"), png)?;
        fs::write(
            vault.join("guide/index.md"),
            format!(
                "# Guide\n![Chart](../small%20chart.png)\n\n{}## End\n![Gone](missing.png)",
                "paragraph\n\n".repeat(500)
            ),
        )?;
        let model = load(&root.0)?;
        let mut state = State::default();
        let mut env = EnvironmentData::empty(EnvironmentName::new("local".into()));
        env.add_group(root.0.clone(), None);
        state.home.set_notes(model, env);
        let mut rt = Runtime::new(state, crate::view, WINDOW, Env::new(true, 1.));
        rt.set_strict_keys(true);
        rt.frame(0.);
        let wait = |rt: &mut Runtime<State>, key: &str| {
            let deadline = Instant::now() + Duration::from_secs(3);
            while rt.find(key).is_none() {
                rt.update(|s, tx| {
                    if let Some(model) = s.home.notes_mut() {
                        model.poll_images(tx);
                    }
                });
                rt.frame(0.016);
                assert!(
                    Instant::now() < deadline,
                    "missing {key}: {:?}",
                    rt.state.home.notes().map(|m| &m.reader.images)
                );
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        wait(&mut rt, "note-image-preview");
        let rows = &rt.state.home.notes().ok_or("no notes")?.reader.images.rows;
        assert_eq!(rows.len(), 1);
        assert!(rows.values().any(|(path, _)| path == "../small chart.png"));
        assert!(rt.find("note-image-error").is_none());
        press(&mut rt, "Outline");
        press(&mut rt, "outline-1003");
        wait(&mut rt, "note-image-error");
        assert_eq!(
            rt.state
                .home
                .notes()
                .ok_or("no notes")?
                .reader
                .images
                .rows
                .len(),
            1
        );
        assert!(rt.find("note-image-preview").is_none());
        let id = *rt
            .state
            .home
            .notes()
            .ok_or("no notes")?
            .reader
            .images
            .rows
            .keys()
            .next()
            .ok_or("missing image")?;
        fs::copy(
            vault.join("small chart.png"),
            vault.join("guide/missing.png"),
        )?;

        rt.settle_all();
        rt.frame(0.016);
        press(&mut rt, &format!("note-image-retry-{id}"));
        assert!(
            !matches!(
                rt.state
                    .home
                    .notes()
                    .and_then(|m| m.reader.images.rows.get(&id)),
                Some((_, Load::Failed(_)))
            ),
            "Retry did not activate"
        );
        wait(&mut rt, "note-image-preview");
        assert!(rt.find("note-image-error").is_none());
        Ok(())
    }

    #[test]
    fn image_references_do_not_leave_the_project() {
        let project = Project {
            root: std::env::temp_dir(),
            link: HostLink::Local,
        };
        for path in [
            "../../other.png",
            "/other.png",
            "https://example.org/a.png",
            "file:///tmp/image.png",
            "data:image/png;base64,abc",
        ] {
            assert!(project.read(Path::new("notes/a.md"), path).is_err());
        }
        assert!(Image::parse("![a](foo.png) ![b](bar.png)").is_none());
        assert!(Image::parse("![a](<a b.png>)").is_some());
        assert_eq!(
            Image::parse(r#"![a](foo.png "Title")"#).map(|p| p.target),
            Some("foo.png".to_owned())
        );
    }
}
