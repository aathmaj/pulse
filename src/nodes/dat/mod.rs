use crate::nodes::chop::ChopData;
use crate::nodes::NodeKind;
use std::collections::HashMap;

#[derive(Debug, Clone, Default)]
pub struct DatData {
    pub text: String,
    pub table: Vec<Vec<String>>,
    pub chop_out: ChopData,
}

pub struct DatRuntime {
    engine: rhai::Engine,
    pub errors: HashMap<u64, String>,
}

impl DatRuntime {
    pub fn new() -> Self {
        let engine = rhai::Engine::new();
        Self {
            engine,
            errors: HashMap::new(),
        }
    }
}

pub fn evaluate_dat_node(
    rt: &mut DatRuntime,
    node_id: u64,
    kind: &NodeKind,
    time: f32,
    dat_in: Option<&DatData>,
    chop_in: Option<&ChopData>,
) -> DatData {
    match kind {
        NodeKind::Table { rows } => {
            let text = rows
                .iter()
                .map(|r| r.join("\t"))
                .collect::<Vec<_>>()
                .join("\n");
            DatData {
                text,
                table: rows.clone(),
                chop_out: ChopData::default(),
            }
        }
        NodeKind::Text { content } => DatData {
            text: content.clone(),
            table: vec![],
            chop_out: ChopData::default(),
        },
        NodeKind::JsonParser {
            raw_json,
            query_key,
        } => {
            let src = dat_in
                .map(|d| d.text.as_str())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(raw_json.as_str());
            match serde_json::from_str::<serde_json::Value>(src) {
                Ok(val) => {
                    rt.errors.remove(&node_id);
                    let extracted = if query_key.trim().is_empty() {
                        val
                    } else {
                        let mut cur = &val;
                        for part in query_key.split('.') {
                            if let Some(next) = cur.get(part) {
                                cur = next;
                            } else {
                                break;
                            }
                        }
                        cur.clone()
                    };
                    let text = serde_json::to_string_pretty(&extracted).unwrap_or_default();
                    DatData {
                        text,
                        table: vec![],
                        chop_out: ChopData::default(),
                    }
                }
                Err(e) => {
                    rt.errors.insert(node_id, format!("JSON parse error: {e}"));
                    DatData {
                        text: format!("Error: {e}"),
                        ..Default::default()
                    }
                }
            }
        }
        NodeKind::RhaiScript { script } => {
            let mut scope = rhai::Scope::new();
            scope.push("time", time as f64);
            scope.push(
                "in_val",
                chop_in.map(|c| c.first_value() as f64).unwrap_or(0.0),
            );
            scope.push(
                "in_text",
                dat_in.map(|d| d.text.clone()).unwrap_or_default(),
            );

            match rt.engine.eval_with_scope::<rhai::Dynamic>(&mut scope, script) {
                Ok(res) => {
                    rt.errors.remove(&node_id);
                    let mut chop_out = ChopData::default();
                    let text = if let Ok(f) = res.as_float() {
                        chop_out.channels.push(("rhai".into(), f as f32));
                        format!("{f:.4}")
                    } else if let Ok(i) = res.as_int() {
                        chop_out.channels.push(("rhai".into(), i as f32));
                        format!("{i}")
                    } else {
                        let s = res.to_string();
                        if let Ok(parsed) = s.trim().parse::<f32>() {
                            chop_out.channels.push(("rhai".into(), parsed));
                        }
                        s
                    };
                    DatData {
                        text,
                        table: vec![],
                        chop_out,
                    }
                }
                Err(e) => {
                    rt.errors.insert(node_id, format!("Rhai error: {e}"));
                    DatData {
                        text: format!("Rhai Error: {e}"),
                        ..Default::default()
                    }
                }
            }
        }
        NodeKind::ExecuteDat { script, on_beat: _ } => {
            let mut scope = rhai::Scope::new();
            scope.push("time", time as f64);
            scope.push(
                "in_val",
                chop_in.map(|c| c.first_value() as f64).unwrap_or(0.0),
            );
            match rt.engine.eval_with_scope::<rhai::Dynamic>(&mut scope, script) {
                Ok(res) => {
                    rt.errors.remove(&node_id);
                    let mut chop_out = ChopData::default();
                    let text = if let Ok(f) = res.as_float() {
                        chop_out.channels.push(("exec".into(), f as f32));
                        format!("{f:.4}")
                    } else {
                        res.to_string()
                    };
                    DatData {
                        text,
                        table: vec![],
                        chop_out,
                    }
                }
                Err(e) => {
                    rt.errors.insert(node_id, format!("Execute error: {e}"));
                    DatData {
                        text: format!("Error: {e}"),
                        ..Default::default()
                    }
                }
            }
        }
        NodeKind::EvaluateDat { expression } => {
            let src = dat_in.map(|d| d.text.as_str()).unwrap_or("");
            let mut scope = rhai::Scope::new();
            scope.push("time", time as f64);
            scope.push("text", src.to_string());
            let expr = if expression.trim().is_empty() {
                "text"
            } else {
                expression.as_str()
            };
            match rt.engine.eval_with_scope::<rhai::Dynamic>(&mut scope, expr) {
                Ok(res) => {
                    rt.errors.remove(&node_id);
                    DatData {
                        text: res.to_string(),
                        table: vec![],
                        chop_out: ChopData::default(),
                    }
                }
                Err(e) => {
                    rt.errors.insert(node_id, format!("Eval error: {e}"));
                    DatData {
                        text: format!("Error: {e}"),
                        ..Default::default()
                    }
                }
            }
        }
        _ => DatData::default(),
    }
}
