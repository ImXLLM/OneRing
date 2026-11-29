//! Session-scoped MCP registry and JSON-RPC core.
//! No sockets, subprocesses or authentication are implemented here. The host MUST supply a
//! trusted resolver and a transport that pins connections to approved IPs and enforces limits.
use async_trait::async_trait;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::net::IpAddr;
use url::{Host, Url};

const MAX_JSON: usize = 1_048_576;
const MAX_SCHEMA: usize = 32_768;
const MAX_DEPTH: usize = 12;
const MAX_TOOLS: usize = 128;
const MAX_PAGES: usize = 16;
const MAX_SERVERS: usize = 32;
const MAX_SESSIONS: usize = 1024;

/// Fixed, non-sensitive error categories. Never print raw server errors or credentials.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegistryError {
    InvalidId,
    InvalidEndpoint,
    BlockedAddress,
    NotApproved,
    Capacity,
    Duplicate,
    NotFound,
    CircuitOpen,
    Transport,
    InvalidRpc,
    RemoteError,
    InvalidSchema,
    InvalidArguments,
    InvalidDiscovery,
}

/// An exact administrator-approved command and argument vector; never interpreted by a shell.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct StdioDescriptor {
    pub program: String,
    pub args: Vec<String>,
}

/// Input config. Treat the resolved address list as trusted resolver output, never user input.
pub enum EndpointConfig {
    Stdio(StdioDescriptor),
    HttpSse {
        url: String,
        resolved_ips: Vec<IpAddr>,
    },
}

/// Immutable targets made only by this module. Secrets must not be logged.
#[derive(Clone)]
pub struct ApprovedEndpoint {
    inner: EndpointInner,
}
#[derive(Clone)]
enum EndpointInner {
    Stdio(StdioDescriptor),
    HttpSse { url: Url, ips: Vec<IpAddr> },
}
impl ApprovedEndpoint {
    /// Approved remote URL and exact pinned IPs; the transport must connect only to these IPs.
    #[must_use]
    pub fn remote(&self) -> Option<(&Url, &[IpAddr])> {
        match &self.inner {
            EndpointInner::HttpSse { url, ips } => Some((url, ips)),
            EndpointInner::Stdio(_) => None,
        }
    }
    /// Approved exact executable and arguments. The host must sandbox the process.
    #[must_use]
    pub fn stdio(&self) -> Option<&StdioDescriptor> {
        match &self.inner {
            EndpointInner::Stdio(spec) => Some(spec),
            EndpointInner::HttpSse { .. } => None,
        }
    }
}

/// Configure only from a trusted administrator; exact IP exemptions are deliberately narrow.
#[derive(Default)]
pub struct AdminPolicy {
    pub allowed_private_ips: BTreeSet<IpAddr>,
    pub allowed_stdio: BTreeSet<StdioDescriptor>,
}

fn canonical(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(ip, IpAddr::V4),
        IpAddr::V4(_) => ip,
    }
}
fn forbidden(ip: IpAddr) -> bool {
    match canonical(ip) {
        IpAddr::V4(v) => {
            let [a, b, c, _] = v.octets();
            v.is_private()
                || v.is_loopback()
                || v.is_link_local()
                || v.is_multicast()
                || v.is_broadcast()
                || v.is_documentation()
                || a == 0
                || a >= 240
                || (a == 100 && (64..128).contains(&b))
                || (a == 192 && b == 0 && c == 0)
                || (a == 192 && b == 88 && c == 99)
                || (a == 198 && (b == 18 || b == 19))
        }
        IpAddr::V6(v) => {
            let s = v.segments();
            // Restrict to global unicast; deny translated/tunneled and reserved IPv6 ranges.
            (s[0] & 0xe000) != 0x2000
                || s[0] == 0x2002
                || (s[0] == 0x2001 && (s[1] < 0x0200 || s[1] == 0x0db8))
        }
    }
}
fn never_allow(ip: IpAddr) -> bool {
    match canonical(ip) {
        IpAddr::V4(v) => v.is_unspecified() || v.is_multicast() || v.is_broadcast(),
        IpAddr::V6(v) => v.is_unspecified() || v.is_multicast(),
    }
}
fn approved(policy: &AdminPolicy, ip: IpAddr) -> bool {
    let normalized = canonical(ip);
    !never_allow(ip)
        && (!forbidden(ip)
            || policy
                .allowed_private_ips
                .iter()
                .any(|x| canonical(*x) == normalized))
}
fn make_endpoint(
    config: EndpointConfig,
    policy: &AdminPolicy,
) -> Result<ApprovedEndpoint, RegistryError> {
    let inner = match config {
        EndpointConfig::Stdio(spec) => {
            if spec.program.len() > 1024
                || !std::path::Path::new(&spec.program).is_absolute()
                || spec.args.len() > 32
                || spec.args.iter().any(|a| a.len() > 4096 || a.contains('\0'))
            {
                return Err(RegistryError::InvalidEndpoint);
            }
            if !policy.allowed_stdio.contains(&spec) {
                return Err(RegistryError::NotApproved);
            }
            EndpointInner::Stdio(spec)
        }
        EndpointConfig::HttpSse { url, resolved_ips } => {
            if url.len() > 4096 || url.chars().any(char::is_control) {
                return Err(RegistryError::InvalidEndpoint);
            }
            let parsed = Url::parse(&url).map_err(|_| RegistryError::InvalidEndpoint)?;
            if !matches!(parsed.scheme(), "http" | "https")
                || !parsed.username().is_empty()
                || parsed.password().is_some()
                || parsed.fragment().is_some()
                || parsed.host().is_none()
                || resolved_ips.is_empty()
                || resolved_ips.len() > 64
            {
                return Err(RegistryError::InvalidEndpoint);
            }
            let literal = match parsed.host() {
                Some(Host::Ipv4(v)) => Some(IpAddr::V4(v)),
                Some(Host::Ipv6(v)) => Some(IpAddr::V6(v)),
                _ => None,
            };
            if literal.is_some_and(|ip| resolved_ips.iter().any(|v| canonical(*v) != canonical(ip)))
            {
                return Err(RegistryError::BlockedAddress);
            }
            if resolved_ips.iter().any(|ip| !approved(policy, *ip)) {
                return Err(RegistryError::BlockedAddress);
            }
            EndpointInner::HttpSse {
                url: parsed,
                ips: resolved_ips,
            }
        }
    };
    Ok(ApprovedEndpoint { inner })
}
fn valid_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b':'))
}
fn json_size(v: &Value, max: usize) -> bool {
    serde_json::to_vec(v).is_ok_and(|v| v.len() <= max)
}

