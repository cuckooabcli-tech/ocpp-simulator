//! 对端发来 CALL 时的应答。role=csms 时我们是模拟 CSMS，role=cp 时我们是虚拟桩。

use serde::Serialize;
use serde_json::{json, Value};
use crate::frame::V16;

#[derive(Debug, Clone, Serialize)]
pub struct RespondResult {
    pub payload: Option<Value>,
    pub error: Option<Value>,
}
impl RespondResult {
    fn ok(p: Value) -> Self { RespondResult { payload: Some(p), error: None } }
    fn ni(action: &str) -> Self {
        RespondResult { payload: None, error: Some(json!({ "code": "NotImplemented", "description": format!("{} is not implemented by this simulator", action) })) }
    }
}

/// 桩侧自检动作：CSMS 是否上报了这些 action（2.0.1 用事务事件）
pub fn self_check_actions(v: &str) -> Vec<&'static str> {
    if v == V16 {
        vec!["BootNotification", "Heartbeat", "StatusNotification", "Authorize", "StartTransaction", "MeterValues", "StopTransaction"]
    } else {
        vec!["BootNotification", "Heartbeat", "StatusNotification", "Authorize", "TransactionEvent", "MeterValues"]
    }
}

/// 扮演模拟 CSMS：应答充电桩的上报。
pub fn respond_as_csms(v: &str, action: &str, _p: &Value, next_tx: u32) -> RespondResult {
    let now = chrono::Utc::now().to_rfc3339();
    if v == V16 {
        match action {
            "BootNotification" => RespondResult::ok(json!({ "status": "Accepted", "currentTime": now, "interval": 300 })),
            "Heartbeat" => RespondResult::ok(json!({ "currentTime": now })),
            "Authorize" => RespondResult::ok(json!({ "idTagInfo": { "status": "Accepted" } })),
            "StartTransaction" => RespondResult::ok(json!({ "transactionId": next_tx, "idTagInfo": { "status": "Accepted" } })),
            "StopTransaction" => RespondResult::ok(json!({ "idTagInfo": { "status": "Accepted" } })),
            "DataTransfer" => RespondResult::ok(json!({ "status": "Accepted" })),
            // 未知上报也回 {}，否则对端会一直重试
            _ => RespondResult::ok(json!({})),
        }
    } else {
        match action {
            "BootNotification" => RespondResult::ok(json!({ "currentTime": now, "interval": 300, "status": "Accepted" })),
            "Heartbeat" => RespondResult::ok(json!({ "currentTime": now })),
            "Authorize" => RespondResult::ok(json!({ "idTokenInfo": { "status": "Accepted" } })),
            "TransactionEvent" => RespondResult::ok(json!({ "idTokenInfo": { "status": "Accepted" } })),
            "DataTransfer" => RespondResult::ok(json!({ "status": "Accepted" })),
            _ => RespondResult::ok(json!({})),
        }
    }
}

