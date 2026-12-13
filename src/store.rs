mod profiles;
use crate::{Provider, providers};
use anyhow::{Result, ensure};
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use std::{
    env, fs,
    os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt},
    path::PathBuf,
};

#[derive(Clone, Debug)]
pub struct Bot {
    pub id: i64,
    pub name: String,
    pub model: String,
    pub avatar: u32,
    pub photo: Option<crate::photo::Photo>,
    pub rules: String,
    pub prompt: String,
    pub hosted: bool,
    pub search: bool,
    pub endpoint: String,
    pub provider: Provider,
    pub search_url: String,
    pub model_key: Option<String>,
    pub search_key: Option<String>,
}
#[derive(Debug, Clone)]
pub struct Entry {
    pub id: i64,
    pub kind: String,
    pub body: gpui_kit::SharedString,
    pub cards: Vec<crate::widgets::Card>,
    pub preview: Option<crate::photo::Photo>,
    pub stamp: gpui_kit::SharedString,
}
pub struct Store(Connection, Option<fs::File>);
pub fn now() -> i64 {
    time::OffsetDateTime::now_utc().unix_timestamp()
}
fn validate_name(name: &str) -> Result<()> {
    ensure!(
        !name.trim().is_empty()
            && name.chars().count() <= 32
            && !name
                .chars()
                .any(|c| c.is_control()
                    || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')),
        "Choose a visible name of 1–32 characters."
    );
    Ok(())
}
impl Store {
    pub fn open() -> Result<Self> {
        let dir = env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
            .ok_or_else(|| anyhow::anyhow!("Missing home directory"))?
            .join("oncilla");
        Self::open_in(dir)
    }
    fn open_in(dir: PathBuf) -> Result<Self> {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&dir)?;
        let meta = dir.symlink_metadata()?;
        ensure!(
            meta.is_dir()
                && meta.uid() == rustix::process::geteuid().as_raw()
                && meta.permissions().mode() & 0o077 == 0,
            "Oncilla needs a private data directory (mode 0700)"
        );
        let path = dir.join("workspace.db");
        use rustix::fs::{Mode, OFlags, open};
        let fd = fs::File::from(open(
            &path,
            OFlags::CREATE | OFlags::RDWR | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK,
            Mode::RUSR | Mode::WUSR,
        )?);
        let meta = fd.metadata()?;
        ensure!(
            meta.is_file()
                && meta.nlink() == 1
                && meta.uid() == rustix::process::geteuid().as_raw(),
            "Unsafe workspace file"
        );
        fd.set_permissions(fs::Permissions::from_mode(0o600))?;
        // Hold the lock until SQLite closes. Permissions, pending turns and deletion
        // checks assume one live instance owns this workspace.
        fd.try_lock().map_err(|e| {
            anyhow::anyhow!("Cannot lock workspace. Close any other Oncilla window using it. {e}")
        })?;
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW;
        let mut store = Self::init(Connection::open_with_flags(path, flags)?)?;
        store.1 = Some(fd);
        Ok(store)
    }
    pub(super) fn init(db: Connection) -> Result<Self> {
        db.busy_timeout(std::time::Duration::from_millis(100))?;
        db.execute_batch("PRAGMA secure_delete=ON; PRAGMA foreign_keys=ON;
 BEGIN IMMEDIATE;
 CREATE TABLE IF NOT EXISTS bots(id INTEGER PRIMARY KEY, name TEXT NOT NULL, model TEXT NOT NULL DEFAULT 'qwen3:8b', avatar INTEGER NOT NULL, rules TEXT NOT NULL DEFAULT '', hosted INTEGER NOT NULL DEFAULT 0, search INTEGER NOT NULL DEFAULT 0);
 INSERT OR IGNORE INTO bots(id,name,avatar,rules) VALUES(1,'Oncilla',0,''),(2,'Researcher',1,'Distinguish evidence from inference. Cite only sources you have seen.'),(3,'Writer',2,'Write clear prose in the user’s voice.');
 CREATE TABLE IF NOT EXISTS entries(id INTEGER PRIMARY KEY AUTOINCREMENT, bot INTEGER NOT NULL REFERENCES bots(id), chat INTEGER, kind TEXT NOT NULL, body TEXT NOT NULL, at INTEGER NOT NULL DEFAULT(unixepoch()), due INTEGER);
 CREATE TABLE IF NOT EXISTS cards(entry INTEGER NOT NULL REFERENCES entries(id) ON DELETE CASCADE, title TEXT NOT NULL,url TEXT NOT NULL, image BLOB);
 CREATE INDEX IF NOT EXISTS on_entry ON cards(entry);
 CREATE TABLE IF NOT EXISTS attachments(entry INTEGER PRIMARY KEY REFERENCES entries(id) ON DELETE CASCADE, preview BLOB NOT NULL);
 CREATE INDEX IF NOT EXISTS timeline ON entries(bot,chat,id);
 CREATE INDEX IF NOT EXISTS by_kind ON entries(bot,kind,id);
 CREATE INDEX IF NOT EXISTS due_tasks ON entries(due) WHERE due IS NOT NULL;
 CREATE TABLE IF NOT EXISTS prefs(name TEXT PRIMARY KEY, value INTEGER NOT NULL);
 ")?;
        for (field, definition) in [
            ("search", "INTEGER NOT NULL DEFAULT 0"),
            ("photo", "BLOB"),
            ("endpoint", "TEXT NOT NULL DEFAULT ''"),
            ("provider", "INTEGER NOT NULL DEFAULT 0"),
            ("model_key", "TEXT"),
            ("search_key", "TEXT"),
            ("search_url", "TEXT NOT NULL DEFAULT ''"),
            ("identity", "TEXT"),
            ("prompt", "TEXT NOT NULL DEFAULT ''"),
        ] {
            if !db
                .prepare("SELECT * FROM bots")?
                .column_names()
                .any(|name| name == field)
            {
                db.execute_batch(&format!("ALTER TABLE bots ADD COLUMN {field} {definition}"))?;
            }
        }
        for (field, definition) in [
            ("peer", "INTEGER REFERENCES bots(id)"),
            ("endpoint", "TEXT"),
            ("provider", "INTEGER"),
            ("search_url", "TEXT"),
            ("was_hosted", "INTEGER CHECK(was_hosted IN (0,1))"),
            ("had_search", "INTEGER CHECK(had_search IN (0,1))"),
        ] {
            if !db
                .prepare("SELECT * FROM entries")?
                .column_names()
                .any(|name| name == field)
            {
                db.execute_batch(&format!(
                    "ALTER TABLE entries ADD COLUMN {field} {definition}"
                ))?;
            }
        }
        db.execute_batch(
            "UPDATE bots SET identity=CASE WHEN id<=3 THEN printf('%032x',id) ELSE lower(hex(randomblob(16))) END WHERE identity IS NULL;
         CREATE UNIQUE INDEX IF NOT EXISTS identities ON bots(identity);
         CREATE INDEX IF NOT EXISTS first_messages ON entries(bot,id) WHERE chat=id;
         CREATE INDEX IF NOT EXISTS scheduled ON entries(bot,due) WHERE due IS NOT NULL;
         CREATE INDEX IF NOT EXISTS expiry ON entries(bot,at);
         CREATE INDEX IF NOT EXISTS inbox ON entries(peer,id) WHERE peer IS NOT NULL;
         COMMIT;",
        )?;
        for hosted in [false, true] {
            db.execute(
                "UPDATE bots SET endpoint=? WHERE hosted=? AND endpoint=''",
                params![providers::default_url(hosted), hosted],
            )?;
        }
        Ok(Self(db, None))
    }
    pub fn pref(&self, key: &str) -> Result<Option<u32>> {
        Ok(self
            .0
            .query_row("SELECT value FROM prefs WHERE name=?", [key], |r| r.get(0))
            .optional()?)
    }
    pub fn set_pref(&self, key: &str, value: u32) -> Result<()> {
        self.0.execute(
            "INSERT OR REPLACE INTO prefs VALUES(?,?)",
            params![key, value],
        )?;
        Ok(())
    }
    pub fn bots(&self) -> Result<Vec<Bot>> {
        Ok(self
            .0
            .prepare(
                "SELECT id,name,model,avatar,rules,hosted,search,prompt,photo,endpoint,provider,model_key,search_key,search_url FROM bots ORDER BY id",
            )?
            .query_map([], |r| {
                Ok(Bot {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    model: r.get(2)?,
                    avatar: r.get(3)?,
                    rules: r.get(4)?,
                    hosted: r.get(5)?,
                    search: r.get(6)?,
                    prompt: r.get(7)?,
                    endpoint:r.get(9)?,
                    provider:*Provider::ALL.get(r.get::<_,u32>(10)? as usize).ok_or(rusqlite::Error::InvalidQuery)?,
                    model_key:r.get(11)?,
                    search_key:r.get(12)?,
                    search_url:r.get(13)?,
                    photo:r.get::<_,Option<Vec<u8>>>(8)?.map(|bytes|std::sync::Arc::new(gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Png,bytes))),
                })
            })?
            .collect::<rusqlite::Result<_>>()?)
    }
    pub fn validate(bot: &Bot) -> Result<()> {
        if let Some(url) = bot.custom_search_url() {
            ensure!(
                providers::search_endpoint(url)? == url,
                "Check the custom search URL."
            );
        }
        validate_name(&bot.name)?;
        ensure!(
            !bot.model.trim().is_empty()
                && bot.model.len() <= 100
                && !bot.model.contains(char::is_control),
            "Enter a valid model ID."
        );
        ensure!(
            bot.prompt.len() <= 16384,
            "System prompts are limited to 16 KiB."
        );
        ensure!(bot.rules.len() <= 8192, "Rules are limited to 8 KiB.");
        Ok(())
    }
    pub fn save(&self, bot: &Bot) -> Result<i64> {
        Self::validate(bot)?;
        Ok(self.0.query_row(
            "INSERT INTO bots(id,name,model,avatar,rules,hosted,search,prompt,photo,endpoint,provider,model_key,search_key,search_url,identity)
 VALUES(NULLIF(?,0),?,?,?,?,?,?,?,?,?,?,?,?,?,lower(hex(randomblob(16)))) ON CONFLICT(id) DO UPDATE SET name=excluded.name,
 model=excluded.model,avatar=excluded.avatar,rules=excluded.rules,hosted=excluded.hosted,
 search=excluded.search,prompt=excluded.prompt,photo=excluded.photo,endpoint=excluded.endpoint,provider=excluded.provider,model_key=excluded.model_key,search_key=excluded.search_key,search_url=excluded.search_url RETURNING id",
            params![
                bot.id,
                bot.name,
                bot.model,
                bot.avatar,
                bot.rules,
                bot.hosted,
                bot.search,
                bot.prompt,
                bot.photo.as_ref().map(|im| im.bytes.as_slice()),bot.endpoint,bot.provider as i64,bot.model_key,bot.search_key,bot.search_url
            ],
            |r| r.get(0),
        )?)
    }
    pub fn append(&self, bot: i64, chat: Option<i64>, kind: &str, text: &str) -> Result<i64> {
        self.0.execute(
            "INSERT INTO entries(bot,chat,kind,body) VALUES(?,?,?,?)",
            params![bot, chat, kind, text],
        )?;
        Ok(self.0.last_insert_rowid())
    }
    pub fn remember(&self, bot: &Bot, text: &str) -> Result<()> {
        self.0.execute(
            "INSERT INTO entries(bot,kind,body,was_hosted,endpoint) VALUES(?,'memory',?,?,?)",
            params![bot.id, text, bot.hosted, bot.endpoint],
        )?;
        Ok(())
    }
    pub fn append_cards(
        &self,
        bot: i64,
        hosted: bool,
        chat: i64,
        kind: &str,
        body: &str,
        cards: &[crate::widgets::Card],
    ) -> Result<i64> {
        let tx = self.0.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO entries(bot,chat,kind,body,was_hosted,endpoint) VALUES(?,?,?,?,?,(SELECT endpoint FROM bots WHERE id=?1))",
            params![bot, chat, kind, body, hosted],
        )?;
        let id = tx.last_insert_rowid();
        for card in cards {
            tx.execute(
                "INSERT INTO cards VALUES(?,?,?,?)",
                params![
                    id,
                    card.title,
                    card.url,
                    card.image.as_ref().map(|im| im.bytes.as_slice())
                ],
            )?;
        }
        tx.commit()?;
        Ok(id)
    }
    pub fn dm(&self, bot: i64, chat: i64, peer: i64, kind: &str, text: &str) -> Result<()> {
        let tx = self.0.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO entries(bot,chat,peer,kind,body) VALUES(?,?,?,?,?)",
            params![bot, chat, peer, kind, text],
        )?;
        if kind == "handoff" {
            // Receipt contains only a bot ID. The original text belongs to Activity.
            tx.execute("INSERT INTO entries(bot,chat,peer,kind,body)
             VALUES(?1,(SELECT max(id) FROM entries WHERE bot=?1 AND chat=id),?2,'received',CAST(?2 AS TEXT))",
             [peer, bot])?;
        }
        tx.commit()?;
        Ok(())
    }
    #[cfg(test)]
    pub fn send(&mut self, bot: i64, chat: Option<i64>, text: &str) -> Result<i64> {
        self.send_image(bot, false, chat, text, None)
            .map(|(thread, _)| thread)
    }
    pub fn send_image(
        &mut self,
        bot: i64,
        hosted: bool,
        chat: Option<i64>,
        text: &str,
        preview: Option<&[u8]>,
    ) -> Result<(i64, i64)> {
        ensure!(
            !text.trim().is_empty() && text.len() <= 16384,
            "Use a message between 1 byte and 16 KiB."
        );
        let tx = self.0.transaction()?;
        if let Some(thread) = chat {
            ensure!(
                tx.prepare_cached(
                    "SELECT 1 FROM entries WHERE id=? AND bot=? AND chat=id AND kind='user'"
                )?
                .exists([thread, bot])?,
                "This chat no longer belongs to the active bot."
            );
        }
        tx.execute(
            "INSERT INTO entries(bot,chat,kind,body,was_hosted,endpoint) VALUES(?,?,'user',?,?,(SELECT endpoint FROM bots WHERE id=?1))",
            params![bot, chat, text, hosted],
        )?;
        let id = tx.last_insert_rowid();
        if let Some(bytes) = preview {
            tx.execute("INSERT INTO attachments VALUES(?,?)", params![id, bytes])?;
        }
        if chat.is_none() {
            tx.execute("UPDATE entries SET chat=id WHERE id=?", [id])?;
            tx.execute(
                "UPDATE entries SET chat=? WHERE bot=? AND chat IS NULL AND kind='received'",
                [id, bot],
            )?;
        }
        tx.commit()?;
        Ok((chat.unwrap_or(id), id))
    }
    pub fn recent(&self, bot: i64, chat: Option<i64>, kind: &str) -> Result<Vec<Entry>> {
        if kind == "chat" {
            return self.page(bot, chat, None).map(|(rows, _)| rows);
        }
        self.entries(bot, chat, kind, None)
    }

    // Bind both reads to the turn snapshot. Unknown legacy provenance cannot
    // authorize transmission. These rows remain visible and erasable in the UI.
    pub fn context(&self, bot: &Bot, chat: i64) -> Result<(Vec<Entry>, Vec<Entry>)> {
        let history = self.entries(bot.id, Some(chat), "context", Some(bot.hosted.into()))?;
        let memory = self.entries(bot.id, None, "notes", Some(bot.hosted.into()))?;
        Ok((history, memory))
    }
    pub fn page(
        &self,
        bot: i64,
        chat: Option<i64>,
        before: Option<i64>,
    ) -> Result<(Vec<Entry>, bool)> {
        let mut page = self.entries(bot, chat, "chat", before)?;
        let older = page.len() > 60;
        if older {
            page.remove(0);
        }
        Ok((page, older))
    }
    fn entries(
        &self,
        bot: i64,
        chat: Option<i64>,
        kind: &str,
        filter: Option<i64>,
    ) -> Result<Vec<Entry>> {
        let sql = match kind {
            "chat" => {
                "SELECT id,kind,body,at,(SELECT preview FROM attachments WHERE entry=id) FROM entries WHERE bot=?1 AND chat IS ?2 AND id < COALESCE(?3,9223372036854775807) AND kind IN ('user','assistant','error','handoff','received') ORDER BY id DESC LIMIT 61"
            }
            // A burst of receipts must neither enter nor evict the model's conversation.
            "context" => {
                "SELECT id,kind,body,at FROM entries WHERE bot=?1 AND chat=?2 AND endpoint=(SELECT endpoint FROM bots WHERE id=?1) AND was_hosted=?3 AND kind IN ('user','assistant') ORDER BY id DESC LIMIT 20"
            }
            "history" => {
                "SELECT id,kind,substr(body,1,90),at FROM entries WHERE bot=?1 AND chat=id ORDER BY id DESC LIMIT 100"
            }
            "activity" => {
                "SELECT id,kind,CASE WHEN kind='event' THEN body ELSE substr(body,1,2000) END,at FROM entries WHERE (bot=?1 OR peer=?1) AND kind IN ('assistant','error','event','dm') ORDER BY id DESC LIMIT 50"
            }
            "tasks" => {
                "SELECT id,kind,body,due FROM entries WHERE bot=?1 AND due IS NOT NULL ORDER BY due LIMIT 50"
            }
            "memory" => {
                "WITH active AS (
                  SELECT id FROM entries WHERE bot=?1 AND kind='memory'
                  AND endpoint=(SELECT endpoint FROM bots WHERE id=?1) AND was_hosted=(SELECT hosted FROM bots WHERE id=?1) ORDER BY id DESC LIMIT 12
                )
                SELECT id,kind,CASE WHEN id IN active THEN 'Active · ' ELSE '' END ||
                 CASE was_hosted WHEN 0 THEN 'Local · ' WHEN 1 THEN 'Hosted · ' ELSE 'Archived · ' END || body,at
                 FROM entries WHERE bot=?1 AND kind='memory' ORDER BY id IN active DESC,id DESC
                 LIMIT 31 OFFSET COALESCE(?2,0)"
            }
            "notes" => {
                "SELECT id,kind,body,at FROM entries WHERE bot=?1 AND kind='memory' AND endpoint=(SELECT endpoint FROM bots WHERE id=?1) AND was_hosted=?3 ORDER BY id DESC LIMIT 12"
            }
            _ => anyhow::bail!("Unknown view"),
        };
        let mut query = self.0.prepare_cached(sql)?;
        let bindings = params![bot, chat, filter];
        let args = &bindings[..query.parameter_count()];
        let mut entries: Vec<_> = query
            .query_map(args, |r| {
                Ok(Entry {
                    id: r.get(0)?,
                    kind: r.get(1)?,
                    body: r.get::<_, String>(2)?.into(),
                    cards: vec![],
                    preview: if kind == "chat" {
                        r.get::<_, Option<Vec<u8>>>(4)?.map(|data| {
                            std::sync::Arc::new(gpui_kit::Image::from_bytes(
                                gpui_kit::ImageFormat::Png,
                                data,
                            ))
                        })
                    } else {
                        None
                    },
                    stamp: crate::session::stamp(r.get(3)?).into(),
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        if matches!(kind, "chat" | "context") {
            entries.reverse();
        }
        if kind == "chat"
            && let (Some(first), Some(last)) = (entries.first(), entries.last())
        {
            let mut query = self.0.prepare_cached(
                "SELECT entry,title,url,image FROM cards JOIN entries ON entry=id
                 WHERE bot=? AND chat IS ? AND entry BETWEEN ? AND ? ORDER BY entry,cards.rowid",
            )?;
            let mut rows = query.query(params![bot, chat, first.id, last.id])?;
            while let Some(r) = rows.next()? {
                let entry: i64 = r.get(0)?;
                if let Ok(index) = entries.binary_search_by_key(&entry, |e| e.id) {
                    let image = r.get::<_, Option<Vec<u8>>>(3)?.map(|data| {
                        std::sync::Arc::new(gpui_kit::Image::from_bytes(
                            gpui_kit::ImageFormat::Jpeg,
                            data,
                        ))
                    });
                    entries[index].cards.push(crate::widgets::Card {
                        title: r.get(1)?,
                        url: r.get(2)?,
                        image,
                    });
                }
            }
        }
        Ok(entries)
    }
    pub fn schedule(&self, bot: &Bot, body: &str, minutes: i64) -> Result<()> {
        ensure!(
            (1..=525600).contains(&minutes) && !body.trim().is_empty() && body.len() <= 4096,
            "Enter a task and a delay of 1–525600 minutes."
        );
        self.0.execute(
            "INSERT INTO entries(bot,kind,body,due,was_hosted,had_search,endpoint,provider,search_url) VALUES(?,'task',?,?,?,?,?,?,?)",
            params![bot.id, body, now() + minutes * 60, bot.hosted, bot.search,bot.endpoint,bot.provider as i64,bot.custom_search_url()],
        )?;
        Ok(())
    }
    pub fn next(
        &self,
        at: i64,
        busy: &std::collections::HashSet<i64>,
    ) -> Result<Option<(i64, i64)>> {
        Ok(self
            .0
            .query_row(
                "SELECT id,bot FROM entries WHERE due<=?
          AND bot NOT IN (SELECT value FROM json_each(?)) ORDER BY due LIMIT 1",
                params![at, serde_json::to_string(busy)?],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?)
    }

    // Keep the task until its prompt has been copied into durable chat history.
    pub fn claim(&mut self, bot: &Bot, task: i64, at: i64) -> Result<Option<i64>> {
        let tx = self
            .0
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let policy = tx.query_row(
            "SELECT was_hosted,had_search,endpoint IS ?4 AND (?5=0 OR (provider IS ?6 AND search_url IS ?7)) FROM entries WHERE id=?1 AND bot=?2 AND kind='task' AND due<=?3",
            params![task, bot.id, at,bot.endpoint,bot.search,bot.provider as i64,bot.custom_search_url()],
            |r| Ok((r.get::<_, Option<bool>>(0)?, r.get::<_, Option<bool>>(1)?,r.get::<_,bool>(2)?)),
        ).optional()?;
        let Some(policy) = policy else {
            return Ok(None);
        };
        if !matches!(policy, (Some(hosted), Some(search),true)
            if oncilla_gate::may_run_task(hosted, bot.hosted, search, bot.search))
        {
            tx.execute(
                "UPDATE entries SET kind='event', due=NULL, at=unixepoch(),
                 body='Task skipped. Review permissions and reschedule. ' || body WHERE id=?",
                [task],
            )?;
            tx.commit()?;
            return Ok(None);
        }
        tx.execute(
            "INSERT INTO entries(bot,kind,body,was_hosted,endpoint) SELECT bot,'user',body,was_hosted,endpoint FROM entries WHERE id=?",
            [task],
        )?;
        let thread = tx.last_insert_rowid();
        tx.execute("UPDATE entries SET chat=id WHERE id=?", [thread])?;
        tx.execute("UPDATE entries SET kind='event',chat=?,due=NULL,at=unixepoch(),body='Scheduled task started' WHERE id=?",[thread,task])?;
        tx.commit()?;
        Ok(Some(thread))
    }
    pub fn remove(&self, bot: i64, id: i64) -> Result<bool> {
        Ok(self.0.execute(
            "DELETE FROM entries WHERE bot=? AND id=? AND kind IN ('task','memory')",
            [bot, id],
        )? == 1)
    }
    pub fn clear(&self, bot: i64, days: i64) -> Result<()> {
        let cutoff = if days == 0 {
            i64::MIN
        } else {
            now() - days * 86400
        };
        self.0.execute(
            "DELETE FROM entries WHERE (bot=?1 OR peer=?1) AND at>=?2",
            [bot, cutoff],
        )?;
        Ok(())
    }
}
impl Bot {
    pub fn system(&self) -> String {
        let mut system = if self.prompt.trim().is_empty() {
            "You are a helpful assistant.".to_owned()
        } else {
            self.prompt.clone()
        };
        if !self.rules.trim().is_empty() {
            system.push_str("\n\nRules\n");
            system.push_str(&self.rules);
        }
        system
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn workspace_lock_is_exclusive_and_released_on_close() -> Result<()> {
        let root = tempfile::tempdir()?;
        let path = root.path().join("workspace");
        let owner = Store::open_in(path.clone())?;
        assert!(Store::open_in(path.clone()).is_err());
        assert!(Store::open_in(root.path().join("other")).is_ok());
        drop(owner);
        Store::open_in(path)?;
        Ok(())
    }
    #[test]
    fn chat_pages_are_anchored_and_do_not_skip_messages() {
        let mut db = Store::init(rusqlite::Connection::open_in_memory().unwrap()).unwrap();
        let id = db.send(1, None, "first").unwrap();
        for _ in 0..60 {
            db.append(1, Some(id), "assistant", "message").unwrap();
        }
        let (latest, more) = db.page(1, Some(id), None).unwrap();
        assert!(more);
        assert_eq!(latest.len(), 60);
        db.append(1, Some(id), "assistant", "new reply").unwrap();
        let (older, more) = db.page(1, Some(id), Some(latest[0].id)).unwrap();
        assert!(!more);
        assert_eq!(older.len(), 1);
        assert_eq!(older[0].id, id);
    }
    #[test]
    fn separate_system_prompts() -> Result<()> {
        let db = Store::init(Connection::open_in_memory()?)?;
        let mut main = db.bots()?.remove(0);
        main.prompt = "Act as a tutor.\nAsk one question.".into();
        main.rules = "Keep answers brief.".into();
        db.save(&main)?;
        let mut extra = main.clone();
        extra.id = 0;
        extra.prompt = "Work independently".into();
        db.save(&extra)?;
        let bots = db.bots()?;
        assert_eq!(
            bots[0].system(),
            "Act as a tutor.\nAsk one question.\n\nRules\nKeep answers brief."
        );
        assert!(!bots[1].system().contains("tutor"));
        assert!(
            bots.last()
                .unwrap()
                .system()
                .starts_with("Work independently")
        );
        Ok(())
    }
    #[test]
    fn active_memories_are_visible_before_archived_notes() -> Result<()> {
        let db = Store::init(Connection::open_in_memory()?)?;
        let mut bot = db.bots()?.remove(0);
        db.remember(&bot, "current")?;
        bot.hosted = true;
        for i in 0..32 {
            db.remember(&bot, &i.to_string())?;
        }
        let notes = db.recent(1, None, "memory")?;
        assert_eq!(notes[0].body.as_ref(), "Active · Local · current");
        assert_eq!(db.recent(1, Some(30), "memory")?.len(), 3);
        db.save(&bot)?;
        let notes = db.recent(1, None, "memory")?;
        assert_eq!(
            notes
                .iter()
                .filter(|e| e.body.starts_with("Active · Hosted"))
                .count(),
            12
        );
        Ok(())
    }
    #[test]
    fn changing_provider_never_replays_private_context() -> Result<()> {
        let mut db = Store::init(Connection::open_in_memory()?)?;
        let mut bot = db.bots()?.remove(0);
        let chat = db.send(1, None, "local question")?;
        db.remember(&bot, "local note")?;
        db.append(1, Some(chat), "assistant", "unknown origin")?;
        db.append(1, None, "memory", "legacy note")?;
        assert!(db.send(2, Some(chat), "wrong bot").is_err());
        bot.hosted = true;
        db.save(&bot)?;
        db.send_image(1, true, Some(chat), "hosted question", None)?;
        db.remember(&bot, "hosted note")?;
        // An old local completion can arrive after a settings change.
        db.append_cards(1, false, chat, "assistant", "local answer", &[])?;
        let (history, notes) = db.context(&bot, chat)?;
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].body.as_ref(), "hosted question");
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].body.as_ref(), "hosted note");
        bot.hosted = false;
        let (local, notes) = db.context(&bot, chat)?;
        assert_eq!(local.len(), 2);
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].body.as_ref(), "local note");
        assert_eq!(db.recent(1, Some(chat), "chat")?.len(), 4);
        assert_eq!(db.recent(1, None, "memory")?.len(), 3);
        Ok(())
    }
    #[test]
    fn shared_direct_messages_are_not_peer_chat_history() -> Result<()> {
        let mut db = Store::init(Connection::open_in_memory()?)?;
        let thread = db.send(1, None, "hello")?;
        db.dm(1, thread, 2, "handoff", "2")?;
        db.dm(1, thread, 2, "dm", "advice")?;
        let inbox = db.recent(2, None, "chat")?;
        assert_eq!(inbox.len(), 1);
        assert_eq!(inbox[0].kind, "received");
        assert_eq!(inbox[0].body.as_ref(), "1");
        assert_eq!(db.recent(2, None, "activity")?.len(), 1);
        assert!(db.recent(2, Some(thread), "chat")?.is_empty());
        db.clear(2, 0)?;
        assert!(db.recent(1, None, "activity")?.is_empty());
        Ok(())
    }
    #[test]
    fn receipts_preserve_the_receivers_conversation() -> Result<()> {
        let mut db = Store::init(Connection::open_in_memory()?)?;
        let sender = db.send(1, None, "private question")?;
        let recipient = db.send(2, None, "our topic")?;
        db.append_cards(2, false, recipient, "assistant", "our answer", &[])?;
        for _ in 0..60 {
            db.dm(1, sender, 2, "handoff", "2")?;
            db.dm(1, sender, 2, "dm", "private reply")?;
        }
        let inbox = db.recent(2, Some(recipient), "chat")?;
        assert_eq!(inbox.len(), 60);
        assert!(
            inbox
                .iter()
                .all(|e| e.kind == "received" && e.body.as_ref() == "1")
        );
        db.send(2, Some(recipient), "continue")?;
        let context = db.context(&db.bots()?[1], recipient)?.0;
        assert_eq!(
            context.iter().map(|e| e.body.as_ref()).collect::<Vec<_>>(),
            ["our topic", "our answer", "continue"]
        );
        Ok(())
    }
    #[test]
    fn isolation_and_erasure() -> Result<()> {
        let mut db = Store::init(Connection::open_in_memory()?)?;
        let chat = db.send(1, None, "old")?;
        db.0.execute("UPDATE entries SET at=?", [now() - 200000])?;
        db.append(1, Some(chat), "assistant", "recent")?;
        db.append(2, None, "memory", "other")?;
        assert!(db.recent(2, Some(chat), "chat")?.is_empty());
        db.clear(1, 1)?;
        assert_eq!(db.recent(1, Some(chat), "chat")?.len(), 1);
        db.clear(1, 0)?;
        assert!(db.recent(1, None, "history")?.is_empty());
        assert_eq!(db.recent(2, None, "memory")?.len(), 1);
        Ok(())
    }
    #[test]
    fn citations_stay_separate_from_model_markdown() -> Result<()> {
        let mut db = Store::init(Connection::open_in_memory()?)?;
        let chat = db.send(1, None, "research")?;
        let card = crate::widgets::Card::source("https://example.org/".into());
        db.append_cards(1, false, chat, "assistant", "Sources\n```", &[card])?;
        let entry = db.page(1, Some(chat), None)?.0.pop().unwrap();
        assert_eq!(entry.body.as_ref(), "Sources\n```");
        assert!(entry.cards[0].is_source());
        assert_eq!(entry.cards[0].url, "https://example.org/");
        Ok(())
    }
    #[test]
    fn media_is_chat_only_and_cleared_with_history() -> Result<()> {
        use crate::widgets::Card;
        let mut db = Store::init(Connection::open_in_memory()?)?;
        let (chat, _) = db.send_image(1, false, None, "look", Some(b"preview"))?;
        let card = Card {
            title: "Waffles".into(),
            url: "https://example.org/".into(),
            image: Some(std::sync::Arc::new(gpui_kit::Image::from_bytes(
                gpui_kit::ImageFormat::Jpeg,
                b"waffle".to_vec(),
            ))),
        };
        db.append_cards(1, false, chat, "assistant", "response", &[card])?;
        let history = db.recent(1, Some(chat), "chat")?;
        assert_eq!(history[0].preview.as_ref().unwrap().bytes, b"preview");
        assert_eq!(history[1].cards[0].image.as_ref().unwrap().bytes, b"waffle");
        assert!(
            db.context(&db.bots()?[0], chat)?
                .0
                .iter()
                .all(|e| e.preview.is_none() && e.cards.is_empty())
        );
        assert!(db.recent(2, Some(chat), "chat")?.is_empty());
        db.clear(1, 1)?;
        for table in ["attachments", "cards"] {
            let count: i64 =
                db.0.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))?;
            assert_eq!(count, 0);
        }
        Ok(())
    }
    #[test]
    fn tasks_cannot_gain_new_network_permissions() -> Result<()> {
        let mut db = Store::init(Connection::open_in_memory()?)?;
        let profile = db.bots()?.remove(0);
        let later = now() + 130;
        for (hosted, search) in [(true, false), (false, true), (true, true)] {
            db.schedule(&profile, "private task", 1)?;
            let (task, _) = db.next(later, &Default::default())?.unwrap();
            let changed = Bot {
                hosted,
                search,
                ..profile.clone()
            };
            assert!(db.claim(&changed, task, later)?.is_none());
            assert!(db.next(later, &Default::default())?.is_none());
        }
        db.append(1, None, "task", "legacy")?;
        db.0.execute("UPDATE entries SET due=0 WHERE kind='task'", [])?;
        let (task, _) = db.next(later, &Default::default())?.unwrap();
        assert!(db.claim(&profile, task, later)?.is_none());
        assert!(db.recent(1, None, "history")?.is_empty());
        let skipped = db.recent(1, None, "activity")?;
        assert_eq!(skipped.len(), 4);
        assert!(skipped.iter().all(|e| e.body.starts_with("Task skipped")));
        Ok(())
    }

    #[test]
    fn changing_custom_search_server_skips_existing_tasks() -> Result<()> {
        let mut db = Store::init(Connection::open_in_memory()?)?;
        let mut bot = db.bots()?.remove(0);
        bot.search = true;
        bot.provider = Provider::Custom;
        bot.search_url = "https://one.example/search".into();
        db.save(&bot)?;
        let mut restored = db.bots()?.remove(0);
        assert_eq!(restored.custom_search_url(), Some(bot.search_url.as_str()));
        db.schedule(&restored, "private", 1)?;
        let later = now() + 90;
        let (task, _) = db.next(later, &Default::default())?.unwrap();
        restored.search_url = "https://two.example/search".into();
        db.save(&restored)?;
        assert!(db.claim(&restored, task, later)?.is_none());
        assert!(db.recent(bot.id, None, "history")?.is_empty());
        Ok(())
    }

    #[test]
    fn destinations_are_scoped_inside_each_provider_class() -> Result<()> {
        let mut db = Store::init(Connection::open_in_memory()?)?;
        let mut bot = db.bots()?.remove(0);
        let chat = db.send(1, None, "private")?;
        db.remember(&bot, "private note")?;
        bot.search = true;
        for change_endpoint in [true, false] {
            db.schedule(&bot, "task", 1)?;
            let mut changed = bot.clone();
            if change_endpoint {
                changed.endpoint = "http://127.0.0.1:7000/v1/chat/completions".into();
            } else {
                changed.provider = Provider::Exa;
            }
            db.save(&changed)?;
            let later = now() + 90;
            let (task, _) = db.next(later, &Default::default())?.unwrap();
            assert!(db.claim(&changed, task, later)?.is_none());
            let (messages, notes) = db.context(&changed, chat)?;
            assert_eq!(messages.is_empty(), change_endpoint);
            assert_eq!(notes.is_empty(), change_endpoint);
            db.save(&bot)?;
        }
        Ok(())
    }
    #[test]
    fn claim_once() -> Result<()> {
        let mut db = Store::init(Connection::open_in_memory()?)?;
        let bots = db.bots()?;
        let later = now() + 130;
        db.schedule(&bots[1], "remind me", 2)?;
        let busy = Default::default();
        assert!(db.next(now(), &busy)?.is_none());
        assert!(db.next(now() + 130, &[2].into())?.is_none());
        let (id, bot) = db.next(now() + 130, &busy)?.unwrap();
        assert!(db.claim(&bots[0], id, later)?.is_none());
        assert!(db.claim(&bots[1], id, now())?.is_none());
        let chat = db.claim(&bots[1], id, later)?.unwrap();
        assert!(db.claim(&bots[1], id, later)?.is_none());
        assert_eq!(
            db.recent(bot, Some(chat), "chat")?[0].body.as_ref(),
            "remind me"
        );
        Ok(())
    }
}
