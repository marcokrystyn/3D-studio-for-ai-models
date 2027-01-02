//! MCP over standard input and output.
//!
//! `tools/list` carries only names, one sentence and bare parameters, because
//! clients put it into every request. Details travel once, when the model asks.

pub mod tools;

use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation, ListToolsResult, PaginatedRequestParams,
    ServerCapabilities, ServerConfig, Tool,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler, ServiceExt};
use serde_json::{Map, Value, json};
use std::sync::Arc;
use studio::Studio;
use studio::usage::{Log, tokens};

#[derive(Clone)]
pub struct Server {
    studio: Arc<Studio>,
    log: Log,
}

fn chars(v: &impl serde::Serialize) -> usize {
    serde_json::to_string(v).map_or(0, |s| s.len())
}

fn listed() -> Vec<Tool> {
    tools::brief()
        .into_iter()
        .map(|(name, text, schema)| Tool::new(name, text, schema))
        .collect()
}

fn full(s: &Studio) -> Vec<Value> {
    tools::brief().iter().filter_map(|t| tools::full(t.0, s)).collect()
}

impl Server {
    pub fn new(studio: Arc<Studio>) -> Server {
        Server {
            log: Log(studio.home.join("logs/usage.jsonl")),
            studio,
        }
    }

    /// Reads requests until the client closes the connection.
    pub async fn serve_stdio(self) -> Result<(), String> {
        let running = self.serve(rmcp::transport::stdio()).await.map_err(|e| e.to_string())?;
        running.waiting().await.map(|_| ()).map_err(|e| e.to_string())
    }
}

impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new(studio::clients::NAME, env!("CARGO_PKG_VERSION")))
    }

    async fn list_tools(&self, _: Option<PaginatedRequestParams>, _: RequestContext<RoleServer>) -> Result<ListToolsResult, ErrorData> {
        let tools = listed();
        self.log.add("tools/list", None, 0, chars(&tools), Some(chars(&full(&self.studio))));
        Ok(ListToolsResult::with_all_items(tools))
    }

    async fn call_tool(&self, r: CallToolRequestParams, _: RequestContext<RoleServer>) -> Result<CallToolResponse, ErrorData> {
        let (me, name) = (self.clone(), r.name.to_string());
        let args = r.arguments.unwrap_or_default();
        let sent = chars(&args) + name.len();
        // Generation takes minutes and must not block other messages.
        let work = tokio::task::spawn_blocking(move || {
            let out = tools::call(&me.studio, &name, args);
            me.log.add(
                "tools/call",
                Some(&name),
                sent,
                out.as_ref().map_or_else(String::len, String::len),
                None,
            );
            out
        });
        let out = work
            .await
            .unwrap_or_else(|_| Err("the engine crashed on this input, please report it".into()));
        Ok(match out {
            Ok(t) => CallToolResult::success(vec![ContentBlock::text(t)]),
            Err(t) => CallToolResult::error(vec![ContentBlock::text(t)]),
        }
        .into())
    }
}

/// Size of the tool list, measured the way it goes to the client.
pub fn surface(s: &Studio) -> Value {
    let (brief, full) = (chars(&listed()), chars(&full(s)));
    json!({ "tools": 5, "brief_chars": brief, "brief_tokens": tokens(brief), "full_chars": full, "full_tokens": tokens(full) })
}

