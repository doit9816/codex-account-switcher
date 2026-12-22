//! Deep link import for CodexSwitcher.
//!
//! Accepts two schemes that share the CC Switch v1 query layout:
//! - `codexswitcher://v1/import?...` (native)
//! - `ccswitch://v1/import?...` (CC Switch compatible, Codex providers only)

use crate::routing_protocol;
use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD};
use base64::Engine;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use toml_edit::DocumentMut;
use url::Url;

const NATIVE_SCHEME: &str = "codexswitcher";
const CCSWITCH_SCHEME: &str = "ccswitch";
const DEFAULT_CODEX_MODEL: &str = "gpt-5-codex";
const DEFAULT_API_BASE_URL: &str = "https://api.openai.com/v1";
const REJECTED_CODEX_TABLE_KEYS: [&str; 4] = ["auth", "aws", "gateway_oauth", "env_http_headers"];

static PENDING_DEEPLINK: Mutex<Option<PendingDeepLinkEntry>> = Mutex::new(None);
static NEXT_PENDING_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone)]
pub(crate) struct DeepLinkImportRequest {
    pub protocol: String,
    pub resource: String,
    pub name: String,
    pub endpoint: String,
    pub api_key: String,
    pub model: String,
    pub wire_api: String,
    pub notes: Option<String>,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DeepLinkPreview {
    pub protocol: String,
    pub resource: String,
    pub name: String,
    pub endpoint: String,
    pub model: String,
    pub wire_api: String,
    pub api_key_masked: String,
    pub notes: Option<String>,
    pub enabled: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum PendingDeepLink {
    Import { preview: DeepLinkPreview },
    Error { error: String },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PendingDeepLinkView {
    pub id: u64,
    pub link: PendingDeepLink,
}

#[derive(Debug, Clone)]
struct PendingDeepLinkEntry {
    id: u64,
    request: Option<DeepLinkImportRequest>,
    view: PendingDeepLinkView,
}

pub(crate) fn is_deeplink_url(value: &str) -> bool {
    let trimmed = trim_arg(value);
    trimmed.starts_with("codexswitcher://") || trimmed.starts_with("ccswitch://")
}

pub(crate) fn redact_deeplink_url(url_str: &str) -> String {
    let Ok(mut url) = Url::parse(trim_arg(url_str)) else {
        return "<invalid-deeplink>".to_string();
    };
    let pairs: Vec<(String, String)> = url
        .query_pairs()
        .map(|(key, value)| {
            let lowered = key.to_ascii_lowercase();
            if matches!(
                lowered.as_str(),
                "apikey"
                    | "api_key"
                    | "usagescript"
                    | "usageapikey"
                    | "usageaccesstoken"
                    | "config"
            ) {
                (key.into_owned(), "[redacted]".to_string())
            } else {
                (key.into_owned(), value.into_owned())
            }
        })
        .collect();
    url.set_query(None);
    if pairs.is_empty() {
        return url.to_string();
    }
    let query = pairs
        .into_iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>()
        .join("&");
    format!("{url}?{query}")
}

pub(crate) fn parse_deeplink_url(url_str: &str) -> Result<DeepLinkImportRequest, String> {
    let url = Url::parse(trim_arg(url_str)).map_err(|error| format!("导入链接无效：{error}"))?;
    let scheme = url.scheme();
    if scheme != NATIVE_SCHEME && scheme != CCSWITCH_SCHEME {
        return Err(format!("不支持的协议：{scheme}"));
    }
    let version = url
        .host_str()
        .ok_or_else(|| "导入链接缺少版本号".to_string())?;
    if version != "v1" {
        return Err(format!("不支持的协议版本：{version}"));
    }
    if url.path() != "/import" {
        return Err("导入链接路径必须是 /import".to_string());
    }
    if url.query().is_some_and(|query| query.len() > 32_000) {
        return Err("导入链接过长".to_string());
    }

    let params: HashMap<String, String> = url.query_pairs().into_owned().collect();
    if params.contains_key("configUrl") {
        return Err("暂不支持 configUrl，请改用内联 config".to_string());
    }

    let resource = params
        .get("resource")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| {
            if scheme == NATIVE_SCHEME {
                "provider".to_string()
            } else {
                String::new()
            }
        });
    if resource.is_empty() {
        return Err("缺少 resource 参数".to_string());
    }
    if resource != "provider" {
        return Err(format!(
            "CodexSwitcher 目前只支持导入 API Provider，收到的类型是 {resource}"
        ));
    }

    let app = params
        .get("app")
        .map(|value| value.trim().to_ascii_lowercase())
        .filter(|value| !value.is_empty());
    match (scheme, app.as_deref()) {
        (CCSWITCH_SCHEME, Some("codex")) => {}
        (CCSWITCH_SCHEME, Some(other)) => {
            return Err(format!(
                "这条 CC Switch 链接面向 {other}，CodexSwitcher 只导入 Codex 供应商"
            ));
        }
        (CCSWITCH_SCHEME, None) => {
            return Err("CC Switch 供应商链接缺少 app=codex".to_string());
        }
        (_, Some("codex") | None) => {}
        (_, Some(other)) => {
            return Err(format!(
                "CodexSwitcher 只导入 Codex 供应商，收到的 app 是 {other}"
            ));
        }
    }

    let name = first_nonempty(&params, &["name", "alias"]).unwrap_or_default();
    let mut endpoint =
        first_nonempty(&params, &["endpoint", "baseUrl", "base_url"]).unwrap_or_default();
    if let Some((primary, _)) = endpoint.split_once(',') {
        endpoint = primary.trim().to_string();
    }
    let mut api_key = first_nonempty(&params, &["apiKey", "api_key"]).unwrap_or_default();
    let mut model = first_nonempty(&params, &["model"]).unwrap_or_default();
    let mut wire_api = first_nonempty(&params, &["apiFormat", "wireApi", "wire_api"]);
    let notes = first_nonempty(&params, &["notes", "note"]);
    let enabled = params
        .get("enabled")
        .and_then(|value| parse_bool(value))
        .unwrap_or(false);

    if let Some(config_raw) = params
        .get("config")
        .map(String::as_str)
        .filter(|value| !value.is_empty())
    {
        merge_codex_config(
            config_raw,
            params.get("configFormat").map(String::as_str),
            &mut endpoint,
            &mut api_key,
            &mut model,
            &mut wire_api,
        )?;
    }

    if name.trim().is_empty() {
        return Err("缺少供应商名称".to_string());
    }
    if api_key.trim().is_empty() {
        return Err("缺少 API Key".to_string());
    }
    if endpoint.trim().is_empty() {
        endpoint = DEFAULT_API_BASE_URL.to_string();
    }
    validate_http_url(&endpoint, "endpoint")?;
    if model.trim().is_empty() {
        model = DEFAULT_CODEX_MODEL.to_string();
    }
    let wire_api = normalize_link_wire_api(wire_api.as_deref())?;

    Ok(DeepLinkImportRequest {
        protocol: scheme.to_string(),
        resource,
        name: name.trim().to_string(),
        endpoint: endpoint.trim().trim_end_matches('/').to_string(),
        api_key: api_key.trim().to_string(),
        model: model.trim().to_string(),
        wire_api,
        notes: notes
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty()),
        enabled,
    })
}

pub(crate) fn preview_from_request(request: &DeepLinkImportRequest) -> DeepLinkPreview {
    DeepLinkPreview {
        protocol: request.protocol.clone(),
        resource: request.resource.clone(),
        name: request.name.clone(),
        endpoint: request.endpoint.clone(),
        model: request.model.clone(),
        wire_api: request.wire_api.clone(),
        api_key_masked: mask_secret(&request.api_key),
        notes: request.notes.clone(),
        enabled: request.enabled,
        warnings: collect_warnings(&request.endpoint),
    }
}

pub(crate) fn set_pending_from_url(url_str: &str) -> PendingDeepLinkView {
    let id = NEXT_PENDING_ID.fetch_add(1, Ordering::Relaxed);
    let (request, link) = match parse_deeplink_url(url_str) {
        Ok(parsed) => {
            let preview = preview_from_request(&parsed);
            (Some(parsed), PendingDeepLink::Import { preview })
        }
        Err(error) => (None, PendingDeepLink::Error { error }),
    };
    let view = PendingDeepLinkView { id, link };
    *pending_slot() = Some(PendingDeepLinkEntry {
        id,
        request,
        view: view.clone(),
    });
    view
}

pub(crate) fn peek_pending_deeplink() -> Option<PendingDeepLinkView> {
    pending_slot().as_ref().map(|entry| entry.view.clone())
}

pub(crate) fn pending_import(id: u64) -> Result<DeepLinkImportRequest, String> {
    let slot = pending_slot();
    let Some(entry) = slot.as_ref() else {
        return Err("没有待确认的导入链接".to_string());
    };
    if entry.id != id {
        return Err("导入链接已更新，请重新确认".to_string());
    }
    entry
        .request
        .clone()
        .ok_or_else(|| "这条导入链接无法使用".to_string())
}

pub(crate) fn ack_pending_deeplink(id: u64) {
    let mut slot = pending_slot();
    if slot.as_ref().is_some_and(|entry| entry.id == id) {
        *slot = None;
    }
}

fn pending_slot() -> std::sync::MutexGuard<'static, Option<PendingDeepLinkEntry>> {
    PENDING_DEEPLINK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn merge_codex_config(
    config_raw: &str,
    config_format: Option<&str>,
    endpoint: &mut String,
    api_key: &mut String,
    model: &mut String,
    wire_api: &mut Option<String>,
) -> Result<(), String> {
    let decoded = decode_base64_param("config", config_raw)?;
    let text =
        String::from_utf8(decoded).map_err(|_| "config 不是有效的 UTF-8 文本".to_string())?;
    let format = config_format.unwrap_or("").trim().to_ascii_lowercase();
    let (auth_key, toml_text) = if format == "toml" || looks_like_toml(&text) {
        (None, text)
    } else {
        decode_codex_config_payload(&text)?
    };

    if api_key.trim().is_empty() {
        if let Some(key) = auth_key {
            *api_key = key;
        }
    }

    if toml_text.trim().is_empty() {
        return Ok(());
    }

    let document = toml_text
        .parse::<DocumentMut>()
        .map_err(|error| format!("Codex config 解析失败：{error}"))?;
    let table = selected_codex_provider_table(&document)?;
    if let Some(table) = table {
        if let Some(key) = REJECTED_CODEX_TABLE_KEYS
            .iter()
            .find(|key| table.get(key).is_some())
        {
            return Err(format!("链接里的 Codex 配置包含 {key}，不能从网页导入"));
        }
        let declares_env_key = table.get("env_key").is_some();
        if api_key.trim().is_empty() {
            if let Some(token) = table
                .get("experimental_bearer_token")
                .and_then(|item| item.as_str())
                .map(str::trim)
                .filter(|value| !value.is_empty())
            {
                *api_key = token.to_string();
            }
        }
        if api_key.trim().is_empty() && declares_env_key {
            return Err("这条链接通过 env_key 间接提供 API Key，不能从网页导入".to_string());
        }
        if endpoint.trim().is_empty() {
            if let Some(base_url) = table
                .get("base_url")
                .and_then(|item| item.as_str())
                .map(str::trim)
                .filter(|value| !value.is_empty())
            {
                *endpoint = base_url.to_string();
            }
        }
        if wire_api.is_none() {
            if let Some(value) = table
                .get("wire_api")
                .and_then(|item| item.as_str())
                .map(str::trim)
                .filter(|value| !value.is_empty())
            {
                *wire_api = Some(value.to_string());
            }
        }
    }
    if model.trim().is_empty() {
        if let Some(value) = document
            .get("model")
            .and_then(|item| item.as_str())
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            *model = value.to_string();
        }
    }
    Ok(())
}

