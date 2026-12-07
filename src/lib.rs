//! Abandoned carts. Every 30 minutes it asks the core for carts that sat idle (only customers who
//! accepted marketing) and keeps them as a work queue in the plugin's own storage. A webhook lets a
//! CRM pull the queue, and a panel on the customer screen shows where each cart stands.
//!
//! Privacy: an entry is removed when the customer buys, empties the cart, withdraws marketing
//! consent, or is deleted from the store.

use extism_pdk::*;
use serde_json::{json, Value};
use std::collections::HashSet;

#[host_fn]
extern "ExtismHost" {
    fn store_get(key: String) -> String;
    fn store_set(body: String) -> String;
    fn store_delete(key: String) -> String;
    fn store_list(prefix: String) -> String;
    fn read_carts(input: String) -> String;
}

const PAGE: usize = 100;

fn parse(raw: String) -> Value {
    serde_json::from_str(&raw).unwrap_or(Value::Null)
}
fn key(customer_id: &str) -> String {
    format!("cart:{customer_id}")
}
fn get(k: &str) -> Value {
    parse(unsafe { store_get(k.to_string()) }.unwrap_or_default())["value"].clone()
}
fn set(k: &str, value: Value) {
    let _ = unsafe { store_set(json!({ "key": k, "value": value }).to_string()) };
}
fn del(k: &str) {
    let _ = unsafe { store_delete(k.to_string()) };
}
fn queue() -> Vec<(String, Value)> {
    let reply = parse(unsafe { store_list("cart:".to_string()) }.unwrap_or_default());
    reply["items"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|i| Some((i["key"].as_str()?.to_string(), i["value"].clone())))
                .collect()
        })
        .unwrap_or_default()
}

// The number field may arrive as a number or as text.
fn idle_minutes(config: &Value) -> i64 {
    let v = &config["idle_minutes"];
    v.as_i64()
        .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
        .filter(|m| *m >= 1)
        .unwrap_or(60)
}

/// Refreshes the queue from the store. Returns how many customers are waiting.
fn scan(config: &Value, now: &str) -> Result<usize, String> {
    let ask = json!({ "idle_minutes": idle_minutes(config), "limit": PAGE }).to_string();
    let reply = parse(unsafe { read_carts(ask) }.map_err(|e| e.to_string())?);
    if reply["ok"] != true {
        return Err(reply["error"].as_str().unwrap_or("read_carts failed").to_string());
    }
    let carts = reply["carts"].as_array().cloned().unwrap_or_default();
    let mut seen = HashSet::new();
    for cart in &carts {
        let Some(customer_id) = cart["customer"]["id"].as_str() else { continue };
        let k = key(customer_id);
        // The core lists the newest activity first, so the first cart of a customer is the one
        // to keep. A customer can hold more than one cart.
        if seen.contains(&k) {
            continue;
        }
        let before = get(&k);
        let same = before["last_activity_at"] == cart["last_activity_at"];
        let status = if same { before["status"].as_str().unwrap_or("new") } else { "new" };
        set(
            &k,
            json!({
                "cart_id": cart["cart_id"],
                "customer": cart["customer"],
                "currency": cart["currency"],
                "subtotal_cents": cart["subtotal_cents"],
                "items": cart["items"],
                "last_activity_at": cart["last_activity_at"],
                "first_seen_at": before["first_seen_at"].as_str().unwrap_or(now),
                "status": status,
            }),
        );
        seen.insert(k);
    }
    // A full page may hide more carts, so only prune when we saw all of them.
    if carts.len() < PAGE {
        for (k, _) in queue() {
            if !seen.contains(&k) {
                del(&k);
            }
        }
    }
    Ok(seen.len())
}

#[plugin_fn]
pub fn on_schedule(Json(input): Json<Value>) -> FnResult<Json<Value>> {
    let now = input["now"].as_str().unwrap_or("");
    Ok(Json(match scan(&input["config"], now) {
        Ok(_) => json!({ "ok": true, "actions": [] }),
        Err(e) => json!({ "ok": false, "error": e }),
    }))
}

#[plugin_fn]
pub fn on_event(Json(input): Json<Value>) -> FnResult<Json<Value>> {
    let event = &input["event"];
    if event["type"] == "customer.deleted" {
        if let Some(id) = event["entity_id"].as_str() {
            del(&key(id));
        }
    }
    Ok(Json(json!({ "ok": true, "actions": [] })))
}

#[plugin_fn]
pub fn on_webhook(Json(input): Json<Value>) -> FnResult<Json<Value>> {
    // The address is public: check the caller first.
    let secret = input["config"]["webhook_secret"].as_str().unwrap_or("");
    if secret.is_empty() || input["headers"]["x-abandoned-secret"].as_str() != Some(secret) {
        return Ok(Json(json!({ "ok": false, "status": 401 })));
    }
    let body: Value = serde_json::from_str(input["body"].as_str().unwrap_or("{}")).unwrap_or(Value::Null);
    let response = match body["op"].as_str() {
        Some("scan") => match scan(&input["config"], "") {
            Ok(n) => json!({ "scanned": n }),
            Err(e) => json!({ "error": e }),
        },
        Some("export") => {
            let all = body["include_exported"] == true;
            let carts: Vec<Value> = queue()
                .into_iter()
                .map(|(_, v)| v)
                .filter(|v| all || v["status"] == "new")
                .collect();
            json!({ "carts": carts })
        }
        Some("mark_exported") => {
            let mut marked = 0;
            for id in body["customer_ids"].as_array().cloned().unwrap_or_default().iter().take(200) {
                let Some(id) = id.as_str() else { continue };
                let k = key(id);
                let mut entry = get(&k);
                if entry.is_object() {
                    entry["status"] = json!("exported");
                    set(&k, entry);
                    marked += 1;
                }
            }
            json!({ "marked": marked })
        }
        _ => return Ok(Json(json!({ "ok": false, "status": 400, "response": { "error": "op must be scan, export or mark_exported" } }))),
    };
    Ok(Json(json!({ "ok": true, "status": 200, "response": response, "actions": [] })))
}

#[plugin_fn]
pub fn admin_panel(Json(input): Json<Value>) -> FnResult<Json<Value>> {
    let Some(id) = input["context"]["customer_id"].as_str() else {
        return Ok(Json(json!({ "blocks": [] })));
    };
    let entry = get(&key(id));
    if !entry.is_object() {
        return Ok(Json(json!({ "blocks": [
            { "type": "text", "text": "Not in the recovery queue. A cart enters it after it sits idle and only when the customer accepted marketing." }
        ]})));
    }
    let rows: Vec<Value> = entry["items"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|i| json!([i["product"], i["variant"], i["quantity"], i["unit_price_cents"]]))
        .collect();
    Ok(Json(json!({ "blocks": [
        { "type": "stats", "items": [
            { "label": "Status", "value": entry["status"] },
            { "label": "In the queue since", "value": entry["first_seen_at"] },
            { "label": "Last activity", "value": entry["last_activity_at"] },
            { "label": "Subtotal (cents)", "value": entry["subtotal_cents"] } ] },
        { "type": "table", "columns": ["Product", "Variant", "Qty", "Unit (cents)"], "rows": rows },
    ]})))
}
