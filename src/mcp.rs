//! Trusted, explicitly configured stdio servers. A call never inherits the app's API keys.
use crate::computer::Lease;
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    io::{BufRead, BufReader, Read, Write},
    path::Path,
    process::{Child, Command, Stdio},
};

#[derive(Clone, Deserialize)]
pub struct Server {
    command: String,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default)]
    env: BTreeMap<String, String>,
}
#[derive(Deserialize)]
struct Config {
    #[serde(rename = "mcpServers")]
    servers: BTreeMap<String, Server>,
}
pub fn servers() -> Result<BTreeMap<String, Server>> {
    let Some(path) = std::env::var_os("ONCILLA_MCP_CONFIG") else {
        return Ok(Default::default());
    };
    read_servers(Path::new(&path))
}

pub(super) fn private_config(path: &Path) -> Result<std::fs::File> {
    use rustix::fs::{Mode, OFlags, open};
    use std::os::unix::fs::MetadataExt;
    ensure!(path.is_absolute(), "Use an absolute configuration path.");
    let file = std::fs::File::from(open(
        path,
        OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK | OFlags::NOFOLLOW,
        Mode::empty(),
    )?);
    let meta = file.metadata()?;
    ensure!(
        meta.is_file()
            && meta.nlink() == 1
            && meta.mode() & 0o077 == 0
            && meta.uid() == rustix::process::geteuid().as_raw(),
        "Choose a private config owned by your account (mode 0600)."
    );
    Ok(file)
}
fn read_servers(path: &Path) -> Result<BTreeMap<String, Server>> {
    let file = private_config(path)?;
    let mut bytes = Vec::new();
    file.take(131073).read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= 131072, "MCP configuration exceeds 128 KiB.");
    let cfg: Config = serde_json::from_slice(&bytes).context("Invalid MCP configuration.")?;
    for (name, server) in &cfg.servers {
        ensure!(
            valid_name(name) && Path::new(&server.command).is_absolute(),
            "Use a short server name and an absolute MCP executable path."
        );
    }
    Ok(cfg.servers)
}
fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 100
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}
struct Client(Child, BufReader<std::process::ChildStdout>, Option<Lease>);
impl Drop for Client {
    fn drop(&mut self) {
        // Closing stdin asks a stdio server to exit. timeout forwards TERM to its group.
        self.0.stdin.take();
        let _ = rustix::process::kill_process(
            rustix::process::Pid::from_child(&self.0),
            rustix::process::Signal::TERM,
        );
        let _ = self.0.wait();
        if let Some(lease) = &self.2 {
            lease.unwatch();
        }
    }
}
impl Client {
    fn send(&mut self, msg: Value) -> Result<()> {
        writeln!(self.0.stdin.as_mut().context("MCP input closed")?, "{msg}")?;
        Ok(())
    }
    fn request(&mut self, id: u32, method: &str, params: Value) -> Result<Value> {
        self.send(json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}))?;
        for _ in 0..32 {
            let mut line = String::new();
            (&mut self.1).take(1 << 20).read_line(&mut line)?;
            ensure!(
                line.ends_with('\n'),
                "MCP response missing, too large or timed out."
            );
            let reply: Value = serde_json::from_str(&line)?;
            ensure!(reply["jsonrpc"] == "2.0", "Invalid MCP envelope");
            if reply.get("method").is_some() {
                if let Some(request) = reply.get("id") {
                    ensure!(
                        request.is_i64()
                            || request.is_u64()
                            || request.as_str().is_some_and(|id| id.len() <= 128),
                        "Invalid MCP request ID"
                    );
                    let response = if reply["method"] == "ping" {
                        json!({"result":{}})
                    } else {
                        json!({"error":{"code":-32601,"message":"Unsupported method"}})
                    };
                    let mut msg = json!({"jsonrpc":"2.0","id":request});
                    msg.as_object_mut()
                        .unwrap()
                        .extend(response.as_object().unwrap().clone());
                    self.send(msg)?;
                }
                continue;
            }
            ensure!(
                reply["id"] == id && reply.get("error").is_none(),
                "MCP rejected {method}."
            );
            return reply.get("result").cloned().context("Missing MCP result");
        }
        bail!("Too many MCP notifications")
    }
}
impl Server {
    fn connect(&self, lease: &Lease) -> Result<Client> {
        ensure!(!lease.cancelled(), "Cancelled.");
        let mut child = Command::new("/usr/bin/timeout")
            .args(["-k", "2", "30"])
            .arg(&self.command)
            .args(&self.args)
            .env_clear()
            .current_dir("/")
            .env("PATH", "/usr/local/bin:/usr/bin:/bin")
            .env("HOME", std::env::var_os("HOME").unwrap_or_default())
            .envs(&self.env)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let output = BufReader::new(child.stdout.take().context("Missing MCP output")?);
        let mut client = Client(child, output, None);
        lease.watch(&client.0)?;
        client.2 = Some(lease.clone());
        let handshake = client.request(
            1,
            "initialize",
            json!({
                "protocolVersion": "2025-06-18", "capabilities": {},
                "clientInfo": {"name": "oncilla", "version": env!("CARGO_PKG_VERSION")}
            }),
        )?;
        ensure!(
            matches!(
                handshake["protocolVersion"].as_str(),
                Some("2024-11-05" | "2025-03-26" | "2025-06-18" | "2025-11-25")
            ),
            "Unsupported MCP protocol version."
        );
        client.send(json!({"jsonrpc":"2.0","method":"notifications/initialized"}))?;
        Ok(client)
    }
    pub fn tools(&self, lease: &Lease) -> Result<Vec<Tool>> {
        let mut client = self.connect(lease)?;
        let mut params = json!({});
        let mut tools = Vec::new();
        for id in 2..10 {
            let mut result = client.request(id, "tools/list", params)?;
            let page: Vec<Tool> = serde_json::from_value(result["tools"].take())?;
            for item in page {
                ensure!(
                    valid_name(&item.name) && item.schema.is_object(),
                    "Invalid MCP tool"
                );
                if item.schema.to_string().len() <= 32768 {
                    tools.push(item)
                }
                ensure!(tools.len() <= 256, "Too many MCP tools");
            }
            let Some(cursor) = result["nextCursor"].as_str() else {
                break;
            };
            params = json!({"cursor":cursor});
        }
        ensure!(!tools.is_empty(), "This server offered no usable tools.");
        Ok(tools)
    }
    pub fn call(&self, name: &str, args: &Value, lease: &crate::computer::Lease) -> Result<String> {
        ensure!(valid_name(name) && args.is_object(), "Invalid MCP call");
        lease.check_mcp()?;
        let mut client = self.connect(lease)?;
        // Takeover during initialization must prevent the tool invocation.
        lease.claim_mcp()?;
        let result = client.request(2, "tools/call", json!({"name":name,"arguments":args}))?;
        ensure!(!lease.cancelled(), "Tool interrupted.");
        let text = result["content"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|item| item["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let body = if !text.is_empty() {
            text
        } else if let Some(data) = result.get("structuredContent") {
            data.to_string()
        } else {
            "No text returned.".into()
        };
        Ok(if result["isError"] == true {
            format!("Tool error · {body}")
        } else {
            body
        })
    }
}
#[derive(Clone, Deserialize)]
pub struct Tool {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(rename = "inputSchema")]
    pub schema: Value,
}

