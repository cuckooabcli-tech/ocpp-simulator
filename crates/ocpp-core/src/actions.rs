//! 充电桩 / CSMS 动作目录。从网站 worker/ocpp/protocol.ts 移植，
//! 保证桌面工具与在线测试工具发出同样的载荷结构。

use serde::Serialize;
use serde_json::json;
use crate::frame::V201;

#[derive(Debug, Clone, Serialize)]
pub struct Fuel {
    pub cp_id: String,
    pub vendor: String,
    pub model: String,
    pub serial: String,
    pub firmware: String,
    pub connector_id: u32,
    pub evse_id: u32,
    pub id_tag: String,
    pub id_tag_type: String,
    pub transaction_id: u32,
    pub seq_no: u32,
    pub meter_start: u64,
    pub energy_wh: u64,
    pub power_w: u64,
    pub voltage: u32,
    pub current_a: u32,
    pub soc: u32,
}

impl Default for Fuel {
    fn default() -> Self {
        Fuel {
            cp_id: "CP-SIM-0001".into(),
            vendor: "LinkChargeHub".into(),
            model: "Sim-AC-7kW".into(),
            serial: "SN-SIM-0001".into(),
            firmware: "1.0.0-sim".into(),
            connector_id: 1,
            evse_id: 1,
            id_tag: "04A1B2C3D4".into(),
            id_tag_type: "ISO14443".into(),
            transaction_id: 1,
            seq_no: 0,
            meter_start: 0,
            energy_wh: 1250,
            power_w: 6900,
            voltage: 230,
            current_a: 30,
            soc: 42,
        }
    }
}

impl Fuel {
    pub fn apply(&mut self, patch: &serde_json::Value) {
        macro_rules! setstr {
            ($f:ident, $k:expr) => { if let Some(s) = patch.get($k).and_then(|v| v.as_str()) { self.$f = s.to_string(); } };
        }
        macro_rules! setnum {
            ($f:ident, $k:expr) => { if let Some(n) = patch.get($k).and_then(|v| v.as_u64()) { self.$f = n as _; } };
        }
        setstr!(cp_id, "cpId"); setstr!(vendor, "vendor"); setstr!(model, "model");
        setstr!(serial, "serial"); setstr!(firmware, "firmware");
        setstr!(id_tag, "idTag"); setstr!(id_tag_type, "idTagType");
        setnum!(connector_id, "connectorId"); setnum!(evse_id, "evseId");
        setnum!(transaction_id, "transactionId"); setnum!(meter_start, "meterStart");
        setnum!(energy_wh, "energyWh"); setnum!(power_w, "powerW");
        setnum!(voltage, "voltage"); setnum!(current_a, "currentA"); setnum!(soc, "soc");
    }

