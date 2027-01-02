//! OpenAI wire-format helpers shared by the proxy server and the agent's
//! upstream layer: request normalization and key-rotation status checks.
//! Tauri-free so the headless CLI build can use it without the proxy.

#[cfg(not(feature = "cli"))]
use reqwest::StatusCode;

const SCHEMA_PRIMITIVE_TYPES: &[&str] = &[
    "string", "number", "integer", "boolean", "null", "array", "object",
];

// llama.cpp's json-schema-to-grammar emits PCRE `\d` for these formats,
// which GBNF rejects; the failed grammar silently disables tool-call JSON.
const LLAMACPP_BROKEN_STRING_FORMATS: &[&str] = &["date", "time", "date-time"];

fn pattern_has_pcre_shorthand(pattern: &str) -> bool {
    let bytes = pattern.as_bytes();
    let mut i = 0;
    while i + 1 < bytes.len() {
        if bytes[i] == b'\\' && matches!(bytes[i + 1], b'd' | b'D' | b'w' | b'W' | b's' | b'S') {
            return true;
        }
        i += 1;
    }
    false
}

/// Expand a bare primitive type name at a schema root (e.g. `"string"`) to
/// `{ "type": <name> }`.
pub(crate) fn normalize_openai_schema_root(schema: &mut serde_json::Value) {
    if let serde_json::Value::String(schema_type) = schema {
        if SCHEMA_PRIMITIVE_TYPES.contains(&schema_type.as_str()) {
            let schema_type = std::mem::take(schema_type);
            *schema = serde_json::json!({ "type": schema_type });
        }
    }
}

/// Schema-node slots (a sub-schema, possibly a bare type name) normalize the
/// bare string shorthand before recursing.
fn coerce_schema_node(value: &mut serde_json::Value) {
    normalize_openai_schema_root(value);
    normalize_openai_tool_parameters_schema(value);
}

/// Some OpenAI tool schema generators (and some MCP servers) may emit schemas where
/// a property schema only contains `description` but omits `type`, or where a
/// schema-node slot holds a bare type-name string instead of a sub-schema object.
///
/// A strict JSON schema converter inside the upstream server rejects those schemas.
/// To be robust, we default `type` to `"string"` for description-only leaf schemas
/// and expand bare-string sub-schemas to `{ "type": <name> }`.
/// Keep this behavior aligned with `normalizeToolInputSchema` in the frontend.
pub(crate) fn normalize_openai_tool_parameters_schema(schema: &mut serde_json::Value) {
    match schema {
        serde_json::Value::Object(map) => {
            let has_description = map.contains_key("description");
            let has_type = map.contains_key("type");
            let is_object_type = map.get("type").and_then(|v| v.as_str()) == Some("object");
            let has_nested_schema_keywords = map.contains_key("properties")
                || map.contains_key("items")
                || map.contains_key("anyOf")
                || map.contains_key("oneOf")
                || map.contains_key("allOf")
                || map.contains_key("$ref");

            if is_object_type && !map.contains_key("properties") {
                map.insert(
                    "properties".to_string(),
                    serde_json::Value::Object(serde_json::Map::new()),
                );
            }

            // Only patch leaf nodes (description without `type` AND without nested schema keywords).
            if has_description && !has_type && !has_nested_schema_keywords {
                map.insert(
                    "type".to_string(),
                    serde_json::Value::String("string".to_string()),
                );
            }

            let drop_format = map
                .get("format")
                .and_then(|v| v.as_str())
                .map(|f| LLAMACPP_BROKEN_STRING_FORMATS.contains(&f))
                .unwrap_or(false);
            if drop_format {
                map.remove("format");
            }

            let drop_pattern = map
                .get("pattern")
                .and_then(|v| v.as_str())
                .map(pattern_has_pcre_shorthand)
                .unwrap_or(false);
            if drop_pattern {
                map.remove("pattern");
            }

            // Recurse, with shorthand expansion for keys whose direct children
            // are schema nodes.
            for (key, v) in map.iter_mut() {
                match key.as_str() {
                    "properties" | "patternProperties" | "definitions" | "$defs"
                    | "dependentSchemas" => {
                        if let serde_json::Value::Object(inner) = v {
                            for (_, child) in inner.iter_mut() {
                                coerce_schema_node(child);
                            }
                        } else {
                            normalize_openai_tool_parameters_schema(v);
                        }
                    }
                    "anyOf" | "oneOf" | "allOf" | "prefixItems" => {
                        if let serde_json::Value::Array(arr) = v {
                            for child in arr.iter_mut() {
                                coerce_schema_node(child);
                            }
                        } else {
                            normalize_openai_tool_parameters_schema(v);
                        }
                    }
                    "items" => match v {
                        serde_json::Value::Array(arr) => {
                            for child in arr.iter_mut() {
                                coerce_schema_node(child);
                            }
                        }
                        _ => coerce_schema_node(v),
                    },
                    "additionalProperties"
                    | "contains"
                    | "not"
                    | "if"
                    | "then"
                    | "else"
                    | "propertyNames"
                    | "unevaluatedItems"
                    | "unevaluatedProperties"
                    | "contentSchema" => coerce_schema_node(v),
                    _ => normalize_openai_tool_parameters_schema(v),
                }
            }
        }
        serde_json::Value::Array(arr) => {
            for v in arr.iter_mut() {
                normalize_openai_tool_parameters_schema(v);
            }
        }
        _ => {}
    }
}

