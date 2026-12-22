use serde_json::{json, Value};
use std::cell::RefCell;

fn dashboard(q: Value) -> Value {
    let tab = if q["tab"] == "open" {
        "open"
    } else {
        "activity"
    };
    let filter = q["search"].as_str().unwrap_or("").to_lowercase();
    let mut rows = Vec::new();
    for profile in q["profiles"].as_array().into_iter().flatten() {
        if !q["wallet"].is_null() && q["wallet"] != "" && profile["id"] != q["wallet"] {
            continue;
        }
        for item in profile[tab].as_array().into_iter().flatten() {
            let mut x = item.clone();
            x["owner"] = profile["name"].clone();
            let matches = ["title", "owner", "outcome", "side", "type", "slug"]
                .iter()
                .any(|k| {
                    x[*k]
                        .as_str()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&filter)
                });
            if !matches {
                continue;
            }
            x["amount"] = x[match tab {
                "open" => "current_value",
                _ => "usdc_size",
            }]
            .clone();
            if tab == "activity"
                && x["amount"].as_f64().unwrap_or_default().abs()
                    < q["min"].as_f64().unwrap_or_default()
            {
                continue;
            }
            rows.push(x);
        }
    }
    let key = if q["sort"] == "amount" || tab != "activity" {
        "amount"
    } else {
        "timestamp"
    };
    let score = |x: &Value| x[key].as_f64().unwrap_or_default();
    rows.sort_by(|a, b| score(b).total_cmp(&score(a)));
    json!({"rows":rows})
}

// JS writes a UTF-8 request, then reads the reply before the next call.
thread_local! {static BUFFER:RefCell<Vec<u8>>=RefCell::new(Vec::new());}
#[no_mangle]
pub extern "C" fn reserve(n: usize) -> *mut u8 {
    BUFFER.with(|b| {
        let mut v = b.borrow_mut();
        v.resize(n, 0);
        v.as_mut_ptr()
    })
}
#[no_mangle]
pub extern "C" fn process() -> usize {
    BUFFER.with(|b| {
        let mut v = b.borrow_mut();
        let q = serde_json::from_slice(&v).unwrap_or_default();
        *v = serde_json::to_vec(&dashboard(q)).unwrap();
        v.len()
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn combined() {
        let mut q = json!({"profiles":[{"id":"a","activity":[{"timestamp":4,"side":"SELL"}]},{"id":"b","activity":[{"timestamp":9}]}]});
        let result = dashboard(q.clone());
        assert_eq!(result["rows"][0]["timestamp"], 9);
        q["search"] = json!("sell");
        assert_eq!(dashboard(q.clone())["rows"].as_array().unwrap().len(), 1);
        q["wallet"] = json!("b");
        assert_eq!(dashboard(q)["rows"], json!([]));
    }
    #[test]
    fn minimum_applies_only_to_activity() {
        let mut q = json!({"tab":"open","min":10,"profiles":[{"open":[{"current_value":1}],"activity":[{"usdc_size":1},{"usdc_size":10}]}]});
        assert_eq!(dashboard(q.clone())["rows"][0]["amount"], 1);
        q["tab"] = json!("activity");
        assert_eq!(
            dashboard(q)["rows"],
            json!([{"owner":null,"amount":10,"usdc_size":10}])
        );
    }
}
