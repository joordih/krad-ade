use super::*;
use crate::{
    features::palette::TestProject, features::settings as live_settings, runtime::bridge::Bridge,
    shell::commands,
};
use krad_domain::Settings;
use std::time::{Duration, Instant};

fn settle(rt: &mut Runtime<State>) {
    let start = Instant::now();
    loop {
        rt.update(|s, tx| {
            s.home.poll(tx);
        });
        rt.frame(0.01);
        if rt.state.home.can_toggle_minimap() {
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn palette_minimap_updates_the_editor_and_the_saved_preference(
) -> Result<(), Box<dyn std::error::Error>> {
    let dir = TestProject::new("editor-minimap", &["project/example.txt"])?;
    let conn = crate::runtime::connection::connect_in(&dir.0)?.ok_or("busy")?;
    let mut rt = scene(1440.);
    let Load::Ready(profile) = &mut rt.state.home.profile else {
        return Err("missing profile".into());
    };
    let group = &mut profile.environments[0].groups[0];
    group.root = dir.0.join("project").canonicalize()?;
    group.sessions.clear();
    rt.state.home.bridge = Bridge::for_client(conn.client.clone())?;
    rt.state.home.settings = Load::Ready(live_settings::Model::from_settings(Settings::default()));
    rt.state.home.navigate(Page::Editor);
    settle(&mut rt);
    let initial = rt.state.home.editor.minimap;
    let file = krad_store::settings_file_in(&dir.0);
    assert!(!file.exists());
    for expected in [initial.toggled(), initial] {
        rt.update(commands::open_palette);
        rt.frame(0.);
        for key in [Key::Text("Toggle minimap".into()), Key::Enter] {
            rt.key(KeyEvent {
                key,
                mods: Mods::default(),
            });
            rt.frame(0.01);
        }
        assert!(!rt.state.palette.open);
        settle(&mut rt);
        assert_eq!(rt.state.home.editor.minimap, expected);
        let saved: Settings = serde_json::from_slice(&std::fs::read(&file)?)?;
        assert_eq!(saved.editor.minimap, expected);
    }
    Ok(())
}