// Only the desktop proxy calls this, and its tests live in `core::server`, which
// is itself absent from the CLI build.
#[cfg(not(feature = "cli"))]
pub(crate) fn normalize_openai_tools_in_chat_body(body: &mut serde_json::Value) {
    let tools = match body.get_mut("tools") {
        Some(t) => t,
        None => return,
    };

    let tools_arr = match tools.as_array_mut() {
        Some(a) => a,
        None => return,
    };

    for tool in tools_arr.iter_mut() {
        let function = match tool.get_mut("function") {
            Some(f) => f,
            None => continue,
        };
        let parameters = match function.get_mut("parameters") {
            Some(p) => p,
            None => continue,
        };

        normalize_openai_schema_root(parameters);
        normalize_openai_tool_parameters_schema(parameters);
    }
}

#[cfg(not(feature = "cli"))]
pub(crate) fn normalize_openai_tools_in_responses_body(body: &mut serde_json::Value) {
    let tools = match body.get_mut("tools") {
        Some(t) => t,
        None => return,
    };

    let tools_arr = match tools.as_array_mut() {
        Some(a) => a,
        None => return,
    };

    tools_arr.retain_mut(|tool| {
        if tool.get("type").and_then(|v| v.as_str()) != Some("function") {
            return false;
        }

        let parameters = match tool.get_mut("parameters") {
            Some(p) => p,
            None => return true,
        };

        normalize_openai_schema_root(parameters);
        normalize_openai_tool_parameters_schema(parameters);
        true
    });
}

#[cfg(not(feature = "cli"))]
pub(crate) fn normalize_openai_text_format_schema_in_responses_body(body: &mut serde_json::Value) {
    let text = match body.get_mut("text") {
        Some(t) => t,
        None => return,
    };

    let format = match text.get_mut("format") {
        Some(f) => f,
        None => return,
    };

    let schema = match format.get_mut("schema") {
        Some(s) => s,
        None => return,
    };

    normalize_openai_schema_root(schema);
    normalize_openai_tool_parameters_schema(schema);
}

#[cfg(not(feature = "cli"))]
pub(crate) fn normalize_openai_responses_body(body: &mut serde_json::Value) {
    normalize_openai_input_in_responses_body(body);
    normalize_openai_reasoning_in_responses_body(body);
    normalize_unsupported_items_in_responses_body(body);
    normalize_openai_tools_in_responses_body(body);
    normalize_openai_text_format_schema_in_responses_body(body);
}

