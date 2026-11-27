use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SidToken {
    #[serde(default)]
    pub ssecurity: String,
    #[serde(default)]
    pub service_token: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct XiaomiTokens {
    #[serde(default)]
    pub user_name: String,
    #[serde(default)]
    pub device_id: String,
    #[serde(default)]
    pub user_id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub c_user_id: String,
    #[serde(default)]
    pub pass_token: String,
    #[serde(default)]
    pub sids: std::collections::BTreeMap<String, SidToken>,
}

#[derive(Debug)]
pub struct FileTokenStore {
    path: PathBuf,
}

impl FileTokenStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn load(&self) -> io::Result<Option<XiaomiTokens>> {
        let data = match fs::read(&self.path) {
            Ok(data) => data,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        serde_json::from_slice(&data)
            .map(Some)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
    }

    pub fn save(&self, tokens: Option<&XiaomiTokens>) -> io::Result<()> {
        let Some(tokens) = tokens else {
            return match fs::remove_file(&self.path) {
                Ok(()) => Ok(()),
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
                Err(error) => Err(error),
            };
        };

        let parent = self.path.parent()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(parent)?;
        let data = serde_json::to_vec_pretty(tokens)?;
        for attempt in 0..32u32 {
            let temp = parent.join(format!(
                ".mi-token-{}-{attempt}",
                std::process::id()
            ));
            let result = (|| -> io::Result<()> {
                let mut file = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .mode(0o600)
                    .open(&temp)?;
                file.write_all(&data)?;
                file.sync_all()?;
                drop(file);
                fs::rename(&temp, &self.path)?;
                File::open(parent)?.sync_all()?;
                Ok(())
            })();
            if result.is_ok() {
                return result;
            }
            let _ = fs::remove_file(&temp);
            if !matches!(&result, Err(error) if error.kind() == io::ErrorKind::AlreadyExists) {
                return result;
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "unable to allocate Xiaomi token temporary file",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_legacy_token_json_with_omitted_fields() {
        let tokens: XiaomiTokens = serde_json::from_str(r#"{"sids":{"micoapi":{}}}"#).unwrap();
        assert_eq!(tokens.user_name, "");
        assert_eq!(tokens.device_id, "");
        assert_eq!(tokens.user_id, "");
        assert_eq!(tokens.pass_token, "");
        assert!(tokens.sids.is_empty());
    }

    #[test]
    fn saves_to_a_bare_relative_filename() {
        let name = format!(".xiaonexus-token-relative-{}.json", std::process::id());
        let path = PathBuf::from(&name);
        let _ = fs::remove_file(&path);
        let store = FileTokenStore::new(path.clone());
        let tokens = XiaomiTokens { user_name: "relative".into(), ..Default::default() };
        store.save(Some(&tokens)).unwrap();
        assert_eq!(store.load().unwrap(), Some(tokens));
        store.save(None).unwrap();
        assert!(!path.exists());
    }

    #[test]
    fn token_store_round_trip_and_remove() {
        let root = std::env::temp_dir().join(format!("xiaonexus-token-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let path = root.join(".mi.token");
        let store = FileTokenStore::new(&path);
        let tokens = XiaomiTokens {
            user_name: "account".into(),
            device_id: "DEVICE".into(),
            user_id: "123".into(),
            c_user_id: "cuid".into(),
            pass_token: "secret".into(),
            sids: [("micoapi".into(), SidToken {
                ssecurity: "security".into(),
                service_token: "service".into(),
            })].into_iter().collect(),
        };

        assert_eq!(store.load().unwrap(), None);
        store.save(Some(&tokens)).unwrap();
        assert_eq!(store.load().unwrap(), Some(tokens));
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        store.save(None).unwrap();
        assert_eq!(store.load().unwrap(), None);
        let _ = fs::remove_dir_all(root);
    }
}
