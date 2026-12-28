use super::*;
use std::path::PathBuf;

type TestResult = Result<(), Box<dyn std::error::Error>>;

struct Root(PathBuf);

impl Drop for Root {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn root(name: &str) -> Root {
    Root(std::env::temp_dir().join(format!("krad-pairings-{name}-{}", std::process::id())))
}

fn laptop() -> Result<DeviceName, Box<dyn std::error::Error>> {
    Ok("laptop".parse()?)
}

#[test]
fn a_pairing_keeps_only_the_token_s_hash() -> TestResult {
    let root = root("hash");
    let install: InstallId = "0123456789abcdef".parse()?;
    let token = pair(&root.0, &install, laptop()?, PairingPermissions::all())?;
    let file = pairing_file(&root.0, &install);
    assert!(!fs::read_to_string(&file)?.contains(token.expose()));
    let pairing = Pairing {
        install: install.clone(),
        token,
    };
    assert_eq!(
        authorize(&root.0, &pairing),
        Some(PairingPermissions::all())
    );
    let renewed = pair(&root.0, &install, laptop()?, PairingPermissions::all())?;
    assert_eq!(authorize(&root.0, &pairing), None);
    let renewed = Pairing {
        install: install.clone(),
        token: renewed,
    };
    assert!(authorize(&root.0, &renewed).is_some());
    let devices = paired_devices(&root.0);
    assert_eq!(devices.len(), 1);
    assert!(devices[0].last_used.is_some());
    assert!(unpair(&root.0, &install)?);
    assert_eq!(authorize(&root.0, &renewed), None);
    assert!(!unpair(&root.0, &install)?);
    Ok(())
}

#[test]
fn a_failed_random_source_pairs_nothing_and_keeps_the_pairing_there_was() -> TestResult {
    let root = root("no-random");
    let install: InstallId = "0123456789abcdef".parse()?;
    let all = PairingPermissions::all;
    let broken = || Err(io::ErrorKind::PermissionDenied.into());
    let refused = pair_with(&root.0, &install, laptop()?, all(), broken);
    assert_eq!(
        refused.err().map(|error| error.kind()),
        Some(io::ErrorKind::PermissionDenied)
    );
    assert_eq!(
        paired_devices(&root.0),
        [] as [krad_domain::PairedDevice; 0]
    );
    let token = pair(&root.0, &install, laptop()?, all())?;
    assert!(pair_with(&root.0, &install, laptop()?, all(), broken).is_err());
    let kept = Pairing { install, token };
    assert_eq!(authorize(&root.0, &kept), Some(all()));
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_pairing_is_kept_in_a_private_file_and_folder() -> TestResult {
    use std::os::unix::fs::PermissionsExt;

    let root = root("private");
    let install: InstallId = "0123456789abcdef".parse()?;
    pair(&root.0, &install, laptop()?, PairingPermissions::all())?;
    for (path, expected) in [
        (pairing_file(&root.0, &install), 0o600),
        (clients_dir(&root.0), 0o700),
    ] {
        assert_eq!(fs::metadata(path)?.permissions().mode() & 0o777, expected);
    }
    Ok(())
}

#[test]
fn concurrent_authorize_never_resurrects_a_revoked_pairing() -> TestResult {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::thread;

    let root = root("lock-race");
    let install: InstallId = "fedcba9876543210".parse()?;
    for iteration in 0..40 {
        let token = pair(&root.0, &install, laptop()?, PairingPermissions::all())?;
        let pairing = Pairing {
            install: install.clone(),
            token,
        };
        let done = Arc::new(AtomicBool::new(false));
        let workers: Vec<_> = (0..4)
            .map(|_| {
                let dir = root.0.clone();
                let pairing = pairing.clone();
                let done = Arc::clone(&done);
                thread::spawn(move || {
                    while !done.load(Ordering::Acquire) {
                        let _ = authorize(&dir, &pairing);
                    }
                })
            })
            .collect();
        thread::yield_now();
        assert!(unpair(&root.0, &install)?, "iteration {iteration}");
        done.store(true, Ordering::Release);
        for worker in workers {
            worker.join().map_err(|_| "worker panicked")?;
        }
        assert_eq!(
            authorize(&root.0, &pairing),
            None,
            "revoked pairing resurrected on iteration {iteration}"
        );
    }
    Ok(())
}