fn decode_codex_config_payload(text: &str) -> Result<(Option<String>, String), String> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|error| format!("config JSON 解析失败：{error}"))?;
    let auth_key = value
        .get("auth")
        .and_then(|auth| auth.get("OPENAI_API_KEY"))
        .and_then(|key| key.as_str())
        .map(str::trim)
        .filter(|key| !key.is_empty())
        .map(ToOwned::to_owned);
    if let Some(config) = value.get("config").and_then(|item| item.as_str()) {
        return Ok((auth_key, config.to_string()));
    }
    if value.get("auth").is_some() {
        return Ok((auth_key, String::new()));
    }
    Ok((auth_key, text.to_string()))
}

fn selected_codex_provider_table(
    document: &DocumentMut,
) -> Result<Option<&toml_edit::Table>, String> {
    let Some(providers) = document
        .get("model_providers")
        .and_then(|item| item.as_table())
    else {
        return Ok(None);
    };
    if let Some(selected) = document
        .get("model_provider")
        .and_then(|item| item.as_str())
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        return providers
            .get(selected)
            .and_then(|item| item.as_table())
            .map(Some)
            .ok_or_else(|| format!("config 里找不到供应商表 {selected}"));
    }
    let tables: Vec<&toml_edit::Table> = providers
        .iter()
        .filter_map(|(_, item)| item.as_table())
        .collect();
    match tables.as_slice() {
        [] => Ok(None),
        [table] => Ok(Some(*table)),
        _ => Err("config 里有多张供应商表，请写明 model_provider".to_string()),
    }
}