/// Sanitize a restricted JSON Schema subset, rejecting unknown constraints instead of stripping them.
/// Objects are closed by default. Unsupported drafts/features require a real vetted schema engine.
///
/// # Errors
/// Malformed, too large, deep, unconstrained or unsupported schemas fail closed.
pub fn sanitize_schema(schema: &Value) -> Result<Value, RegistryError> {
    if !json_size(schema, MAX_SCHEMA)
        || schema.get("type").and_then(Value::as_str) != Some("object")
    {
        return Err(RegistryError::InvalidSchema);
    }
    let mut out = schema.clone();
    sanitize_node(&mut out, 0)?;
    Ok(out)
}
#[allow(clippy::too_many_lines)]
fn sanitize_node(v: &mut Value, depth: usize) -> Result<(), RegistryError> {
    if depth > MAX_DEPTH {
        return Err(RegistryError::InvalidSchema);
    }
    let m = v.as_object_mut().ok_or(RegistryError::InvalidSchema)?;
    if m.keys().any(|k| {
        !matches!(
            k.as_str(),
            "type"
                | "properties"
                | "required"
                | "additionalProperties"
                | "items"
                | "enum"
                | "description"
        )
    }) {
        return Err(RegistryError::InvalidSchema);
    }
    if m.get("description").is_some_and(|d| {
        d.as_str()
            .is_none_or(|s| s.len() > 512 || s.chars().any(|c| c.is_control() && c != '\n'))
    }) {
        return Err(RegistryError::InvalidSchema);
    }
    // Descriptions from untrusted tool servers do not enter model prompts through this registry.
    m.remove("description");
    let kind = m
        .get("type")
        .and_then(Value::as_str)
        .ok_or(RegistryError::InvalidSchema)?
        .to_owned();
    if let Some(e) = m.get("enum") {
        let values = e.as_array().ok_or(RegistryError::InvalidSchema)?;
        if values.is_empty()
            || values.len() > 64
            || values.iter().any(|x| {
                !matches!(
                    x,
                    Value::String(_) | Value::Number(_) | Value::Bool(_) | Value::Null
                )
            })
        {
            return Err(RegistryError::InvalidSchema);
        }
    }
    match kind.as_str() {
        "object" => {
            if m.contains_key("items")
                || m.contains_key("enum")
                || m.get("additionalProperties")
                    .is_some_and(|v| v != &Value::Bool(false))
            {
                return Err(RegistryError::InvalidSchema);
            }
            if !m.contains_key("properties") {
                m.insert("properties".into(), json!({}));
            }
            let p = m
                .get_mut("properties")
                .and_then(Value::as_object_mut)
                .ok_or(RegistryError::InvalidSchema)?;
            if p.len() > 64 {
                return Err(RegistryError::InvalidSchema);
            }
            for (name, child) in p.iter_mut() {
                if !valid_name(name) {
                    return Err(RegistryError::InvalidSchema);
                }
                sanitize_node(child, depth + 1)?;
            }
            if let Some(r) = m.get("required") {
                let required = r.as_array().ok_or(RegistryError::InvalidSchema)?;
                let props = m["properties"]
                    .as_object()
                    .ok_or(RegistryError::InvalidSchema)?;
                let mut seen = BTreeSet::new();
                for name in required {
                    let s = name.as_str().ok_or(RegistryError::InvalidSchema)?;
                    if !props.contains_key(s) || !seen.insert(s) {
                        return Err(RegistryError::InvalidSchema);
                    }
                }
            }
            m.insert("additionalProperties".into(), Value::Bool(false));
        }
        "array" => {
            if m.contains_key("properties")
                || m.contains_key("required")
                || m.contains_key("additionalProperties")
                || m.contains_key("enum")
            {
                return Err(RegistryError::InvalidSchema);
            }
            sanitize_node(
                m.get_mut("items").ok_or(RegistryError::InvalidSchema)?,
                depth + 1,
            )?;
        }
        "string" | "integer" | "number" | "boolean" | "null" => {
            if m.contains_key("properties")
                || m.contains_key("required")
                || m.contains_key("additionalProperties")
                || m.contains_key("items")
            {
                return Err(RegistryError::InvalidSchema);
            }
            if let Some(e) = m.get("enum").and_then(Value::as_array)
                && e.iter().any(|x| !matches_type(&kind, x))
            {
                return Err(RegistryError::InvalidSchema);
            }
        }
        _ => return Err(RegistryError::InvalidSchema),
    }
    Ok(())
}
fn matches_type(kind: &str, v: &Value) -> bool {
    match kind {
        "object" => v.is_object(),
        "array" => v.is_array(),
        "string" => v.is_string(),
        "integer" => v.is_i64() || v.is_u64(),
        "number" => v.is_number(),
        "boolean" => v.is_boolean(),
        "null" => v.is_null(),
        _ => false,
    }
}
fn validate_value(schema: &Value, value: &Value, depth: usize) -> bool {
    if depth > MAX_DEPTH {
        return false;
    }
    let Some(kind) = schema["type"].as_str() else {
        return false;
    };
    if !matches_type(kind, value) {
        return false;
    }
    if let Some(choices) = schema.get("enum").and_then(Value::as_array)
        && !choices.contains(value)
    {
        return false;
    }
    match kind {
        "object" => {
            let Some(obj) = value.as_object() else {
                return false;
            };
            let Some(props) = schema["properties"].as_object() else {
                return false;
            };
            if obj.len() > 64
                || obj.iter().any(|(k, v)| {
                    props
                        .get(k)
                        .is_none_or(|s| !validate_value(s, v, depth + 1))
                })
            {
                return false;
            }
            schema
                .get("required")
                .and_then(Value::as_array)
                .is_none_or(|r| {
                    r.iter()
                        .all(|k| k.as_str().is_some_and(|key| obj.contains_key(key)))
                })
        }
        "array" => value.as_array().is_some_and(|a| {
            a.len() <= 1024
                && a.iter()
                    .all(|x| validate_value(&schema["items"], x, depth + 1))
        }),
        "string" => value.as_str().is_some_and(|s| s.len() <= 65_536),
        _ => true,
    }
}

