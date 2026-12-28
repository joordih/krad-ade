use krad_domain::{
    Toolchain, ToolchainChoices, ToolchainScope, ToolchainSelection, ViewPreferences,
    LAYOUT_SCHEMA_VERSION,
};
use krad_extensions::{
    project_folder_for,
    toolchain_manifest::{LocatorSpec, VersionSource},
    DiscoveryRequest, LanguageTools, ToolchainFamilyManifest,
};
use krad_host::HostLink;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

const WHICH: &str = "which";

pub(crate) fn scope(
    link: &HostLink,
    family: &ToolchainFamilyManifest,
    root: &Path,
    file: &Path,
) -> Result<ToolchainScope, String> {
    let project_folder =
        project_folder_for(link, family, root, &root.join(file)).map_err(|e| e.to_string())?;
    Ok(ToolchainScope {
        group_root: root.to_owned(),
        host: link.host(),
        project_folder,
        family: family.id.clone(),
    })
}

pub(crate) fn preferences(dir: &Path) -> Result<(serde_json::Value, ToolchainChoices), String> {
    let path = krad_store::LayoutFile::View.path_in(dir);
    let value = match std::fs::read(path) {
        Ok(bytes) => {
            serde_json::from_slice(&bytes).map_err(|e| format!("Cannot read view.json: {e}"))?
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            serde_json::json!({"version":LAYOUT_SCHEMA_VERSION})
        }
        Err(e) => return Err(e.to_string()),
    };
    let view: ViewPreferences =
        serde_json::from_value(value.clone()).map_err(|e| format!("Cannot read view.json: {e}"))?;
    if view.version > LAYOUT_SCHEMA_VERSION || !value.is_object() {
        return Err("Unsupported view.json".into());
    }
    Ok((value, view.toolchains))
}

pub(crate) fn write_preferences(dir: &Path, value: &serde_json::Value) -> Result<(), String> {
    let (errors, reported) = std::sync::mpsc::channel();
    let writer = krad_store::LayoutWriter::spawn_reporting(
        krad_store::LayoutFile::View.path_in(dir),
        move |error| {
            let _ = errors.send(error);
        },
    )
    .ok_or("Could not start the view writer")?;
    writer.persist(value);
    drop(writer);
    reported.try_recv().map_or(Ok(()), |error| {
        Err(format!("Cannot save view.json: {error}"))
    })
}

pub(crate) struct Options {
    pub(crate) scope: ToolchainScope,
    pub(crate) name: String,
    pub(crate) selection: ToolchainSelection,
    pub(crate) candidates: Vec<Toolchain>,
    pub(crate) entered: Option<Toolchain>,
}

#[derive(Clone)]
pub(crate) struct Search {
    pub(crate) tools: Arc<LanguageTools>,
    pub(crate) config: PathBuf,
    pub(crate) timeout: Duration,
    pub(crate) link: HostLink,
}

impl Search {
    pub(crate) fn for_file(
        &self,
        root: &Path,
        file: &Path,
        entered: Option<&Path>,
    ) -> Result<Options, String> {
        let family = self
            .tools
            .catalog()
            .for_path(file)
            .and_then(|language| self.tools.toolchain_families(language).into_iter().next())
            .ok_or("No toolchain is registered for this file type.")?;
        let scope = scope(&self.link, family, root, file)?;
        self.options(scope, entered)
    }
    pub(crate) fn options(
        &self,
        scope: ToolchainScope,
        entered: Option<&Path>,
    ) -> Result<Options, String> {
        let family = self
            .tools
            .toolchain_family(&scope.family)
            .ok_or("Toolchain unavailable")?;
        let home = match &self.link {
            HostLink::Local => std::env::home_dir(),
            HostLink::Remote(host) => host.home().map(Path::to_owned),
        };
        let request = DiscoveryRequest {
            link: &self.link,
            group_root: &scope.group_root,
            project_folder: &scope.project_folder,
            home: home.as_deref(),
            host_cli: None,
            timeout: self.timeout,
        };
        let family = &passive_family(family.clone(), &self.link);
        let shared: Vec<_> = self
            .tools
            .shared_locators()
            .iter()
            .filter_map(|s| match s {
                krad_extensions::SharedLocatorManifest::Glob(g) => {
                    let mut g = g.clone();
                    passive(&mut g.version);
                    Some(krad_extensions::SharedLocatorManifest::Glob(g))
                }
                krad_extensions::SharedLocatorManifest::Command(_) => None,
            })
            .collect();
        let selection = preferences(&self.config)?.1.selection(&scope);
        let mut candidates = krad_extensions::discover(family, &shared, &request).candidates;
        if let ToolchainSelection::Chosen(t) = &selection {
            if !candidates.iter().any(|c| c.is_same(t))
                && t.path().is_some_and(|path| self.link.exists(path))
            {
                candidates.push(t.as_ref().clone());
            }
        }
        let entered = entered
            .map(|path| {
                krad_extensions::entered_toolchain(family, &shared, &request, path)
                    .ok_or("No matching toolchain at this path.")
            })
            .transpose()?;
        Ok(Options {
            scope,
            name: family.name.clone(),
            selection,
            candidates,
            entered,
        })
    }
}

impl super::Model {
    pub(crate) fn toolchain_search(&self) -> Option<Search> {
        self.language.toolchain_search()
    }
    pub(crate) fn restart_language(&mut self, scope: &ToolchainScope) {
        self.language.restart_scope(scope);
        self.problems = self.language.problems();
    }
}

fn passive(version: &mut Option<VersionSource>) {
    if matches!(version, Some(VersionSource::Command { .. })) {
        *version = None;
    }
}

fn passive_family(mut family: ToolchainFamilyManifest, link: &HostLink) -> ToolchainFamilyManifest {
    family.locators.retain_mut(|locator| {
        match locator {
            LocatorSpec::Glob(g) => passive(&mut g.version),
            LocatorSpec::Env(e) => passive(&mut e.version),
            LocatorSpec::Command(c) if c.program == WHICH && (cfg!(unix) || !link.is_local()) => {
                if link.is_local() {
                    c.program = "/usr/bin/which".into();
                }
                passive(&mut c.version);
            }
            LocatorSpec::Command(_) | LocatorSpec::Pet { .. } => return false,
            LocatorSpec::Shared(_) | LocatorSpec::Bundled(_) => {}
        }
        true
    });
    family
}