fn normalize_link_wire_api(value: Option<&str>) -> Result<String, String> {
    let raw = value.unwrap_or("").trim();
    if raw.is_empty() {
        return Ok(routing_protocol::default_wire_api());
    }
    if matches!(
        raw.to_ascii_lowercase().as_str(),
        "gemini_native" | "gemini-native" | "gemini"
    ) {
        return Err("CodexSwitcher 不支持 Gemini 原生接口格式".to_string());
    }
    routing_protocol::normalize_wire_api(raw)
}

fn collect_warnings(endpoint: &str) -> Vec<String> {
    let mut warnings = Vec::new();
    let Ok(url) = Url::parse(endpoint) else {
        return warnings;
    };
    if url.scheme() == "http" {
        warnings.push("httpEndpoint".to_string());
    }
    if let Some(host) = url.host_str() {
        let lowered = host.to_ascii_lowercase();
        if lowered == "localhost"
            || lowered == "127.0.0.1"
            || lowered == "::1"
            || lowered == "[::1]"
        {
            warnings.push("localhost".to_string());
        } else if is_private_host(&lowered) {
            warnings.push("privateNetwork".to_string());
        }
    }
    warnings
}

fn is_private_host(host: &str) -> bool {
    host.starts_with("10.")
        || host.starts_with("192.168.")
        || host.starts_with("169.254.")
        || host
            .strip_prefix("172.")
            .and_then(|rest| rest.split('.').next())
            .and_then(|octet| octet.parse::<u8>().ok())
            .is_some_and(|octet| (16..=31).contains(&octet))
}