/// Sanitized tool, scoped to a server within a session.
#[derive(Clone)]
pub struct ToolDescriptor {
    pub name: String,
    pub input_schema: Value,
}

/// Build a correlated `tools/list` request.
#[must_use]
pub fn tools_list_request(id: u64, cursor: Option<&str>) -> Value {
    let params = cursor.map_or_else(|| json!({}), |c| json!({"cursor":c}));
    json!({"jsonrpc":"2.0","id":id,"method":"tools/list","params":params})
}
/// Build a correlated `resources/list` request.
#[must_use]
pub fn resources_list_request(id: u64, cursor: Option<&str>) -> Value {
    let params = cursor.map_or_else(|| json!({}), |c| json!({"cursor":c}));
    json!({"jsonrpc":"2.0","id":id,"method":"resources/list","params":params})
}
/// Build a `tools/call` envelope; registry's `call_tool` must validate before sending.
#[must_use]
pub fn tools_call_request(id: u64, name: &str, arguments: &Value) -> Value {
    json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":{"name":name,"arguments":arguments}})
}

/// Build a JSON-RPC success response, for hosts implementing a server-side boundary.
#[must_use]
pub fn rpc_success_response(id: u64, result: &Value) -> Value {
    json!({"jsonrpc":"2.0", "id":id, "result":result})
}

/// Build a JSON-RPC error response with a bounded, non-sensitive message.
///
/// # Errors
/// Empty, overlong or control-character-containing messages are rejected.
pub fn rpc_error_response(id: u64, code: i64, message: &str) -> Result<Value, RegistryError> {
    if message.is_empty() || message.len() > 512 || message.chars().any(char::is_control) {
        return Err(RegistryError::InvalidRpc);
    }
    Ok(json!({"jsonrpc":"2.0", "id":id, "error":{"code":code,"message":message}}))
}

