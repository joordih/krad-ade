use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use krad_extensions::api::view::{Element, ImageSource, Node};
use krad_extensions::api::NodeKey;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

#[derive(Default)]
pub(super) struct Pictures(HashMap<NodeKey, Option<Arc<[u8]>>>);

fn decoded(encoded: &str) -> Option<Arc<[u8]>> {
    let bytes = STANDARD.decode(encoded).ok()?;
    bytes.starts_with(PNG_SIGNATURE).then(|| bytes.into())
}

fn sources<'a>(node: &'a Node, found: &mut Vec<(&'a NodeKey, &'a str)>) {
    if let Element::Image {
        source: ImageSource::Png(encoded),
        ..
    } = &node.element
    {
        found.push((&node.key, encoded));
    }
    for child in node.children() {
        sources(child, found);
    }
}

impl Pictures {
    pub(super) fn keep<'a>(
        &mut self,
        nodes: impl Iterator<Item = &'a Node>,
        received: &HashSet<NodeKey>,
    ) {
        let mut found = Vec::new();
        for node in nodes {
            sources(node, &mut found);
        }
        let mut known = std::mem::take(&mut self.0);
        for (key, encoded) in found {
            let bytes = known
                .remove(key)
                .filter(|_| !received.contains(key))
                .unwrap_or_else(|| decoded(encoded));
            self.0.insert(key.clone(), bytes);
        }
    }

    pub(super) fn get(&self, key: &NodeKey) -> Option<&Arc<[u8]>> {
        self.0.get(key)?.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn cover(bytes: &[u8]) -> Result<Node, serde_json::Error> {
        let source = json!({"png": STANDARD.encode(bytes)});
        serde_json::from_value(json!({"key": "cover", "type": "image", "source": source}))
    }

    #[test]
    fn a_picture_is_read_again_only_when_the_program_sends_it_again() -> TestResult {
        let first = [PNG_SIGNATURE, b"first"].concat();
        let second = [PNG_SIGNATURE, b"second"].concat();
        let key: NodeKey = "cover".parse()?;
        let mut pictures = Pictures::default();
        pictures.keep(std::iter::once(&cover(&first)?), &HashSet::new());
        let kept = Arc::clone(pictures.get(&key).ok_or("no picture")?);
        assert_eq!(*kept, *first);
        pictures.keep(std::iter::once(&cover(&first)?), &HashSet::new());
        assert!(Arc::ptr_eq(&kept, pictures.get(&key).ok_or("no picture")?));
        pictures.keep(
            std::iter::once(&cover(&second)?),
            &HashSet::from([key.clone()]),
        );
        assert_eq!(**pictures.get(&key).ok_or("no picture")?, *second);
        Ok(())
    }

    #[test]
    fn bytes_that_are_not_a_png_are_never_drawn() -> TestResult {
        let mut pictures = Pictures::default();
        pictures.keep(std::iter::once(&cover(b"<svg/>")?), &HashSet::new());
        assert!(pictures.get(&"cover".parse()?).is_none());
        assert!(decoded("not base64!").is_none());
        Ok(())
    }
}
