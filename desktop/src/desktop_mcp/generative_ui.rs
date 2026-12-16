use crate::error::{AviError, AviResult};
use crate::models::GenerativeBlock;
use serde_json::{json, Value};

pub fn parse_generative_blocks_args(args: &Value) -> AviResult<Vec<GenerativeBlock>> {
    if let Some(html) = args.get("html").and_then(Value::as_str).map(str::trim) {
        if !html.is_empty() {
            let has_non_empty_blocks = args
                .get("blocks")
                .and_then(Value::as_array)
                .map(|b| !b.is_empty())
                .unwrap_or(false);
            if !has_non_empty_blocks {
                return Ok(vec![GenerativeBlock::Html {
                    html: html.to_string(),
                    height: args.get("height").and_then(Value::as_f64),
                }]);
            }
        }
    }

    if let Some(raw_blocks) = args.get("blocks") {
        let mut parsed = parse_generative_blocks_value(raw_blocks)?;
        if let Some(html) = args.get("html").and_then(Value::as_str).map(str::trim) {
            if !html.is_empty() {
                parsed.insert(
                    0,
                    GenerativeBlock::Html {
                        html: html.to_string(),
                        height: args.get("height").and_then(Value::as_f64),
                    },
                );
            }
        }
        return Ok(parsed);
    }

    Err(AviError::Message(
        "Provide either `html` or a non-empty `blocks` array".to_string(),
    ))
}

pub fn parse_generative_blocks_value(raw: &Value) -> AviResult<Vec<GenerativeBlock>> {
    let owned_vec: Vec<Value> = match raw {
        Value::Array(arr) => arr.clone(),
        Value::String(s) => serde_json::from_str::<Vec<Value>>(s.trim())
            .map_err(|e| AviError::Message(format!("Invalid blocks JSON: {e}")))?,
        _ => return Err(AviError::Message("Missing blocks array".to_string())),
    };

    let mut parsed_blocks = Vec::with_capacity(owned_vec.len());
    for item in owned_vec {
        let normalized = match item {
            Value::Null | Value::Bool(_) | Value::Number(_) => continue,
            Value::String(text) => {
                let t = text.trim();
                if t.is_empty() {
                    continue;
                }
                json!({ "kind": "note", "text": t })
            }
            Value::Object(mut obj) => {
                if !obj.contains_key("kind") {
                    if let Some(t) = obj.get("type").cloned() {
                        obj.insert("kind".to_string(), t);
                    }
                }
                if let Some(Value::String(k)) = obj.get("kind").cloned() {
                    let lower = k.trim().to_ascii_lowercase();
                    obj.insert("kind".to_string(), Value::String(lower.clone()));
                    if lower == "note" && !obj.contains_key("text") {
                        if let Some(alt) = obj
                            .get("content")
                            .or_else(|| obj.get("body"))
                            .or_else(|| obj.get("label"))
                            .cloned()
                        {
                            obj.insert("text".to_string(), alt);
                        }
                    } else if lower == "list" {
                        if let Some(Value::Array(list_items)) = obj.get("items").cloned() {
                            let clean_items: Vec<Value> = list_items
                                .into_iter()
                                .filter_map(|el| match el {
                                    Value::String(s) => Some(Value::String(s)),
                                    Value::Object(m) => m
                                        .get("label")
                                        .or_else(|| m.get("text"))
                                        .or_else(|| m.get("title"))
                                        .or_else(|| m.get("name"))
                                        .and_then(Value::as_str)
                                        .map(|s| Value::String(s.to_string())),
                                    _ => None,
                                })
                                .collect();
                            obj.insert("items".to_string(), Value::Array(clean_items));
                        }
                    } else if lower == "button" && !obj.contains_key("label") {
                        if let Some(alt) = obj.get("text").or_else(|| obj.get("title")).cloned() {
                            obj.insert("label".to_string(), alt);
                        }
                    } else if matches!(
                        lower.as_str(),
                        "html" | "custom" | "widget" | "kanban" | "board"
                    ) {
                        obj.insert("kind".to_string(), Value::String("html".to_string()));
                        if !obj.contains_key("html") {
                            if let Some(alt) = obj
                                .get("markup")
                                .or_else(|| obj.get("content"))
                                .or_else(|| obj.get("code"))
                                .or_else(|| obj.get("body"))
                                .cloned()
                            {
                                obj.insert("html".to_string(), alt);
                            }
                        }
                    }
                }
                Value::Object(obj)
            }
            other => other,
        };

        let parsed: GenerativeBlock = serde_json::from_value(normalized)
            .map_err(|e| AviError::Message(format!("Invalid UI block: {e}")))?;
        if let GenerativeBlock::Button { ref action, .. } = parsed {
            if action.action_do == "open" {
                let check = crate::safety::check_link(&action.value);
                if check.level == crate::safety::TrustLevel::Block {
                    return Err(AviError::PermissionDenied(check.reason));
                }
            }
        }
        parsed_blocks.push(parsed);
    }

    if parsed_blocks.is_empty() {
        return Err(AviError::Message("No valid UI blocks provided".to_string()));
    }
    Ok(parsed_blocks)
}