/// Enforce response version, exact numeric ID, and exclusive result/error.
///
/// # Errors
/// Invalid, mismatched or remote-error responses are rejected.
pub fn checked_response(response: &Value, id: u64) -> Result<Value, RegistryError> {
    if !json_size(response, MAX_JSON)
        || response.get("jsonrpc").and_then(Value::as_str) != Some("2.0")
        || response.get("id").and_then(Value::as_u64) != Some(id)
        || !response.is_object()
    {
        return Err(RegistryError::InvalidRpc);
    }
    match (response.get("result"), response.get("error")) {
        (Some(result), None) => Ok(result.clone()),
        (None, Some(err))
            if err.is_object()
                && err.get("code").and_then(Value::as_i64).is_some()
                && err.get("message").and_then(Value::as_str).is_some() =>
        {
            Err(RegistryError::RemoteError)
        }
        _ => Err(RegistryError::InvalidRpc),
    }
}

/// Transport must complete MCP initialize/initialized before requests, bound all I/O, pin remote
/// connections to `ApprovedEndpoint` IPs, reject redirects/proxies, and isolate handles per session.
/// It must not automatically replay side-effecting tool calls.
#[async_trait]
pub trait McpTransport: Send + Sync {
    /// Host monotonic milliseconds, using the same epoch as each `now` argument.
    fn monotonic_ms(&self) -> u64;
    /// Exchange one request over an already initialized MCP connection for this exact session/server.
    async fn exchange(
        &self,
        session: &str,
        server: &str,
        endpoint: &ApprovedEndpoint,
        request: Value,
    ) -> Result<Value, RegistryError>;
}
#[derive(Default)]
struct Breaker {
    failures: u32,
    open_until_ms: u64,
}
impl Breaker {
    fn allow(&self, now: u64) -> bool {
        now >= self.open_until_ms
    }
    fn failure(&mut self, now: u64) {
        self.failures = self.failures.saturating_add(1);
        if self.failures >= 3 {
            let shift = (self.failures - 3).min(6);
            let delay = (1000u64 << shift).min(60_000);
            self.open_until_ms = now.saturating_add(delay);
        }
    }
    fn success(&mut self) {
        self.failures = 0;
        self.open_until_ms = 0;
    }
}
struct Server {
    endpoint: ApprovedEndpoint,
    tools: BTreeMap<String, ToolDescriptor>,
    breaker: Breaker,
}