fn validate_http_url(value: &str, field: &str) -> Result<(), String> {
    let url = Url::parse(value).map_err(|error| format!("{field} 不是有效地址：{error}"))?;
    match url.scheme() {
        "http" | "https" => Ok(()),
        other => Err(format!("{field} 只支持 http 或 https，收到的是 {other}")),
    }
}

fn decode_base64_param(field: &str, raw: &str) -> Result<Vec<u8>, String> {
    let trimmed = raw.trim_matches(|ch| ch == '\r' || ch == '\n');
    let mut candidates = Vec::new();
    if trimmed.contains(' ') {
        candidates.push(trimmed.replace(' ', "+"));
    }
    candidates.push(trimmed.to_string());
    let existing = candidates.clone();
    for candidate in existing {
        let remainder = candidate.len() % 4;
        if remainder != 0 {
            let mut padded = candidate;
            padded.extend(std::iter::repeat_n('=', 4 - remainder));
            candidates.push(padded);
        }
    }
    for candidate in candidates {
        for engine in [STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD] {
            if let Ok(bytes) = engine.decode(candidate.as_bytes()) {
                return Ok(bytes);
            }
        }
    }
    Err(format!("{field} 的 Base64 解码失败"))
}

fn first_nonempty(params: &HashMap<String, String>, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| {
        params
            .get(*key)
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
    })
}

