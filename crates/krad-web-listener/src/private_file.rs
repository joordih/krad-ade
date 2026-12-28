use krad_host::private_file_options;
use std::fs;
use std::io::{self, Write as _};
use std::path::Path;

const UNNAMED: &str = "private";

pub(crate) fn write_private(path: &Path, contents: &[u8]) -> io::Result<()> {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(UNNAMED);
    let temp = path.with_file_name(format!(".{name}.tmp.{}", std::process::id()));
    let written = (|| {
        let mut file = private_file_options()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&temp)?;
        file.write_all(contents)?;
        file.sync_all()
    })();
    if let Err(error) = written {
        drop(fs::remove_file(&temp));
        return Err(error);
    }
    if let Err(error) = fs::rename(&temp, path) {
        drop(fs::remove_file(&temp));
        return Err(error);
    }
    Ok(())
}
