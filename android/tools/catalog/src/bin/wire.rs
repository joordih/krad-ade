use std::error::Error;

use krad_protocol::Message;
use serde_json::Value;

fn main() -> Result<(), Box<dyn Error>> {
    let messages: Vec<Value> = serde_json::from_reader(std::io::stdin())?;
    let mut written = Vec::with_capacity(messages.len());
    for (index, message) in messages.into_iter().enumerate() {
        let read: Message =
            serde_json::from_value(message).map_err(|error| format!("message {index}: {error}"))?;
        written.push(serde_json::to_value(read)?);
    }
    serde_json::to_writer_pretty(std::io::stdout(), &written)?;
    Ok(())
}
