//! The workspace stores references only. A credential is valid for exactly one destination.
use crate::Bot;
use anyhow::{Context, Result, ensure};
use oo7::{Keyring, Secret};
use std::env;
use url::Url;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Provider {
    #[default]
    Brave,
    Tavily,
    Exa,
}
impl Provider {
    pub const ALL: [Self; 3] = [Self::Brave, Self::Tavily, Self::Exa];
    pub fn name(self) -> &'static str {
        match self {
            Self::Brave => "Brave",
            Self::Tavily => "Tavily",
            Self::Exa => "Exa",
        }
    }
    pub fn url(self) -> &'static str {
        match self {
            Self::Brave => "https://api.search.brave.com/res/v1/web/search",
            Self::Tavily => "https://api.tavily.com/search",
            Self::Exa => "https://api.exa.ai/search",
        }
    }
    pub fn variable(self) -> &'static str {
        match self {
            Self::Brave => "BRAVE_SEARCH_API_KEY",
            Self::Tavily => "TAVILY_API_KEY",
            Self::Exa => "EXA_API_KEY",
        }
    }
}

pub fn endpoint(raw: &str, hosted: bool) -> Result<Url> {
    ensure!(
        raw.len() <= 2048 && !raw.contains(['\\', ' ', '\n', '\r', '\t']),
        "Enter a valid chat completions URL."
    );
    let mut url = Url::parse(raw).context("Enter a full chat completions URL.")?;
    ensure!(
        url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none(),
        "Keep credentials, query parameters and fragments out of the URL."
    );
    if hosted {
        ensure!(
            url.scheme() == "https" && url.host().is_some(),
            "Hosted models require HTTPS."
        );
    } else {
        ensure!(
            url.scheme() == "http" && matches!(url.host_str(), Some("127.0.0.1" | "[::1]")),
            "Local models require HTTP on 127.0.0.1 or [::1]."
        );
    }
    if matches!(url.path(), "/v1" | "/v1/") {
        url.set_path("/v1/chat/completions");
    }
    Ok(url)
}

pub fn default_url(hosted: bool) -> String {
    let raw = if hosted {
        env::var("ONCILLA_HOSTED_URL").unwrap_or_default()
    } else {
        env::var("ONCILLA_LOCAL_URL")
            .unwrap_or_else(|_| "http://127.0.0.1:11434/v1/chat/completions".into())
    };
    endpoint(&raw, hosted).map(String::from).unwrap_or_default()
}

impl Bot {
    pub fn web(&self) -> Option<Provider> {
        self.search.then_some(self.provider)
    }

    pub fn env_key(&self, search: bool) -> Option<&'static str> {
        let name = if search {
            self.web()?.variable()
        } else if self.hosted && !self.endpoint.is_empty() && self.endpoint == default_url(true) {
            "ONCILLA_API_KEY"
        } else {
            return None;
        };
        env::var(name)
            .is_ok_and(|v| !v.trim().is_empty())
            .then_some(name)
    }
    pub fn key(&self, search: bool) -> Result<Option<Secret>> {
        let (id, url) = if search {
            (&self.search_key, self.provider.url())
        } else {
            (&self.model_key, self.endpoint.as_str())
        };
        let key = if let Some(id) = id {
            futures_lite::future::block_on(async {
                let ring = Keyring::new().await?;
                ring.unlock().await?;
                let items = ring.search_items(&attributes(id,url)).await?;
                ensure!(items.len()==1,"Missing or ambiguous key");
                Ok::<_,anyhow::Error>(items[0].secret().await?)
            }).context("Could not read the saved API key. Unlock your keyring or replace the key in Settings.").map(Some)?
        } else {
            self.env_key(search)
                .and_then(|name| env::var(name).ok())
                .map(Secret::from)
        };
        if let Some(secret) = &key {
            validate(secret)?;
        }
        Ok(key)
    }
}
fn attributes<'a>(id: &'a str, url: &'a str) -> [(&'static str, &'a str); 3] {
    [("application", "oncilla"), ("id", id), ("destination", url)]
}
pub fn validate(secret: &Secret) -> Result<()> {
    let bytes = secret.as_bytes();
    ensure!(
        !bytes.is_empty() && bytes.len() <= 4096 && bytes.iter().all(u8::is_ascii_graphic),
        "Use an API key without spaces or control characters."
    );
    Ok(())
}

pub async fn save_keys(bot: &mut Bot, keys: [Option<Secret>; 2]) -> Result<()> {
    let ring = Keyring::new().await?;
    ring.unlock().await?;
    for (search, key) in [false, true].into_iter().zip(keys) {
        let Some(key) = key else { continue };
        let id = format!("{:016x}{:016x}", getrandom::u64()?, getrandom::u64()?);
        let (slot, url) = if search {
            (&mut bot.search_key, bot.provider.url())
        } else {
            (&mut bot.model_key, bot.endpoint.as_str())
        };
        ring.create_item("Oncilla API key", &attributes(&id, url), key, false)
            .await?;
        *slot = Some(id);
    }
    Ok(())
}
pub async fn remove_replaced(old: Bot, new: Bot) -> Result<()> {
    for (before, after, url) in [
        (old.model_key, new.model_key, old.endpoint.as_str()),
        (old.search_key, new.search_key, old.provider.url()),
    ] {
        if before != after
            && let Some(id) = before
        {
            Keyring::new().await?.delete(&attributes(&id, url)).await?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_version_root_and_complete_urls() {
        for path in ["/v1", "/v1/", "/v1/chat/completions"] {
            let url = endpoint(&format!("http://127.0.0.1:8080{path}"), false).unwrap();
            assert_eq!(url.as_str(), "http://127.0.0.1:8080/v1/chat/completions");
        }
        assert_eq!(
            endpoint("https://api.example.org/v1", true).unwrap().path(),
            "/v1/chat/completions"
        );
        assert_eq!(
            endpoint("https://api.example.org/custom", true)
                .unwrap()
                .path(),
            "/custom"
        );
    }
    #[test]
    fn hosted_endpoints_and_key_scope() {
        for raw in [
            "http://example.com/",
            "https://user@example.com/",
            "https://example.com/?key=a",
            "https://example.com/#token",
            "https://x.test/\n",
        ] {
            assert!(endpoint(raw, true).is_err());
        }
        assert!(endpoint("https://example.com/v1/chat/completions", true).is_ok());
        assert_ne!(
            attributes("key", Provider::Brave.url()),
            attributes("key", Provider::Exa.url())
        );
        assert!(validate(&Secret::text("a\nb")).is_err());
    }
}