/// 扮演虚拟桩：应答 CSMS 下发的指令。返回 (结果, 副作用说明)。
pub fn respond_as_cp(v: &str, action: &str, p: &Value, next_tx: u32) -> (RespondResult, Option<String>) {
    if v == V16 {
        match action {
            "RemoteStartTransaction" => (RespondResult::ok(json!({ "status": "Accepted", "transactionId": next_tx })), Some("remote-start".into())),
            "RemoteStopTransaction" => (RespondResult::ok(json!({ "status": "Accepted" })), Some("remote-stop".into())),
            "Reset" => (RespondResult::ok(json!({ "status": "Accepted" })), Some("reset".into())),
            "GetConfiguration" => (RespondResult::ok(json!({ "configurationKey": [
                { "key": "HeartbeatInterval", "readonly": false, "value": "300" },
                { "key": "MeterValueSampleInterval", "readonly": false, "value": "60" }
            ] })), None),
            "ChangeConfiguration" => (RespondResult::ok(json!({ "status": "Accepted" })), Some(format!("config: {}", p.get("key").and_then(|x| x.as_str()).unwrap_or("-")))),
            "GetLocalListVersion" => (RespondResult::ok(json!({ "listVersion": 1 })), None),
            "ClearCache" => (RespondResult::ok(json!({}), ), Some("clear-cache".into())),
            "ChangeAvailability" => (RespondResult::ok(json!({ "status": "Accepted" })), Some("availability".into())),
            "UnlockConnector" => (RespondResult::ok(json!({ "status": "Unlocked" })), Some("unlock".into())),
            "TriggerMessage" => (RespondResult::ok(json!({ "status": "Accepted" })), Some(format!("trigger: {}", p.get("requestedMessage").and_then(|x| x.as_str()).unwrap_or("-")))),
            "DataTransfer" => (RespondResult::ok(json!({ "status": "Accepted" })), None),
            _ => (RespondResult::ni(action), None),
        }
    } else {
        match action {
            "RequestStartTransaction" => (RespondResult::ok(json!({ "status": "Accepted", "transactionId": next_tx.to_string() })), Some("remote-start".into())),
            "RequestStopTransaction" => (RespondResult::ok(json!({ "status": "Accepted" })), Some("remote-stop".into())),
            "Reset" => (RespondResult::ok(json!({ "status": "Accepted" })), Some("reset".into())),
            "GetVariables" => (RespondResult::ok(json!({ "getVariableResult": [{ "attributeStatus": "Accepted", "attributeValue": "300", "component": { "name": "OCPPCommunicationSecurity" }, "variable": { "name": "HeartbeatInterval" } }] })), None),
            "SetVariables" => (RespondResult::ok(json!({ "setVariableResult": [] })), Some("set-variables".into())),
            "ChangeAvailability" => (RespondResult::ok(json!({ "status": "Accepted" })), Some("availability".into())),
            "UnlockConnector" => (RespondResult::ok(json!({ "status": "Unlocked" })), Some("unlock".into())),
            "TriggerMessage" => (RespondResult::ok(json!({ "status": "Accepted" })), Some("trigger".into())),
            "ClearCache" => (RespondResult::ok(json!({}), ), Some("clear-cache".into())),
            "GetReport" | "GetBaseReport" => (RespondResult::ok(json!({ "status": "Accepted" })), Some("report".into())),
            "DataTransfer" => (RespondResult::ok(json!({ "status": "Accepted" })), None),
            _ => (RespondResult::ni(action), None),
        }
    }
}

/// 判断一条 CALLRESULT 是否满足动作的最小预期（冒烟测试用）
pub fn check_action(v: &str, action: &str, res: &RespondResult) -> (bool, String) {
    if let Some(e) = &res.error {
        return (false, format!("CALLERROR {}", e.get("code").and_then(|x| x.as_str()).unwrap_or("")));
    }
    let p = match &res.payload { Some(p) => p, None => return (false, "无响应".into()) };
    let field = if v == V16 {
        match action { "BootNotification" => Some(("status", vec!["Accepted"])), "Authorize" => Some(("idTagInfo.status", vec!["Accepted"])), "StartTransaction" => Some(("transactionId", vec![])), _ => None }
    } else {
        match action { "BootNotification" => Some(("status", vec!["Accepted"])), "Authorize" => Some(("idTokenInfo.status", vec!["Accepted"])), "TransactionEvent" => Some(("idTokenInfo.status", vec!["Accepted"])), _ => None }
    };
    if let Some((path, allowed)) = field {
        let mut cur: &Value = p;
        for seg in path.split('.') {
            match cur.get(seg) { Some(x) => cur = x, None => return (false, format!("响应缺少字段 {}", path)) }
        }
        if !allowed.is_empty() {
            let s = cur.as_str().unwrap_or("");
            if !allowed.iter().any(|a| a == &s) {
                return (false, format!("{}={}，期望 {}", path, s, allowed.join(" / ")));
            }
        }
    }
    (true, String::new())
}