    fn meter_samples(&self) -> serde_json::Value {
        json!([{ "value": self.energy_wh.to_string(), "measurand": "Energy.Active.Import.Register", "unit": "Wh" },
               { "value": self.power_w.to_string(), "measurand": "Power.Active.Import", "unit": "W" },
               { "value": self.current_a.to_string(), "measurand": "Current.Import", "unit": "A" },
               { "value": self.voltage.to_string(), "measurand": "Voltage", "unit": "V" },
               { "value": self.soc.to_string(), "measurand": "SoC", "unit": "Percent" }])
    }
    fn sampled(&self) -> serde_json::Value {
        json!([{ "value": self.energy_wh.to_string(), "measurand": "Energy.Active.Import.Register" },
               { "value": self.power_w.to_string(), "measurand": "Power.Active.Import" },
               { "value": self.soc.to_string(), "measurand": "SoC" }])
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ActionDef {
    pub key: String,
    pub action: String,
    pub label: String,
    pub group: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

fn def(key: &str, action: &str, group: &str, hint: &str) -> ActionDef {
    ActionDef { key: key.into(), action: action.into(), label: action.into(), group: group.into(), hint: Some(hint.into()) }
}

/// 充电桩侧动作（虚拟桩发给外部 CSMS，或在本地 CSMS 里被自检观察）
pub fn cp_actions(v: &str) -> Vec<ActionDef> {
    if v == V201 {
        vec![
            def("BootNotification", "BootNotification", "lifecycle", "上电注册，携带 ChargingStation 设备信息"),
            def("Heartbeat", "Heartbeat", "lifecycle", "保活"),
            def("StatusNotification", "StatusNotification", "lifecycle", "上报 EVSE / 枪口状态"),
            def("Authorize", "Authorize", "transaction", "idToken 鉴权"),
            def("TransactionEvent:Started", "TransactionEvent", "transaction", "TransactionEvent Started"),
            def("TransactionEvent:Updated", "TransactionEvent", "transaction", "TransactionEvent Updated"),
            def("TransactionEvent:Ended", "TransactionEvent", "transaction", "TransactionEvent Ended"),
            def("MeterValues", "MeterValues", "meter", "独立电量上报通道"),
            def("SecurityEventNotification", "SecurityEventNotification", "misc", "安全事件上报"),
            def("DataTransfer", "DataTransfer", "misc", "厂商自定义透传"),
        ]
    } else {
        vec![
            def("BootNotification", "BootNotification", "lifecycle", "上电注册，CSMS 必须返回 Accepted"),
            def("Heartbeat", "Heartbeat", "lifecycle", "保活，确认链路与时间同步"),
            def("StatusNotification", "StatusNotification", "lifecycle", "上报枪口状态"),
            def("Authorize", "Authorize", "transaction", "刷卡鉴权"),
            def("StartTransaction", "StartTransaction", "transaction", "启动充电"),
            def("MeterValues", "MeterValues", "meter", "上报电表读数"),
            def("StopTransaction", "StopTransaction", "transaction", "结束充电并结算"),
            def("DataTransfer", "DataTransfer", "misc", "厂商自定义透传"),
            def("FirmwareStatusNotification", "FirmwareStatusNotification", "misc", "OTA 回执"),
        ]
    }
}

/// CSMS 侧动作（本地 Mock CSMS 下发给真实桩）
pub fn csms_actions(v: &str) -> Vec<ActionDef> {
    if v == V201 {
        vec![
            def("RequestStartTransaction", "RequestStartTransaction", "transaction", "2.0.1 远程启动"),
            def("RequestStopTransaction", "RequestStopTransaction", "transaction", "远程停止事务"),
            def("Reset", "Reset", "lifecycle", "远程重启"),
            def("GetVariables", "GetVariables", "lifecycle", "按 Component + Variable 读取配置"),
            def("TriggerMessage", "TriggerMessage", "misc", "要求桩补发指定消息"),
            def("UnlockConnector", "UnlockConnector", "misc", "远程解锁枪口"),
            def("ChangeAvailability", "ChangeAvailability", "misc", "切换可用性"),
            def("GetReport", "GetReport", "misc", "拉取配置清单报告"),
            def("ClearCache", "ClearCache", "misc", "清空鉴权缓存"),
        ]
    } else {
        vec![
            def("RemoteStartTransaction", "RemoteStartTransaction", "transaction", "下发远程启动"),
            def("RemoteStopTransaction", "RemoteStopTransaction", "transaction", "远程停止"),
            def("Reset", "Reset", "lifecycle", "远程重启（Soft / Hard）"),
            def("GetConfiguration", "GetConfiguration", "lifecycle", "读取全部配置项"),
            def("ChangeConfiguration", "ChangeConfiguration", "lifecycle", "修改配置项"),
            def("TriggerMessage", "TriggerMessage", "misc", "要求桩补发指定消息"),
            def("UnlockConnector", "UnlockConnector", "misc", "远程解锁枪口"),
            def("ChangeAvailability", "ChangeAvailability", "misc", "切换可用状态"),
            def("ClearCache", "ClearCache", "misc", "清空鉴权缓存"),
        ]
    }
}

/// 构造桩发往 CSMS 的 CALL 载荷。key 支持 "TransactionEvent:Started" 这种带阶段的写法。
pub fn build_cp_payload(v: &str, key: &str, f: &Fuel) -> serde_json::Value {
    let now = chrono::Utc::now().to_rfc3339();
    if v == V201 {
        match key {
            "BootNotification" => json!({ "chargingStation": { "model": f.model, "vendorName": f.vendor, "serialNumber": f.serial, "firmwareVersion": f.firmware }, "reason": "PowerUp" }),
            "Heartbeat" => json!({}),
            "StatusNotification" => json!({ "timestamp": now, "connectorStatus": "Available", "evseId": f.evse_id, "connectorId": f.connector_id }),
            "Authorize" => json!({ "idToken": { "idToken": f.id_tag, "type": f.id_tag_type } }),
            "TransactionEvent:Started" => json!({ "eventType": "Started", "timestamp": now, "triggerReason": "Authorized", "seqNo": f.seq_no + 1, "transactionInfo": { "transactionId": f.transaction_id.to_string(), "chargingState": "Charging" }, "idToken": { "idToken": f.id_tag, "type": f.id_tag_type }, "evse": { "id": f.evse_id, "connectorId": f.connector_id }, "meterValue": [{ "timestamp": now, "sampledValue": f.sampled() }] }),
            "TransactionEvent:Updated" => json!({ "eventType": "Updated", "timestamp": now, "triggerReason": "MeterValuePeriodic", "seqNo": f.seq_no + 1, "transactionInfo": { "transactionId": f.transaction_id.to_string(), "chargingState": "Charging" }, "meterValue": [{ "timestamp": now, "sampledValue": f.sampled() }] }),
            "TransactionEvent:Ended" => json!({ "eventType": "Ended", "timestamp": now, "triggerReason": "RemoteStop", "seqNo": f.seq_no + 1, "transactionInfo": { "transactionId": f.transaction_id.to_string(), "chargingState": "Idle", "stoppedReason": "Remote" }, "meterValue": [{ "timestamp": now, "sampledValue": f.sampled() }] }),
            "MeterValues" => json!({ "evseId": f.evse_id, "meterValue": [{ "timestamp": now, "sampledValue": f.sampled() }] }),
            "SecurityEventNotification" => json!({ "type": "SettingSystemTime", "timestamp": now, "techInfo": "clock synced by simulator" }),
            "DataTransfer" => json!({ "vendorId": "com.linkchargehub", "messageId": "1", "data": f.cp_id }),
            _ => json!({}),
        }
    } else {
        match key {
            "BootNotification" => json!({ "chargePointVendor": f.vendor, "chargePointModel": f.model, "chargeBoxSerialNumber": f.serial, "chargePointSerialNumber": f.serial, "firmwareVersion": f.firmware, "meterType": "AC", "meterSerialNumber": f.serial }),
            "Heartbeat" => json!({}),
            "StatusNotification" => json!({ "connectorId": f.connector_id, "status": "Available", "errorCode": "NoError", "timestamp": now }),
            "Authorize" => json!({ "idTag": f.id_tag }),
            "StartTransaction" => json!({ "connectorId": f.connector_id, "idTag": f.id_tag, "meterStart": f.meter_start, "timestamp": now }),
            "MeterValues" => json!({ "connectorId": f.connector_id, "transactionId": f.transaction_id, "meterValue": [{ "timestamp": now, "sampledValue": f.meter_samples() }] }),
            "StopTransaction" => json!({ "transactionId": f.transaction_id, "meterStop": f.meter_start + f.energy_wh, "timestamp": now, "reason": "Local", "idTag": f.id_tag, "transactionData": [{ "timestamp": now, "sampledValue": f.meter_samples() }] }),
            "DataTransfer" => json!({ "vendorId": "com.linkchargehub", "messageId": "1", "data": f.cp_id }),
            "FirmwareStatusNotification" => json!({ "status": "Installed" }),
            _ => json!({}),
        }
    }
}

/// 构造 CSMS 发往充电桩的 CALL 载荷。
pub fn build_csms_payload(v: &str, key: &str, f: &Fuel) -> serde_json::Value {
    if v == V201 {
        match key {
            "RequestStartTransaction" => json!({ "remoteStartId": 1001, "idToken": { "idToken": f.id_tag, "type": f.id_tag_type }, "evseId": f.evse_id }),
            "RequestStopTransaction" => json!({ "transactionId": f.transaction_id.to_string() }),
            "Reset" => json!({ "type": "Immediate" }),
            "GetVariables" => json!({ "getVariableData": [{ "component": { "name": "OCPPCommunicationSecurity" }, "variable": { "name": "HeartbeatInterval" } }] }),
            "TriggerMessage" => json!({ "requestedMessage": "BootNotification" }),
            "UnlockConnector" => json!({ "evseId": f.evse_id, "connectorId": f.connector_id }),
            "ChangeAvailability" => json!({ "operationalStatus": "Inoperative", "evse": { "id": f.evse_id } }),
            "GetReport" => json!({ "requestId": 1, "reportBase": "ConfigurationInventory" }),
            "ClearCache" => json!({}),
            _ => json!({}),
        }
    } else {
        match key {
            "RemoteStartTransaction" => json!({ "idTag": f.id_tag, "connectorId": f.connector_id }),
            "RemoteStopTransaction" => json!({ "transactionId": f.transaction_id }),
            "Reset" => json!({ "type": "Soft" }),
            "GetConfiguration" => json!({}),
            "ChangeConfiguration" => json!({ "key": "HeartbeatInterval", "value": "120" }),
            "TriggerMessage" => json!({ "requestedMessage": "BootNotification", "connectorId": f.connector_id }),
            "UnlockConnector" => json!({ "connectorId": f.connector_id }),
            "ChangeAvailability" => json!({ "connectorId": f.connector_id, "type": "Inoperative" }),
            "ClearCache" => json!({}),
            _ => json!({}),
        }
    }
}