fn parse_bool(value: &str) -> Option<bool> {
    match value.trim() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

fn looks_like_toml(text: &str) -> bool {
    let trimmed = text.trim_start();
    if trimmed.starts_with('{') {
        return false;
    }
    trimmed.starts_with("model")
        || trimmed.starts_with('[')
        || trimmed.contains("model_provider")
        || trimmed.contains("[model_providers.")
}

fn mask_secret(value: &str) -> String {
    let chars: Vec<char> = value.chars().collect();
    if chars.len() <= 8 {
        return "********".to_string();
    }
    format!(
        "{}****{}",
        chars.iter().take(3).collect::<String>(),
        chars.iter().rev().take(2).rev().collect::<String>()
    )
}

fn trim_arg(value: &str) -> &str {
    value.trim().trim_matches('"')
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    fn sample_ccswitch() -> String {
        "ccswitch://v1/import?resource=provider&app=codex&name=Demo%20API&endpoint=https%3A%2F%2Fapi.example.com%2Fv1&apiKey=sk-demo-secret-key&model=gpt-5.4".to_string()
    }

    fn sample_native() -> String {
        "codexswitcher://v1/import?name=Demo%20API&endpoint=https%3A%2F%2Fapi.example.com%2Fv1&apiKey=sk-demo-secret-key&model=gpt-5.4".to_string()
    }

    #[test]
    fn parses_ccswitch_codex_provider() {
        let request = parse_deeplink_url(&sample_ccswitch()).unwrap();
        assert_eq!(request.protocol, "ccswitch");
        assert_eq!(request.name, "Demo API");
        assert_eq!(request.endpoint, "https://api.example.com/v1");
        assert_eq!(request.api_key, "sk-demo-secret-key");
        assert_eq!(request.model, "gpt-5.4");
        assert_eq!(request.wire_api, "responses");
        assert!(!request.enabled);
    }

    #[test]
    fn parses_native_scheme_without_resource_or_app() {
        let request = parse_deeplink_url(
            "codexswitcher://v1/import?name=Native&baseUrl=https://api.example.com/v1&apiKey=sk-native-secret&apiFormat=openai_chat",
        )
        .unwrap();
        assert_eq!(request.protocol, "codexswitcher");
        assert_eq!(request.resource, "provider");
        assert_eq!(request.wire_api, "chat_completions");
        assert_eq!(request.model, DEFAULT_CODEX_MODEL);
    }

    #[test]
    fn rejects_ccswitch_links_for_other_apps() {
        let error = parse_deeplink_url(
            "ccswitch://v1/import?resource=provider&app=claude&name=Claude&endpoint=https://api.example.com&apiKey=sk-demo",
        )
        .unwrap_err();
        assert!(error.contains("claude"));
    }

    #[test]
    fn rejects_unsupported_resources() {
        let error = parse_deeplink_url("ccswitch://v1/import?resource=mcp&apps=codex&config=e30=")
            .unwrap_err();
        assert!(error.contains("mcp"));
    }

    #[test]
    fn merges_codex_toml_config_when_url_omits_endpoint() {
        let toml = r#"
model_provider = "demo"
model = "demo-coder"

[model_providers.demo]
name = "Demo"
base_url = "https://api.example.com/v1"
wire_api = "responses"
experimental_bearer_token = "sk-from-config"
"#;
        let config = STANDARD.encode(toml.as_bytes());
        let url = format!(
            "ccswitch://v1/import?resource=provider&app=codex&name=FromConfig&configFormat=toml&config={}",
            urlencoding::encode(&config)
        );
        let request = parse_deeplink_url(&url).unwrap();
        assert_eq!(request.endpoint, "https://api.example.com/v1");
        assert_eq!(request.api_key, "sk-from-config");
        assert_eq!(request.model, "demo-coder");
    }

    #[test]
    fn url_params_override_config_values() {
        let toml = r#"
model_provider = "demo"
model = "from-config"

[model_providers.demo]
base_url = "https://config.example.com/v1"
experimental_bearer_token = "sk-from-config"
"#;
        let config = STANDARD.encode(toml.as_bytes());
        let url = format!(
            "codexswitcher://v1/import?name=Override&endpoint=https://url.example.com/v1&apiKey=sk-from-url&model=from-url&configFormat=toml&config={}",
            urlencoding::encode(&config)
        );
        let request = parse_deeplink_url(&url).unwrap();
        assert_eq!(request.endpoint, "https://url.example.com/v1");
        assert_eq!(request.api_key, "sk-from-url");
        assert_eq!(request.model, "from-url");
    }

    #[test]
    fn rejects_env_key_without_inline_api_key() {
        let toml = r#"
model_provider = "demo"
[model_providers.demo]
base_url = "https://api.example.com/v1"
env_key = "OPENAI_API_KEY"
"#;
        let config = STANDARD.encode(toml.as_bytes());
        let url = format!(
            "ccswitch://v1/import?resource=provider&app=codex&name=EnvKey&configFormat=toml&config={}",
            urlencoding::encode(&config)
        );
        let error = parse_deeplink_url(&url).unwrap_err();
        assert!(error.contains("env_key"));
    }

    #[test]
    fn redacts_secrets_in_logged_urls() {
        let redacted = redact_deeplink_url(&sample_ccswitch());
        assert!(!redacted.contains("sk-demo-secret-key"));
        assert!(redacted.contains("apiKey=[redacted]"));
        assert!(redacted.contains("name=Demo API") || redacted.contains("name=Demo%20API"));
    }

    #[test]
    fn pending_preview_hides_raw_api_key() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let view = set_pending_from_url(&sample_ccswitch());
        match view.link {
            PendingDeepLink::Import { preview } => {
                assert_eq!(preview.api_key_masked, "sk-****ey");
                assert!(!preview.api_key_masked.contains("secret"));
            }
            PendingDeepLink::Error { error } => panic!("unexpected error: {error}"),
        }
        let taken = pending_import(view.id).unwrap();
        assert_eq!(taken.api_key, "sk-demo-secret-key");
        ack_pending_deeplink(view.id);
        assert!(peek_pending_deeplink().is_none());
    }

    #[test]
    fn stale_ack_does_not_clear_newer_link() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let first = set_pending_from_url(&sample_ccswitch());
        let second = set_pending_from_url(
            "codexswitcher://v1/import?name=Second&endpoint=https://api.example.com/v1&apiKey=sk-second-secret",
        );
        ack_pending_deeplink(first.id);
        let pending = peek_pending_deeplink().expect("newer link should remain");
        assert_eq!(pending.id, second.id);
        ack_pending_deeplink(second.id);
    }

    #[test]
    fn parses_native_full_provider_link() {
        let request = parse_deeplink_url(&sample_native()).unwrap();
        assert_eq!(request.protocol, "codexswitcher");
        assert_eq!(request.resource, "provider");
        assert_eq!(request.name, "Demo API");
        assert_eq!(request.endpoint, "https://api.example.com/v1");
        assert_eq!(request.model, "gpt-5.4");
        assert_eq!(request.wire_api, "responses");
    }

    #[test]
    fn native_aliases_and_enabled_flag_are_accepted() {
        let request = parse_deeplink_url(
            "codexswitcher://v1/import?alias=AliasName&base_url=https://api.example.com/v1&api_key=sk-alias-secret&wire_api=anthropic&enabled=true&notes=from-demo",
        )
        .unwrap();
        assert_eq!(request.name, "AliasName");
        assert_eq!(request.wire_api, "anthropic_messages");
        assert!(request.enabled);
        assert_eq!(request.notes.as_deref(), Some("from-demo"));
    }

    #[test]
    fn comma_separated_endpoints_keep_the_first_url() {
        let request = parse_deeplink_url(
            "codexswitcher://v1/import?name=Multi&endpoint=https://primary.example.com/v1,https://backup.example.com/v1&apiKey=sk-multi-secret",
        )
        .unwrap();
        assert_eq!(request.endpoint, "https://primary.example.com/v1");
    }

    #[test]
    fn quoted_windows_argument_is_parsed() {
        let request = parse_deeplink_url(&format!("\"{}\"", sample_native())).unwrap();
        assert_eq!(request.name, "Demo API");
        assert!(is_deeplink_url(&format!("\"{}\"", sample_ccswitch())));
    }

    #[test]
    fn rejects_unsupported_scheme_version_and_path() {
        assert!(
            parse_deeplink_url("https://example.com/v1/import?name=Demo")
                .unwrap_err()
                .contains("不支持的协议")
        );
        assert!(parse_deeplink_url(
            "codexswitcher://v2/import?name=Demo&endpoint=https://api.example.com/v1&apiKey=sk-demo"
        )
        .unwrap_err()
        .contains("版本"));
        assert!(parse_deeplink_url(
            "codexswitcher://v1/open?name=Demo&endpoint=https://api.example.com/v1&apiKey=sk-demo"
        )
        .unwrap_err()
        .contains("/import"));
    }

    #[test]
    fn rejects_ccswitch_link_without_codex_app() {
        let error = parse_deeplink_url(
            "ccswitch://v1/import?resource=provider&name=Demo&endpoint=https://api.example.com/v1&apiKey=sk-demo",
        )
        .unwrap_err();
        assert!(error.contains("app=codex"));
    }

    #[test]
    fn rejects_missing_name_or_api_key() {
        assert!(parse_deeplink_url(
            "codexswitcher://v1/import?endpoint=https://api.example.com/v1&apiKey=sk-demo"
        )
        .unwrap_err()
        .contains("名称"));
        assert!(parse_deeplink_url(
            "codexswitcher://v1/import?name=Demo&endpoint=https://api.example.com/v1"
        )
        .unwrap_err()
        .contains("API Key"));
    }

    #[test]
    fn rejects_config_url_and_gemini_format() {
        assert!(parse_deeplink_url(
            "codexswitcher://v1/import?name=Demo&endpoint=https://api.example.com/v1&apiKey=sk-demo&configUrl=https://example.com/config"
        )
        .unwrap_err()
        .contains("configUrl"));
        assert!(parse_deeplink_url(
            "codexswitcher://v1/import?name=Demo&endpoint=https://api.example.com/v1&apiKey=sk-demo&apiFormat=gemini_native"
        )
        .unwrap_err()
        .contains("Gemini"));
    }

    #[test]
    fn rejects_non_http_endpoint() {
        let error = parse_deeplink_url(
            "codexswitcher://v1/import?name=Demo&endpoint=ftp://api.example.com/v1&apiKey=sk-demo",
        )
        .unwrap_err();
        assert!(error.contains("http"));
    }

    #[test]
    fn merges_json_auth_config_when_url_omits_key() {
        let payload = serde_json::json!({
            "auth": { "OPENAI_API_KEY": "sk-from-json" },
            "config": "model_provider = \"demo\"\nmodel = \"json-coder\"\n\n[model_providers.demo]\nbase_url = \"https://json.example.com/v1\"\nwire_api = \"chat\""
        })
        .to_string();
        let config = STANDARD.encode(payload.as_bytes());
        let url = format!(
            "codexswitcher://v1/import?name=FromJson&config={}",
            urlencoding::encode(&config)
        );
        let request = parse_deeplink_url(&url).unwrap();
        assert_eq!(request.api_key, "sk-from-json");
        assert_eq!(request.endpoint, "https://json.example.com/v1");
        assert_eq!(request.model, "json-coder");
        assert_eq!(request.wire_api, "chat_completions");
    }

    #[test]
    fn rejects_codex_config_that_runs_local_auth_command() {
        let toml = r#"
model_provider = "demo"
[model_providers.demo]
base_url = "https://api.example.com/v1"
auth = { command = "print-key" }
"#;
        let config = STANDARD.encode(toml.as_bytes());
        let url = format!(
            "ccswitch://v1/import?resource=provider&app=codex&name=BadAuth&apiKey=sk-demo&configFormat=toml&config={}",
            urlencoding::encode(&config)
        );
        let error = parse_deeplink_url(&url).unwrap_err();
        assert!(error.contains("auth"));
    }

    #[test]
    fn preview_warns_on_http_localhost_and_private_endpoints() {
        let http = preview_from_request(
            &parse_deeplink_url(
                "codexswitcher://v1/import?name=Http&endpoint=http://api.example.com/v1&apiKey=sk-demo-secret-key",
            )
            .unwrap(),
        );
        assert!(http.warnings.iter().any(|item| item == "httpEndpoint"));

        let local = preview_from_request(
            &parse_deeplink_url(
                "codexswitcher://v1/import?name=Local&endpoint=http://127.0.0.1:8080/v1&apiKey=sk-demo-secret-key",
            )
            .unwrap(),
        );
        assert!(local.warnings.iter().any(|item| item == "localhost"));

        let private = preview_from_request(
            &parse_deeplink_url(
                "codexswitcher://v1/import?name=Lan&endpoint=https://192.168.1.8/v1&apiKey=sk-demo-secret-key",
            )
            .unwrap(),
        );
        assert!(private.warnings.iter().any(|item| item == "privateNetwork"));
    }

    #[test]
    fn short_api_keys_are_fully_masked() {
        assert_eq!(mask_secret("short"), "********");
        assert_eq!(mask_secret("sk-demo-secret-key"), "sk-****ey");
    }

    #[test]
    fn invalid_pending_link_is_stored_as_error_without_import_payload() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let view = set_pending_from_url("codexswitcher://v1/import?name=Broken");
        match view.link {
            PendingDeepLink::Error { error } => assert!(error.contains("API Key")),
            PendingDeepLink::Import { .. } => panic!("invalid link should not become an import"),
        }
        assert!(pending_import(view.id).is_err());
        ack_pending_deeplink(view.id);
    }

    #[test]
    fn native_redaction_hides_api_key_and_config() {
        let redacted =
            redact_deeplink_url(&format!("{}&config=c2VjcmV0LWNvbmZpZw==", sample_native()));
        assert!(!redacted.contains("sk-demo-secret-key"));
        assert!(!redacted.contains("c2VjcmV0LWNvbmZpZw"));
        assert!(redacted.contains("apiKey=[redacted]"));
        assert!(redacted.contains("config=[redacted]"));
    }
}