#[cfg(not(feature = "cli"))]
pub(crate) fn normalize_openai_input_in_responses_body(body: &mut serde_json::Value) {
    let instructions_text = body
        .get("instructions")
        .and_then(extract_response_message_text);

    let input = match body.get_mut("input") {
        Some(v) => v,
        None => return,
    };

    let items = match input.as_array_mut() {
        Some(v) => v,
        None => return,
    };

    for item in items.iter_mut() {
        let Some(obj) = item.as_object_mut() else {
            continue;
        };

        let is_message =
            obj.get("type").and_then(|v| v.as_str()) == Some("message") || obj.contains_key("role");
        if !is_message {
            continue;
        }

        let Some(content) = obj.get_mut("content") else {
            continue;
        };

        let Some(text) = content.as_str() else {
            continue;
        };

        *content = serde_json::json!([
            {
                "type": "input_text",
                "text": text
            }
        ]);
    }

    // llama.cpp chat templates can require a single leading system prompt. Codex may
    // replay `instructions` plus developer/system messages later in the transcript.
    // Collapse all prompt-like sources into one leading system message and preserve the
    // relative order of the remaining items.
    let mut prompt_segments = Vec::new();

    if let Some(text) = instructions_text {
        if !text.is_empty() {
            prompt_segments.push(text);
        }
    }

    let mut remaining_items = Vec::new();

    for item in items.drain(..) {
        let role = item.get("role").and_then(|v| v.as_str());
        if matches!(role, Some("system") | Some("developer")) {
            if let Some(content) = item.get("content") {
                if let Some(text) = extract_response_message_text(content) {
                    if !text.is_empty() {
                        prompt_segments.push(text);
                    }
                }
            }
        } else {
            remaining_items.push(item);
        }
    }

    if !prompt_segments.is_empty() {
        remaining_items.insert(
            0,
            serde_json::json!({
                "type": "message",
                "role": "system",
                "content": [{
                    "type": "input_text",
                    "text": prompt_segments.join("\n\n"),
                }]
            }),
        );
    }

    items.extend(remaining_items);

    if let Some(obj) = body.as_object_mut() {
        obj.remove("instructions");
    }
}