/// Session-indexed state; the host must authenticate session ownership and serialize access.
#[derive(Default)]
pub struct SessionMcpRegistry {
    sessions: BTreeMap<String, BTreeMap<String, Server>>,
    next_id: u64,
}
impl SessionMcpRegistry {
    /// Runtime registration. Session IDs and `resolved_ips` must come from trusted host logic.
    ///
    /// # Errors
    /// Invalid identity/endpoint, policy violation, duplicate server or quota exhaustion.
    pub fn register(
        &mut self,
        session: &str,
        server: &str,
        endpoint: EndpointConfig,
        policy: &AdminPolicy,
    ) -> Result<(), RegistryError> {
        if !valid_name(session) || !valid_name(server) {
            return Err(RegistryError::InvalidId);
        }
        if !self.sessions.contains_key(session) && self.sessions.len() >= MAX_SESSIONS {
            return Err(RegistryError::Capacity);
        }
        if let Some(map) = self.sessions.get(session) {
            if map.contains_key(server) {
                return Err(RegistryError::Duplicate);
            }
            if map.len() >= MAX_SERVERS {
                return Err(RegistryError::Capacity);
            }
        }
        let endpoint = make_endpoint(endpoint, policy)?;
        self.sessions.entry(session.into()).or_default().insert(
            server.into(),
            Server {
                endpoint,
                tools: BTreeMap::new(),
                breaker: Breaker::default(),
            },
        );
        Ok(())
    }
    /// Remove server and its tool cache. The host must also close transport resources.
    ///
    /// # Errors
    /// Server/session is absent.
    pub fn deregister(&mut self, session: &str, server: &str) -> Result<(), RegistryError> {
        let map = self
            .sessions
            .get_mut(session)
            .ok_or(RegistryError::NotFound)?;
        if map.remove(server).is_none() {
            return Err(RegistryError::NotFound);
        }
        if map.is_empty() {
            self.sessions.remove(session);
        }
        Ok(())
    }
    fn server(&self, session: &str, server: &str) -> Result<&Server, RegistryError> {
        self.sessions
            .get(session)
            .and_then(|m| m.get(server))
            .ok_or(RegistryError::NotFound)
    }
    fn server_mut(&mut self, session: &str, server: &str) -> Result<&mut Server, RegistryError> {
        self.sessions
            .get_mut(session)
            .and_then(|m| m.get_mut(server))
            .ok_or(RegistryError::NotFound)
    }
    /// Return only this session/server's sanitized tool snapshot.
    ///
    /// # Errors
    /// The server does not exist in this session.
    pub fn tools(&self, session: &str, server: &str) -> Result<Vec<ToolDescriptor>, RegistryError> {
        Ok(self
            .server(session, server)?
            .tools
            .values()
            .cloned()
            .collect())
    }
    async fn rpc<T: McpTransport>(
        &mut self,
        transport: &T,
        session: &str,
        server: &str,
        now: u64,
        method: &str,
        params: Value,
    ) -> Result<Value, RegistryError> {
        let now = now.max(transport.monotonic_ms());
        let endpoint = {
            let entry = self.server(session, server)?;
            if !entry.breaker.allow(now) {
                return Err(RegistryError::CircuitOpen);
            }
            entry.endpoint.clone()
        };
        self.next_id = self.next_id.checked_add(1).ok_or(RegistryError::Capacity)?;
        let id = self.next_id;
        let request = json!({"jsonrpc":"2.0","id":id,"method":method,"params":params});
        if !json_size(&request, MAX_JSON) {
            return Err(RegistryError::InvalidArguments);
        }
        let result = transport
            .exchange(session, server, &endpoint, request)
            .await
            .map_err(|_| RegistryError::Transport)
            .and_then(|v| checked_response(&v, id));
        let completed_at = now.max(transport.monotonic_ms());
        let breaker = &mut self.server_mut(session, server)?.breaker;
        if result.is_err() {
            breaker.failure(completed_at);
        }
        result
    }
    /// Fetch every tools/list page; on any failure the old cache remains evicted.
    ///
    /// # Errors
    /// Circuit, transport, malformed discovery, unsupported schema or pagination limits.
    pub async fn refresh_tools<T: McpTransport>(
        &mut self,
        transport: &T,
        session: &str,
        server: &str,
        now: u64,
    ) -> Result<usize, RegistryError> {
        self.server_mut(session, server)?.tools.clear();
        let result = self.refresh_inner(transport, session, server, now).await;
        let completed_at = now.max(transport.monotonic_ms());
        let breaker = &mut self.server_mut(session, server)?.breaker;
        match &result {
            Ok(_) => breaker.success(),
            Err(RegistryError::InvalidDiscovery | RegistryError::InvalidSchema) => {
                breaker.failure(completed_at);
            }
            _ => {}
        }
        result
    }
    async fn refresh_inner<T: McpTransport>(
        &mut self,
        transport: &T,
        session: &str,
        server: &str,
        now: u64,
    ) -> Result<usize, RegistryError> {
        let mut pending = BTreeMap::new();
        let mut cursor = None::<String>;
        let mut seen = BTreeSet::new();
        for _ in 0..MAX_PAGES {
            let params = cursor
                .as_ref()
                .map_or_else(|| json!({}), |c| json!({"cursor":c}));
            let result = self
                .rpc(transport, session, server, now, "tools/list", params)
                .await?;
            let list = result
                .get("tools")
                .and_then(Value::as_array)
                .ok_or(RegistryError::InvalidDiscovery)?;
            for tool in list {
                let name = tool
                    .get("name")
                    .and_then(Value::as_str)
                    .filter(|s| valid_name(s))
                    .ok_or(RegistryError::InvalidDiscovery)?;
                let schema = sanitize_schema(
                    tool.get("inputSchema")
                        .ok_or(RegistryError::InvalidSchema)?,
                )?;
                if pending.len() >= MAX_TOOLS || pending.contains_key(name) {
                    return Err(RegistryError::InvalidDiscovery);
                }
                pending.insert(
                    name.to_owned(),
                    ToolDescriptor {
                        name: name.to_owned(),
                        input_schema: schema,
                    },
                );
            }
            match result.get("nextCursor") {
                None | Some(Value::Null) => {
                    let n = pending.len();
                    self.server_mut(session, server)?.tools = pending;
                    return Ok(n);
                }
                Some(Value::String(next))
                    if !next.is_empty() && next.len() <= 1024 && seen.insert(next.clone()) =>
                {
                    cursor = Some(next.clone());
                }
                _ => return Err(RegistryError::InvalidDiscovery),
            }
        }
        Err(RegistryError::InvalidDiscovery)
    }
    /// Validate arguments against the cached schema, then invoke once without automatic replay.
    ///
    /// # Errors
    /// Missing tool, invalid arguments, open circuit, transport or JSON-RPC failure.
    pub async fn call_tool<T: McpTransport>(
        &mut self,
        transport: &T,
        session: &str,
        server: &str,
        name: &str,
        args: Value,
        now: u64,
    ) -> Result<Value, RegistryError> {
        let tool = self
            .server(session, server)?
            .tools
            .get(name)
            .ok_or(RegistryError::NotFound)?;
        if !json_size(&args, MAX_JSON) || !validate_value(&tool.input_schema, &args, 0) {
            return Err(RegistryError::InvalidArguments);
        }
        let result = self
            .rpc(
                transport,
                session,
                server,
                now,
                "tools/call",
                json!({"name":name,"arguments":args}),
            )
            .await?;
        if !result.is_object() {
            self.server_mut(session, server)?
                .breaker
                .failure(now.max(transport.monotonic_ms()));
            return Err(RegistryError::InvalidRpc);
        }
        self.server_mut(session, server)?.breaker.success();
        Ok(result)
    }
    /// List one page of resources. Validate resource URIs separately before fetching them.
    ///
    /// # Errors
    /// Missing server, oversized cursor, circuit, transport or JSON-RPC failure.
    pub async fn list_resources<T: McpTransport>(
        &mut self,
        transport: &T,
        session: &str,
        server: &str,
        cursor: Option<&str>,
        now: u64,
    ) -> Result<Value, RegistryError> {
        if cursor.is_some_and(|c| c.len() > 1024) {
            return Err(RegistryError::InvalidArguments);
        }
        let params = cursor.map_or_else(|| json!({}), |c| json!({"cursor":c}));
        let result = self
            .rpc(transport, session, server, now, "resources/list", params)
            .await?;
        if !result.get("resources").is_some_and(Value::is_array) {
            self.server_mut(session, server)?
                .breaker
                .failure(now.max(transport.monotonic_ms()));
            return Err(RegistryError::InvalidRpc);
        }
        self.server_mut(session, server)?.breaker.success();
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};
    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }
    fn remote(url: &str, ips: &[&str]) -> EndpointConfig {
        EndpointConfig::HttpSse {
            url: url.into(),
            resolved_ips: ips.iter().map(|x| ip(x)).collect(),
        }
    }
    fn schema() -> Value {
        json!({"type":"object","properties":{"name":{"type":"string"},"n":{"type":"integer"}},"required":["name"]})
    }
    struct Fake {
        count: AtomicUsize,
        failures: usize,
        list: Value,
        requests: Mutex<Vec<Value>>,
    }
    impl Fake {
        fn new(failures: usize) -> Self {
            Self {
                count: AtomicUsize::new(0),
                failures,
                list: json!({"tools":[{"name":"echo","inputSchema":schema()}]}),
                requests: Mutex::new(vec![]),
            }
        }
    }
    #[async_trait]
    impl McpTransport for Fake {
        fn monotonic_ms(&self) -> u64 {
            0
        }
        async fn exchange(
            &self,
            _: &str,
            _: &str,
            _: &ApprovedEndpoint,
            request: Value,
        ) -> Result<Value, RegistryError> {
            let n = self.count.fetch_add(1, Ordering::SeqCst);
            self.requests.lock().unwrap().push(request.clone());
            if n < self.failures {
                return Err(RegistryError::Transport);
            }
            let result = match request["method"].as_str() {
                Some("tools/list") => self.list.clone(),
                Some("resources/list") => json!({"resources":[]}),
                _ => json!({"content":[{"type":"text","text":"ok"}]}),
            };
            Ok(json!({"jsonrpc":"2.0","id":request["id"],"result":result}))
        }
    }
    fn registry() -> SessionMcpRegistry {
        let mut r = SessionMcpRegistry::default();
        r.register(
            "s1",
            "a",
            remote("https://example.com/sse", &["8.8.8.8"]),
            &AdminPolicy::default(),
        )
        .unwrap();
        r
    }
    #[test]
    fn block_private_and_mixed_dns() {
        for host in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.2",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "::1",
            "fc00::1",
            "fe80::1",
            "::ffff:127.0.0.1",
            "64:ff9b::a00:1",
            "2002:0a00:0001::",
        ] {
            assert!(
                matches!(
                    make_endpoint(
                        remote("https://example.com", &[host]),
                        &AdminPolicy::default()
                    ),
                    Err(RegistryError::BlockedAddress)
                ),
                "{host}"
            );
        }
        assert!(matches!(
            make_endpoint(
                remote("https://example.com", &["8.8.8.8", "10.0.0.1"]),
                &AdminPolicy::default()
            ),
            Err(RegistryError::BlockedAddress)
        ));
    }
    #[test]
    fn admin_explicit_ip_exception_and_literal_mismatch() {
        let mut p = AdminPolicy::default();
        p.allowed_private_ips.insert(ip("127.0.0.1"));
        assert!(make_endpoint(remote("http://127.0.0.1:8000/sse", &["127.0.0.1"]), &p).is_ok());
        assert!(matches!(
            make_endpoint(remote("http://127.0.0.1", &["8.8.8.8"]), &p),
            Err(RegistryError::BlockedAddress)
        ));
        assert!(matches!(
            make_endpoint(remote("http://10.0.0.1", &["10.0.0.1"]), &p),
            Err(RegistryError::BlockedAddress)
        ));
    }
    #[test]
    fn reject_credentials_empty_dns_and_unapproved_stdio() {
        assert!(
            make_endpoint(
                remote("https://u:p@example.com", &["8.8.8.8"]),
                &AdminPolicy::default()
            )
            .is_err()
        );
        assert!(
            make_endpoint(remote("https://example.com", &[]), &AdminPolicy::default()).is_err()
        );
        let d = StdioDescriptor {
            program: "/bin/cat".into(),
            args: vec![],
        };
        assert!(matches!(
            make_endpoint(EndpointConfig::Stdio(d.clone()), &AdminPolicy::default()),
            Err(RegistryError::NotApproved)
        ));
        let mut p = AdminPolicy::default();
        p.allowed_stdio.insert(d.clone());
        assert!(make_endpoint(EndpointConfig::Stdio(d), &p).is_ok());
    }
    #[test]
    fn schema_fails_closed_and_arguments_are_checked() {
        assert!(sanitize_schema(&json!({"type":"object","$ref":"https://bad"})).is_err());
        assert!(
            sanitize_schema(
                &json!({"type":"object","properties":{"x":{"type":"string","pattern":".*"}}})
            )
            .is_err()
        );
        let s = sanitize_schema(&schema()).unwrap();
        assert_eq!(s["additionalProperties"], false);
        assert!(validate_value(&s, &json!({"name":"x","n":2}), 0));
        assert!(!validate_value(&s, &json!({"name":"x","extra":1}), 0));
        assert!(!validate_value(&s, &json!({"n":2}), 0));
        assert!(!validate_value(&s, &json!({"name":"x","n":"2"}), 0));
    }
    #[test]
    fn json_rpc_correlation_and_envelopes() {
        assert_eq!(tools_list_request(7, None)["method"], "tools/list");
        assert_eq!(
            resources_list_request(8, Some("c"))["params"]["cursor"],
            "c"
        );
        assert_eq!(tools_call_request(9, "echo", &json!({}))["id"], 9);
        assert!(checked_response(&rpc_success_response(7, &json!({})), 7).is_ok());
        assert_eq!(
            checked_response(&rpc_error_response(7, -32601, "not found").unwrap(), 7),
            Err(RegistryError::RemoteError)
        );
        assert!(rpc_error_response(7, -1, "bad\nmessage").is_err());
        assert!(checked_response(&json!({"jsonrpc":"2.0","id":7,"result":{}}), 7).is_ok());
        for v in [
            json!({"jsonrpc":"2.0","id":8,"result":{}}),
            json!({"jsonrpc":"1.0","id":7,"result":{}}),
            json!({"jsonrpc":"2.0","id":7,"result":{},"error":{}}),
            json!({"jsonrpc":"2.0","id":"7","result":{}}),
        ] {
            assert_eq!(checked_response(&v, 7), Err(RegistryError::InvalidRpc));
        }
        assert_eq!(
            checked_response(
                &json!({"jsonrpc":"2.0","id":7,"error":{"code":-32601,"message":"no"}}),
                7
            ),
            Err(RegistryError::RemoteError)
        );
    }
    #[tokio::test]
    async fn dynamic_discovery_call_and_eviction_are_session_scoped() {
        let mut r = registry();
        let t = Fake::new(0);
        r.register(
            "s2",
            "a",
            remote("https://example.com/sse", &["8.8.8.8"]),
            &AdminPolicy::default(),
        )
        .unwrap();
        assert_eq!(r.refresh_tools(&t, "s1", "a", 0).await.unwrap(), 1);
        assert_eq!(r.tools("s1", "a").unwrap().len(), 1);
        assert!(r.tools("s2", "a").unwrap().is_empty());
        assert!(
            r.call_tool(&t, "s1", "a", "echo", json!({"name":"x"}), 1)
                .await
                .is_ok()
        );
        let n = t.count.load(Ordering::SeqCst);
        assert_eq!(
            r.call_tool(&t, "s1", "a", "echo", json!({"name":"x","bad":1}), 1)
                .await,
            Err(RegistryError::InvalidArguments)
        );
        assert_eq!(t.count.load(Ordering::SeqCst), n);
        r.deregister("s1", "a").unwrap();
        assert!(matches!(r.tools("s1", "a"), Err(RegistryError::NotFound)));
        assert!(r.tools("s2", "a").is_ok());
    }
    #[tokio::test]
    async fn failure_breaker_trips_and_recovers_after_backoff() {
        let mut r = registry();
        let t = Fake::new(3);
        for _ in 0..3 {
            assert_eq!(
                r.list_resources(&t, "s1", "a", None, 0).await,
                Err(RegistryError::Transport)
            );
        }
        assert_eq!(
            r.list_resources(&t, "s1", "a", None, 999).await,
            Err(RegistryError::CircuitOpen)
        );
        assert_eq!(t.count.load(Ordering::SeqCst), 3);
        assert!(r.list_resources(&t, "s1", "a", None, 1000).await.is_ok());
        assert!(r.list_resources(&t, "s1", "a", None, 1000).await.is_ok());
    }
    #[tokio::test]
    async fn bad_discovery_evicts_previous_cache_and_trips() {
        let mut r = registry();
        let good = Fake::new(0);
        r.refresh_tools(&good, "s1", "a", 0).await.unwrap();
        let mut bad = Fake::new(0);
        bad.list = json!({"tools":[{"name":"bad","inputSchema":{"type":"object","$ref":"x"}}]});
        for _ in 0..3 {
            assert_eq!(
                r.refresh_tools(&bad, "s1", "a", 0).await,
                Err(RegistryError::InvalidSchema)
            );
        }
        assert!(r.tools("s1", "a").unwrap().is_empty());
        assert_eq!(
            r.refresh_tools(&bad, "s1", "a", 1).await,
            Err(RegistryError::CircuitOpen)
        );
    }
    #[tokio::test]
    async fn duplicate_and_unknown_sessions_rejected() {
        let mut r = registry();
        assert_eq!(
            r.register(
                "s1",
                "a",
                remote("https://example.com", &["8.8.8.8"]),
                &AdminPolicy::default()
            ),
            Err(RegistryError::Duplicate)
        );
        assert!(matches!(
            r.tools("other", "a"),
            Err(RegistryError::NotFound)
        ));
    }
    struct WrongId;
    #[async_trait]
    impl McpTransport for WrongId {
        fn monotonic_ms(&self) -> u64 {
            0
        }
        async fn exchange(
            &self,
            _: &str,
            _: &str,
            _: &ApprovedEndpoint,
            _: Value,
        ) -> Result<Value, RegistryError> {
            Ok(json!({"jsonrpc":"2.0","id":999,"result":{"resources":[]}}))
        }
    }
    #[tokio::test]
    async fn wrong_response_id_trips_breaker() {
        let mut r = registry();
        for _ in 0..3 {
            assert_eq!(
                r.list_resources(&WrongId, "s1", "a", None, 0).await,
                Err(RegistryError::InvalidRpc)
            );
        }
        assert_eq!(
            r.list_resources(&WrongId, "s1", "a", None, 1).await,
            Err(RegistryError::CircuitOpen)
        );
    }
    #[tokio::test]
    async fn repeated_discovery_cursor_does_not_publish_partial_results() {
        let mut r = registry();
        let mut t = Fake::new(0);
        t.list = json!({"tools":[],"nextCursor":"same"});
        assert_eq!(
            r.refresh_tools(&t, "s1", "a", 0).await,
            Err(RegistryError::InvalidDiscovery)
        );
        assert_eq!(t.count.load(Ordering::SeqCst), 2);
        assert!(r.tools("s1", "a").unwrap().is_empty());
    }
    struct Delayed;
    #[async_trait]
    impl McpTransport for Delayed {
        fn monotonic_ms(&self) -> u64 {
            60_000
        }
        async fn exchange(
            &self,
            _: &str,
            _: &str,
            _: &ApprovedEndpoint,
            _: Value,
        ) -> Result<Value, RegistryError> {
            Err(RegistryError::Transport)
        }
    }
    #[tokio::test]
    async fn backoff_starts_at_failure_time_not_stale_caller_time() {
        let mut r = registry();
        for _ in 0..3 {
            assert_eq!(
                r.list_resources(&Delayed, "s1", "a", None, 0).await,
                Err(RegistryError::Transport)
            );
        }
        assert_eq!(
            r.list_resources(&Delayed, "s1", "a", None, 60_999).await,
            Err(RegistryError::CircuitOpen)
        );
    }
    struct Pages;
    #[async_trait]
    impl McpTransport for Pages {
        fn monotonic_ms(&self) -> u64 {
            0
        }
        async fn exchange(
            &self,
            _: &str,
            _: &str,
            _: &ApprovedEndpoint,
            request: Value,
        ) -> Result<Value, RegistryError> {
            let result = if request.pointer("/params/cursor").is_none() {
                json!({"tools":[{"name":"a","inputSchema":{"type":"object"}}],"nextCursor":"next"})
            } else {
                json!({"tools":[{"name":"b","inputSchema":{"type":"object"}}]})
            };
            Ok(json!({"jsonrpc":"2.0","id":request["id"],"result":result}))
        }
    }
    #[tokio::test]
    async fn discovery_collects_multiple_pages_atomically() {
        let mut r = registry();
        assert_eq!(r.refresh_tools(&Pages, "s1", "a", 0).await.unwrap(), 2);
        let names: Vec<String> = r
            .tools("s1", "a")
            .unwrap()
            .into_iter()
            .map(|t| t.name)
            .collect();
        assert_eq!(names, vec!["a", "b"]);
    }
    #[test]
    fn stdio_requires_exact_approved_argument_vector() {
        let spec = StdioDescriptor {
            program: "/usr/bin/tool".into(),
            args: vec!["--safe".into()],
        };
        let mut policy = AdminPolicy::default();
        policy.allowed_stdio.insert(spec.clone());
        let mut changed = spec;
        changed.args.push("--unsafe".into());
        assert!(matches!(
            make_endpoint(EndpointConfig::Stdio(changed), &policy),
            Err(RegistryError::NotApproved)
        ));
    }
}
