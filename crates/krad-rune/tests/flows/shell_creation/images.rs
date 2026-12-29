use super::*;
use crate::test_support::{focused, key, press};
use krad_domain::Mention;
use krad_protocol::Scope;
use rune::{ClipboardContent, ClipboardImage, Key};
use std::{fs, path::Path};

struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn wait(rt: &mut Runtime<State>, key: &str) {
    let started = Instant::now();
    while rt.find(key).is_none() {
        assert!(started.elapsed() < DEADLINE, "missing {key}");
        rt.update(|s, tx| {
            s.home.poll(tx);
        });
        rt.frame(0.016);
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn look_at(rt: &mut Runtime<State>, tile: &str, heading: &str) {
    press(rt, tile);
    assert!(rt.find("image-viewer").is_some());
    assert!(rt.a11y_json().contains(heading));
    key(rt, Key::Escape);
    assert!(rt.find("image-viewer").is_none());
    assert_eq!(focused(rt).as_deref(), Some(tile));
}

#[test]
fn home_sends_paste_and_drop_as_one_image_only_message() -> Result<(), Box<dyn std::error::Error>> {
    let root = Temp(std::env::temp_dir().join(krad_domain::new_uuid()));
    fs::create_dir(&root.0)?;
    let mut env = EnvironmentData::empty(EnvironmentName::new(WORKSPACE.into()));
    env.add_group(root.0.clone(), None);
    let mut runtime = krad_runtime::RuntimeSetup::default();
    runtime.environments.state.environments.push(env.clone());
    runtime.chat_images = Some(krad_store::ChatImages::attachments_only(root.0.clone()));
    let program = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../krad-runtime/tests/fixtures/fake-harness/claude-bullets")
        .canonicalize()?;
    runtime.settings.settings.harness_commands.insert(
        AgentPreset::ClaudeCode,
        program.to_string_lossy().into_owned(),
    );
    let client = krad_client::InProcess::new(krad_runtime::Runtime::start(runtime)?);
    let mut state = State {
        gallery: Some(rune::Provided::new(crate::ui::thumbnail::Gallery::new(
            std::sync::Arc::new(|| {}),
        ))),
        ..State::default()
    };
    state.home.bridge = Bridge::for_client(client.clone())?;
    state.home.profile = Load::Ready(Profile {
        environments: vec![env.into()],
        ..Profile::default()
    });
    let mut rt = Runtime::new(
        state,
        crate::view,
        (1440., 900.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.update(|s, tx| s.home.new_chat(tx));
    rt.frame(0.);
    wait(&mut rt, "new-chat-attach");
    rt.update(|s, _| s.home.start_chat.harness = AgentPreset::ClaudeCode);
    press(&mut rt, "new-chat-draft");
    let picture = ClipboardImage::from_rgba(1, 1, &[42, 0, 0, 255]).ok_or("png")?;
    let png = picture.png().to_vec();
    rt.paste_content(ClipboardContent::new("").with_image(picture));
    rt.frame(0.);
    let file = root.0.join("other.png");
    let other = ClipboardImage::from_rgba(1, 1, &[0, 42, 0, 255]).ok_or("other png")?;
    fs::write(&file, other.png())?;
    rt.drop_files(vec![file], rt.find("new-chat-composer"));
    rt.frame(0.);
    assert!(rt.find("new-image-1").is_some());
    assert!(!root.0.join("chat-images").exists());
    look_at(&mut rt, "new-image-0", "image.png (1/2)");
    look_at(&mut rt, "new-image-1", "other.png (2/2)");
    press(&mut rt, "Send");
    wait(&mut rt, "prompt-images-0");
    let snapshot = client
        .handle()
        .snapshot(Scope::Runtime)
        .wait_timeout(DEADLINE)?;
    let chat = snapshot.chats.first().ok_or("missing chat")?;
    let message = chat.tail.messages.first().ok_or("missing message")?;
    let [Mention::Image(first), Mention::Image(second)] = message.mentions.as_slice() else {
        return Err("wrong attachments".into());
    };
    assert_eq!(fs::read(&first.path)?, png);
    assert_eq!(fs::read(&second.path)?, other.png());
    assert_eq!(message.text, "[Image #1: image.png] [Image #2: other.png]");
    assert!(rt.find("prompt-image-0-1").is_some());
    assert!(rt.a11y_json().contains("image.png other.png"));
    look_at(&mut rt, "prompt-image-0-1", "other.png (2/2)");
    assert!(rt.find("chat-image-0").is_none());
    Ok(())
}