#[cfg(not(feature = "cli"))]
fn extract_response_message_text(content: &serde_json::Value) -> Option<String> {
    if let Some(text) = content.as_str() {
        return Some(text.to_string());
    }

    let items = content.as_array()?;
    let text = items
        .iter()
        .filter_map(|item| {
            let item_type = item.get("type").and_then(|v| v.as_str());
            match item_type {
                Some("input_text") | Some("text") | Some("output_text") => {
                    item.get("text").and_then(|v| v.as_str())
                }
                _ => None,
            }
        })
        .collect::<Vec<_>>()
        .join("\n");

    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

#[cfg(not(feature = "cli"))]
pub(crate) fn normalize_openai_reasoning_in_responses_body(body: &mut serde_json::Value) {
    let input = match body.get_mut("input") {
        Some(v) => v,
        None => return,
    };

    let items = match input.as_array_mut() {
        Some(v) => v,
        None => return,
    };

    items.retain_mut(|item| {
        let Some(obj) = item.as_object_mut() else {
            return true;
        };

        if obj.get("type").and_then(|v| v.as_str()) != Some("reasoning") {
            return true;
        }

        let has_content_array = obj
            .get("content")
            .and_then(|v| v.as_array())
            .is_some_and(|content| !content.is_empty());
        if has_content_array {
            return true;
        }

        let summary_as_content: Vec<serde_json::Value> = obj
            .get("summary")
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
            .filter_map(|entry| {
                let text = entry.get("text")?.as_str()?;
                Some(serde_json::json!({
                    "type": "text",
                    "text": text,
                }))
            })
            .collect();

        if !summary_as_content.is_empty() {
            obj.insert(
                "content".to_string(),
                serde_json::Value::Array(summary_as_content),
            );
            return true;
        }

        // Codex may replay reasoning items with only encrypted_content, which llama.cpp's
        // /responses parser cannot consume. Drop those items rather than failing the request.
        false
    });
}

#[cfg(not(feature = "cli"))]
pub(crate) fn normalize_unsupported_items_in_responses_body(body: &mut serde_json::Value) {
    let input = match body.get_mut("input") {
        Some(v) => v,
        None => return,
    };

    let items = match input.as_array_mut() {
        Some(v) => v,
        None => return,
    };

    items.retain_mut(|item| {
        let Some(obj) = item.as_object() else {
            return true;
        };

        let Some(item_type) = obj.get("type").and_then(|v| v.as_str()) else {
            return true;
        };

        match item_type {
            "local_shell_call" => {
                let Some(call_id) = obj.get("call_id").and_then(|v| v.as_str()) else {
                    return false;
                };
                let Some(action) = obj.get("action").and_then(|v| v.as_object()) else {
                    return false;
                };
                if action.get("type").and_then(|v| v.as_str()) != Some("exec") {
                    return false;
                }

                let mut arguments = serde_json::Map::new();
                if let Some(command) = action.get("command") {
                    arguments.insert("command".to_string(), command.clone());
                }
                for key in [
                    "working_directory",
                    "workdir",
                    "timeout_ms",
                    "timeout",
                    "env",
                    "user",
                ] {
                    if let Some(value) = action.get(key) {
                        arguments.insert(key.to_string(), value.clone());
                    }
                }

                *item = serde_json::json!({
                    "type": "function_call",
                    "call_id": call_id,
                    "name": "local_shell",
                    "arguments": serde_json::Value::Object(arguments).to_string(),
                });
                true
            }
            "custom_tool_call" => {
                let Some(call_id) = obj.get("call_id").and_then(|v| v.as_str()) else {
                    return false;
                };
                let Some(name) = obj.get("name").and_then(|v| v.as_str()) else {
                    return false;
                };
                let Some(input_value) = obj.get("input") else {
                    return false;
                };

                let arguments = serde_json::json!({
                    "input": input_value.as_str().unwrap_or(&input_value.to_string())
                })
                .to_string();

                *item = serde_json::json!({
                    "type": "function_call",
                    "call_id": call_id,
                    "name": name,
                    "arguments": arguments,
                });
                true
            }
            "custom_tool_call_output" => {
                let Some(call_id) = obj.get("call_id").and_then(|v| v.as_str()) else {
                    return false;
                };
                let Some(output) = obj.get("output") else {
                    return false;
                };

                *item = serde_json::json!({
                    "type": "function_call_output",
                    "call_id": call_id,
                    "output": output.clone(),
                });
                true
            }
            "tool_search_call" => {
                let Some(call_id) = obj.get("call_id").and_then(|v| v.as_str()) else {
                    return false;
                };
                let arguments = obj
                    .get("arguments")
                    .map(|value| {
                        value
                            .as_str()
                            .map(str::to_string)
                            .unwrap_or_else(|| value.to_string())
                    })
                    .unwrap_or_else(|| "{}".to_string());

                *item = serde_json::json!({
                    "type": "function_call",
                    "call_id": call_id,
                    "name": "tool_search",
                    "arguments": arguments,
                });
                true
            }
            "tool_search_output" => {
                let Some(call_id) = obj.get("call_id").and_then(|v| v.as_str()) else {
                    return false;
                };
                let output = serde_json::json!({
                    "status": obj.get("status").cloned().unwrap_or(serde_json::Value::Null),
                    "execution": obj.get("execution").cloned().unwrap_or(serde_json::Value::Null),
                    "tools": obj.get("tools").cloned().unwrap_or_else(|| serde_json::Value::Array(vec![])),
                })
                .to_string();

                *item = serde_json::json!({
                    "type": "function_call_output",
                    "call_id": call_id,
                    "output": output,
                });
                true
            }
            "web_search_call"
            | "image_generation_call"
            | "compaction"
            | "compaction_summary"
            | "context_compaction"
            | "other" => false,
            _ => true,
        }
    });
}

/// Only the desktop API-server path branches on this; the agent's key
/// rotation lives in `agent::genai_bridge`.
#[cfg(not(feature = "cli"))]
pub(crate) fn http_status_indicates_api_key_retry(status: StatusCode) -> bool {
    matches!(
        status,
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS
    )
}
