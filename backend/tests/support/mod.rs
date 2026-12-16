//! 用内存连接模拟宿主，驱动插件的真实会话和回调

use cpr_account_probe::{manifest, plugin};
use gateway_plugin_sdk::{
    CallBudgets, CallContext, Frame, Handshake, Message, PROTOCOL_VERSION, Stage,
    client::{PluginSession, SessionConfig, read_frame, write_frame},
};
use serde_json::{Value, json};
use tokio::io::DuplexStream;

pub struct Peer {
    socket: DuplexStream,
    id: u64,
}

impl Peer {
    pub async fn start() -> Self {
        let mut peer = Self::cold().await;
        peer.api("GET", "api/health", None).await;
        peer.load_state(Value::Null).await;
        assert_eq!(
            peer.api_result().await,
            (200, json!({"accounts":[],"lastUsedMs":{}}))
        );
        peer
    }

    // 首次读取两本账，最后使用时间从空的开始
    pub async fn load_state(&mut self, markers: Value) {
        self.load_from("marker_health", markers).await;
        self.load_from("last_used", Value::Null).await;
    }

    pub async fn load_from(&mut self, namespace: &str, record: Value) {
        let (id, params, _) = self.callback("host.state.get").await;
        assert_eq!(params, json!({"namespace":namespace,"key":"accounts"}));
        self.answer(id, json!({"record":record}), vec![]).await;
    }

    pub async fn save_state(&mut self, expected: Value, version: u64) -> Value {
        self.save_to("marker_health", expected, version).await
    }

    pub async fn save_to(&mut self, namespace: &str, expected: Value, version: u64) -> Value {
        let (id, params, _) = self.callback("host.state.put").await;
        assert_eq!(params["namespace"], namespace);
        assert_eq!(params["key"], "accounts");
        assert_eq!(params["expected_version"], expected);
        self.answer(id, json!({"version":version}), vec![]).await;
        json!({"version":version,"schema_version":1,"value":params["value"]})
    }

    pub async fn cold() -> Self {
        Self::with_clock(|| 1797343643287).await
    }

    pub async fn with_clock(now: fn() -> u64) -> Self {
        let (socket, transport) = tokio::io::duplex(65_536);
        tokio::spawn(async move {
            let (reader, writer) = tokio::io::split(transport);
            let mut session = PluginSession::accept(reader, writer, SessionConfig::default())
                .await
                .unwrap();
            session
                .set_call_budgets(CallBudgets::from([(Stage::Management, 180_000)]))
                .unwrap();
            session
                .run(plugin(manifest().unwrap(), now).unwrap())
                .await
                .unwrap();
        });
        let mut peer = Self { socket, id: 0 };
        peer.send(Frame::control(Message::Hello {
            handshake: Handshake {
                protocol_version: PROTOCOL_VERSION,
                artifact_sha256: "a".repeat(64),
                plugin_id: "zhoupb.account-probe".into(),
                instance_id: "test".into(),
                generation: 1,
                incarnation: "session".into(),
                configuration: json!({}),
                contributes: manifest().unwrap().contributes,
            },
        }))
        .await;
        assert!(matches!(
            peer.receive().await.message,
            Message::Ready { .. }
        ));
        peer
    }

    pub async fn send(&mut self, frame: Frame) {
        write_frame(&mut self.socket, &frame).await.unwrap();
    }

    pub async fn receive(&mut self) -> Frame {
        loop {
            let frame = read_frame(&mut self.socket).await.unwrap();
            match frame.message {
                Message::Resume { id, epoch } => {
                    self.send(Frame::control(Message::Resumed { id, epoch }))
                        .await
                }
                Message::Suspend { .. } | Message::CallbackConsumed { .. } => (),
                _ => return frame,
            }
        }
    }

    pub async fn start_call(
        &mut self,
        method: &str,
        stage: Stage,
        params: Value,
        payload: Vec<u8>,
    ) {
        self.id += 2;
        let id = self.id - 1;
        self.send(Frame {
            message: Message::Call {
                id,
                method: method.into(),
                context: CallContext {
                    request: None,
                    call_id: id,
                    instance_id: "test".into(),
                    generation: 1,
                    incarnation: "session".into(),
                    stage,
                    timeout_ms: if stage == Stage::Management {
                        180_000
                    } else if stage == Stage::Observation {
                        2_000
                    } else {
                        5_000
                    },
                    resource_stream: matches!(stage, Stage::Request | Stage::Attempt),
                    resource_scope_id: "scope".into(),
                    request_id: Some("request".into()),
                    attempt_id: None,
                    account_id: params["account_id"].as_str().map(str::to_owned),
                    credential_revision: None,
                },
                params,
            },
            payload,
        })
        .await;
        if matches!(stage, Stage::Request | Stage::Attempt) {
            self.send(Frame::control(Message::Credit {
                id,
                bytes: 1024,
                frames: 2,
            }))
            .await;
        }
    }

    pub async fn call(
        &mut self,
        method: &str,
        stage: Stage,
        params: Value,
        payload: Vec<u8>,
    ) -> Frame {
        self.start_call(method, stage, params, payload).await;
        self.result().await
    }

    pub async fn api(&mut self, method: &str, path: &str, body: Option<Value>) {
        let params = json!({"method":method,"path":path,"query":"","content_type":body.as_ref().map(|_| "application/json")});
        self.start_call(
            "management.handle",
            Stage::Management,
            params,
            body.map_or_else(Vec::new, |v| serde_json::to_vec(&v).unwrap()),
        )
        .await;
    }

    pub async fn api_result(&mut self) -> (u64, Value) {
        let frame = self.result().await;
        let Message::Result { result, .. } = frame.message else {
            unreachable!()
        };
        assert_eq!(result["content_type"], "application/json");
        (
            result["status"].as_u64().unwrap(),
            serde_json::from_slice(&frame.payload).unwrap(),
        )
    }

    pub async fn callback(&mut self, method: &str) -> (u64, Value, Vec<u8>) {
        let frame = self.receive().await;
        let Message::Callback {
            id,
            parent_id,
            method: actual,
            params,
        } = frame.message
        else {
            panic!("预期回调 {method}，实际为 {:?}", frame.message)
        };
        assert_eq!(parent_id, self.id - 1);
        assert_eq!(actual, method);
        (id, params, frame.payload)
    }

    pub async fn reject(&mut self, id: u64, message: &str) {
        let error =
            gateway_plugin_sdk::PluginFault::new(gateway_plugin_sdk::ErrorCode::Rejected, message);
        self.send(Frame::control(Message::Error { id, error }))
            .await;
    }

    pub async fn answer(&mut self, id: u64, result: Value, payload: Vec<u8>) {
        self.send(Frame {
            message: Message::Result { id, result },
            payload,
        })
        .await;
    }

    pub async fn result(&mut self) -> Frame {
        let frame = self.receive().await;
        assert!(
            matches!(frame.message, Message::Result {id, ..} if id == self.id - 1),
            "{:?}",
            frame.message
        );
        frame
    }
}