#[cfg(test)]
mod tests {
    #[test]
    fn mcp_config_is_private_and_bounded() {
        use std::{
            fs,
            os::unix::fs::{PermissionsExt, symlink},
        };
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("servers.json");
        fs::write(
            &path,
            r#"{"mcpServers":{"Notes":{"command":"/usr/bin/test"}}}"#,
        )
        .unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(super::read_servers(&path).is_err());
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(super::read_servers(&path).unwrap().len(), 1);
        let link = folder.path().join("link");
        symlink(&path, &link).unwrap();
        assert!(super::read_servers(&link).is_err());
        fs::write(&path, r#"{"mcpServers":{"Notes":{"command":"relative"}}}"#).unwrap();
        assert!(super::read_servers(&path).is_err());
        fs::write(
            &path,
            format!(r#"{{"mcpServers":{{}}}}{}"#, " ".repeat(131072)),
        )
        .unwrap();
        assert!(super::read_servers(&path).is_err());
    }

    #[test]
    #[ignore = "starts trusted servers configured in ONCILLA_MCP_CONFIG"]
    fn discover_configured_servers() {
        let servers = super::servers().unwrap();
        assert!(!servers.is_empty());
        let mut failed = false;
        for (name, server) in servers {
            match server.tools(&Default::default()) {
                Ok(tools) => println!(
                    "{name} · {:?}",
                    tools.iter().map(|t| &t.name).collect::<Vec<_>>()
                ),
                Err(e) => {
                    eprintln!("{name} · {e}");
                    failed = true;
                }
            }
        }
        assert!(!failed);
    }
}