/// Goes through the server without a client: is everything in place?
pub fn selftest(s: &Studio) -> Result<Value, String> {
    for t in tools::brief() {
        tools::full(t.0, s).ok_or_else(|| format!("{} has no schema", t.0))?;
    }
    let args = |v: Value| -> Map<String, Value> { v.as_object().cloned().unwrap_or_default() };
    let made = tools::call(
        s,
        "generate_3d",
        args(json!({ "preset": "tee-pattern", "options": { "height_mm": 60, "triangles": 5000 } })),
    )?;
    let made: Value = serde_json::from_str(&made).map_err(|e| e.to_string())?;
    let id = &made["mesh_id"];
    tools::call(s, "validate_for_print", args(json!({ "mesh_id": id })))?;
    tools::call(
        s,
        "export_mesh",
        args(json!({ "mesh_id": id, "format": "stl", "options": { "name": "selftest" } })),
    )?;
    Ok(json!({ "ok": true, "surface": surface(s), "skills": s.skills().packs.len(), "skill_errors": s.skills().errors }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn studio(name: &str) -> Arc<Studio> {
        let home = std::env::temp_dir().join(format!("apparel-mcp-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        Arc::new(Studio::open(home).unwrap())
    }

    fn object(v: Value) -> Map<String, Value> {
        v.as_object().unwrap().clone()
    }

    #[test]
    fn the_list_is_small_and_details_come_on_demand() {
        let s = studio("list");
        let size = surface(&s);
        println!("{size}");
        assert!(size["brief_tokens"].as_u64().unwrap() <= 400, "{size}");
        for (name, _, schema) in tools::brief() {
            let full = tools::full(name, &s).unwrap();
            // Nothing required may be a surprise, and no brief parameter may be unknown.
            assert_eq!(schema["required"], full["inputSchema"]["required"], "{name}");
            for p in schema["properties"].as_object().unwrap().keys() {
                assert!(full["inputSchema"]["properties"][p].is_object(), "{name}.{p}");
            }
        }
        std::fs::remove_dir_all(&s.home).unwrap();
    }

    #[test]
    fn a_client_can_work_through_the_protocol() {
        let s = studio("protocol");
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let (here, there) = tokio::io::duplex(1 << 20);
            let server = Server::new(s.clone());
            let task = tokio::spawn(async move { server.serve(there).await.unwrap().waiting().await });
            let client = ().serve(here).await.unwrap();
            assert_eq!(client.list_all_tools().await.unwrap().len(), 5);
            let call = async |name: &'static str, a: Value| {
                let r = client
                    .call_tool(CallToolRequestParams::new(name).with_arguments(object(a)))
                    .await
                    .unwrap();
                let text = r.content[0].as_text().unwrap().text.clone();
                (r.is_error == Some(true), text)
            };
            assert!(
                call("get_schema", json!({ "tool_name": "generate_3d" }))
                    .await
                    .1
                    .contains("oversized")
            );
            assert!(
                call("get_schema", json!({ "tool_name": "apparel-core" }))
                    .await
                    .1
                    .contains("# From a request")
            );
            let (bad, text) = call(
                "generate_3d",
                json!({ "preset": "tee-pattern", "options": { "height_mm": 60, "triangles": 8000 } }),
            )
            .await;
            assert!(!bad, "{text}");
            let id = serde_json::from_str::<Value>(&text).unwrap()["mesh_id"].clone();
            // Options sent as text work too.
            let (bad, text) = call("validate_for_print", json!({ "mesh_id": id, "options": "{\"bed_mm\":[20,20,20]}" })).await;
            assert!(!bad && text.contains("does not fit"), "{text}");
            let (bad, text) = call("export_mesh", json!({ "mesh_id": id, "format": "3mf" })).await;
            assert!(!bad && text.contains(".3mf"), "{text}");
            let (bad, text) = call("refine_3d", json!({ "mesh_id": id, "instruction": "make it nicer" })).await;
            assert!(bad && text.contains("simplify"), "{text}");
            let (bad, text) = call("generate_3d", json!({ "preset": "tee-pattern", "options": { "heigth": 5 } })).await;
            assert!(bad && text.contains("get_schema"), "{text}");
            client.cancel().await.unwrap();
            let _ = task.await;
        });
        let stats = Log(s.home.join("logs/usage.jsonl")).stats();
        assert!(stats.requests == 8 && stats.tokens_saved != 0, "{stats:?}");
        std::fs::remove_dir_all(&s.home).unwrap();
    }
}
