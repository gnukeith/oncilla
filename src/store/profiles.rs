//! Optional identity exchange using a user-controlled synced directory.
//! Only this allowlisted representation crosses the device boundary.
use super::*;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use std::{io::Read, path::Path};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Identity {
    name: String,
    avatar: u32,
    png: Option<String>,
}

fn directory() -> Option<PathBuf> {
    env::var_os("ONCILLA_PROFILE_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}
fn valid_key(key: &str) -> bool {
    key.len() == 32 && key.bytes().all(|b| b.is_ascii_hexdigit())
}

impl Store {
    pub fn load_profiles(&self) -> Result<()> {
        if let Some(folder) = directory() {
            self.import(&folder)?;
        }
        Ok(())
    }
    pub fn publish(&self, id: i64) -> Result<()> {
        if let Some(folder) = directory() {
            self.export(&folder, id)?;
        }
        Ok(())
    }
    fn export(&self, folder: &Path, id: i64) -> Result<()> {
        let (key, profile) = self.0.query_row(
            "SELECT identity,name,avatar,photo FROM bots WHERE id=?",
            [id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    Identity {
                        name: r.get(1)?,
                        avatar: r.get(2)?,
                        png: r
                            .get::<_, Option<Vec<u8>>>(3)?
                            .map(|bytes| STANDARD.encode(bytes)),
                    },
                ))
            },
        )?;
        ensure!(valid_key(&key), "Invalid identity");
        let mut file = tempfile::NamedTempFile::new_in(folder)?;
        serde_json::to_writer(&mut file, &profile)?;
        file.persist(folder.join(format!("{key}.oncilla")))?;
        Ok(())
    }
    fn import(&self, folder: &Path) -> Result<()> {
        use rustix::fs::{Mode, OFlags, open};
        let tx = self.0.unchecked_transaction()?;
        for file in fs::read_dir(folder)? {
            let file = file?;
            let filename = file.file_name();
            let Some(key) = filename
                .to_str()
                .and_then(|s| s.strip_suffix(".oncilla"))
                .filter(|s| valid_key(s))
            else {
                continue;
            };
            if !file.file_type()?.is_file() {
                continue;
            }
            let f = fs::File::from(open(
                file.path(),
                OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK | OFlags::NOFOLLOW,
                Mode::empty(),
            )?);
            ensure!(f.metadata()?.len() <= 192 * 1024, "Oversized profile");
            let profile: Identity = serde_json::from_reader(f.take(192 * 1024))?;
            validate_name(&profile.name)?;
            ensure!(profile.avatar < 5, "Invalid avatar");
            let photo = profile
                .png
                .map(|png| crate::photo::thumbnail(&STANDARD.decode(png)?))
                .transpose()?;
            tx.execute("INSERT INTO bots(identity,name,avatar,photo,endpoint) VALUES(?,?,?,?,?)
         ON CONFLICT(identity) DO UPDATE SET name=excluded.name,avatar=excluded.avatar,photo=excluded.photo",
         params![key,profile.name,profile.avatar,photo.as_ref().map(|p|p.bytes.as_slice()),providers::default_url(false)])?;
        }
        tx.commit()?;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_share_identity() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let a = Store::init(Connection::open_in_memory()?)?;
        let b = Store::init(Connection::open_in_memory()?)?;
        let mut profile = a.bots()?.remove(0);
        let system = profile.system();
        profile.name = "Atlas".into();
        profile.prompt = "private".into();
        profile.rules = "notes".into();
        profile.search = true;
        profile.hosted = true;
        a.save(&profile)?;
        a.export(folder.path(), 1)?;
        profile.id = 0;
        profile.name = "Scout".into();
        let id = a.save(&profile)?;
        a.export(folder.path(), id)?;
        b.import(folder.path())?;
        b.import(folder.path())?;
        let bots = b.bots()?;
        assert_eq!(bots.len(), 4);
        assert_eq!(bots[0].name, "Atlas");
        assert_eq!(bots[0].system(), system);
        assert_eq!(bots[3].name, "Scout");
        assert!(
            bots.iter()
                .all(|b| !b.search && !b.hosted && b.prompt.is_empty() && b.rules != "notes")
        );
        Ok(())
    }
}
