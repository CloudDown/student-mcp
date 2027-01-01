use russh::keys::ssh_key::{private::Ed25519Keypair, PrivateKey};
use sha2::{Digest, Sha256};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub(super) struct Identity {
    pub key: PrivateKey,
    pub origin: String,
    pub host_file: PathBuf,
    pub relay_host: String,
}

impl Identity {
    pub fn load(config_path: &Path, relay_host: &str, relay_domain: &str) -> Result<Self, String> {
        let host = normalize_relay_name(relay_host, "host")?;
        let domain = normalize_relay_name(relay_domain, "domain")?;
        let dir = config_path.parent().unwrap_or_else(|| Path::new("."));
        // Historical filename kept so upgrades keep the same key and get the same
        // stable identifier under the configured relay domain.
        let path = dir.join("srvus-key");
        let seed = read_or_create(&path, || {
            let mut seed = vec![0; 32];
            getrandom::getrandom(&mut seed).map_err(|_| io::Error::other("OS randomness unavailable"))?;
            Ok(seed)
        }).map_err(|_| "Cannot read or save the public-link identity. Check your app configuration folder permissions; existing keys were not replaced.".to_string())?;
        let seed: [u8; 32] = seed.try_into().map_err(|_| "The saved public-link identity is invalid. It was not replaced; restore it from your backup to keep the same link.".to_string())?;
        let key = PrivateKey::from(Ed25519Keypair::from_seed(&seed));
        // srv.us-compatible endpointURLs: SHA256(SSH public key wire bytes || NUL || "1").
        // Derive locally instead of trusting an arbitrary URL in server output.
        let mut hash = Sha256::new();
        hash.update(
            key.public_key()
                .to_bytes()
                .map_err(|_| "Cannot encode the public-link identity.".to_string())?,
        );
        hash.update(b"\0");
        hash.update(b"1");
        let digest = hash.finalize();
        let name = data_encoding::BASE32_NOPAD
            .encode(&digest[..16])
            .to_ascii_lowercase();
        let host_file_name = format!("relay-host-{}", host.replace(['.', '_'], "-"));
        Ok(Self {
            key,
            origin: format!("https://{name}.{domain}"),
            host_file: dir.join(host_file_name),
            relay_host: host,
        })
    }
}

fn normalize_relay_name(raw: &str, label: &str) -> Result<String, String> {
    let value = raw.trim().trim_end_matches('.').to_ascii_lowercase();
    let valid = !value.is_empty()
        && value.len() <= 253
        && value.split('.').all(|part| {
            !part.is_empty()
                && part.len() <= 63
                && !part.starts_with('-')
                && !part.ends_with('-')
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        });
    if !valid {
        return Err(format!("The public relay {label} is invalid."));
    }
    Ok(value)
}

pub(super) fn verify_host(path: &Path, offered: &[u8]) -> Result<(), String> {
    // Trust on first use, then refuse changes. Never overwrite an existing pin.
    let saved = read_or_create(path, || Ok(offered.to_vec()))
        .map_err(|_| "Cannot read or save the relay server identity. Check your configuration folder permissions.".to_string())?;
    if saved != offered {
        return Err("The public relay server identity changed. Public access was stopped for safety. Do not remove the saved host key without verifying the change with the relay operator.".into());
    }
    Ok(())
}

fn read_or_create(
    path: &Path,
    generate: impl FnOnce() -> io::Result<Vec<u8>>,
) -> io::Result<Vec<u8>> {
    match fs::symlink_metadata(path) {
        Ok(_) => read_existing(path),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
                fs::create_dir_all(parent)?;
            }
            let bytes = generate()?;
            let mut options = OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            match options.open(path) {
                Ok(mut file) => {
                    file.write_all(&bytes)?;
                    file.sync_all()?;
                    Ok(bytes)
                }
                // Another instance won creation. Never overwrite its identity.
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => read_existing(path),
                Err(error) => Err(error),
            }
        }
        Err(error) => Err(error),
    }
}

fn read_existing(path: &Path) -> io::Result<Vec<u8>> {
    if !fs::symlink_metadata(path)?.is_file() {
        return Err(io::Error::other("Identity must be a regular file"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    }
    fs::read(path)
}
