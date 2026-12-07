//! Native mobile history transfer. Only persisted batches count as complete.
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;
use tokio::sync::{mpsc, watch};
use zalo_proto::{
    WsHandle, ZaloClient,
    sync_codec::{self, CodecLimits},
};
use zalo_store::{DbConversation, ZaloDb, thread_type};
use zeroize::Zeroizing;

#[derive(Default)]
pub struct BatchTracker {
    persisted: BTreeSet<u32>,
    total: Option<u32>,
}

impl BatchTracker {
    pub fn persisted(&mut self, index: u32, is_last: bool) -> anyhow::Result<()> {
        anyhow::ensure!(
            index < 10_000,
            "Quá nhiều đợt dữ liệu trong một phiên đồng bộ."
        );
        if let Some(total) = self.total {
            anyhow::ensure!(
                index < total && (!is_last || index + 1 == total),
                "Thứ tự kết thúc dữ liệu không hợp lệ."
            );
        }
        if is_last {
            anyhow::ensure!(
                self.persisted.iter().all(|i| *i <= index),
                "Đợt kết thúc thiếu dữ liệu."
            );
            self.total = Some(index + 1);
        }
        self.persisted.insert(index);
        Ok(())
    }
    pub fn complete(&self) -> bool {
        self.total
            .is_some_and(|n| self.persisted.len() == n as usize)
    }
}

pub fn mobile_status_text(status: i64) -> &'static str {
    match status {
        1 => "Điện thoại đang chuẩn bị lịch sử...",
        2 => "Mở Zalo trên điện thoại để tiếp tục đồng bộ.",
        3 => "Mở Zalo trên điện thoại và xác nhận đồng bộ.",
        4 | 5 => "Điện thoại đã xác nhận, đang chuẩn bị lịch sử...",
        6 => "Bạn đã từ chối đồng bộ trên điện thoại.",
        7 => "Đồng bộ đã bị hủy trên điện thoại.",
        8 => "Điện thoại đang bận. Hãy thử lại sau.",
        9 => "Điện thoại không đủ dung lượng để chuẩn bị lịch sử.",
        10 => "Zalo trên điện thoại đã đăng xuất.",
        _ => "Đang chờ phản hồi từ điện thoại...",
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub enum SyncPhase {
    WaitingForPhone,
    Downloading,
    Complete,
    Partial,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct SyncProgress {
    pub phase: SyncPhase,
    pub messages: usize,
    pub conversations: usize,
    pub detail: String,
}

impl SyncProgress {
    pub fn active(&self) -> bool {
        matches!(
            self.phase,
            SyncPhase::WaitingForPhone | SyncPhase::Downloading
        )
    }
}

fn completed_progress(
    messages: usize,
    conversations: usize,
    skipped: usize,
    missing_users: usize,
) -> SyncProgress {
    let mut detail = format!("Đã lưu {messages} tin nhắn từ {conversations} hội thoại.");
    if skipped > 0 {
        detail.push_str(&format!(
            " Còn {skipped} hội thoại chưa được đồng bộ vì chưa đối chiếu được định danh."
        ));
    }
    if missing_users > 0 {
        detail.push_str(&format!(" Còn {missing_users} định danh người tham gia chưa đối chiếu được; một số tên người gửi, trích dẫn, nhắc tên hoặc danh thiếp chưa đầy đủ."));
    }
    SyncProgress {
        phase: if skipped == 0 && missing_users == 0 {
            SyncPhase::Complete
        } else {
            SyncPhase::Partial
        },
        messages,
        conversations,
        detail,
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct SyncQuery {
    pub partition: String,
    pub from: u64,
    pub to: u64,
    pub limit: i64,
}

pub fn build_sync_request(
    id: &str,
    identity: &str,
    ephemeral: &str,
    name: &str,
    kind: &str,
    queries: &[SyncQuery],
    index: u64,
) -> anyhow::Result<serde_json::Value> {
    anyhow::ensure!(
        !id.is_empty() && !identity.is_empty() && !ephemeral.is_empty(),
        "Thiếu khóa đồng bộ."
    );
    anyhow::ensure!(
        matches!(kind, "conversation" | "message") && !queries.is_empty() && queries.len() <= 20,
        "Phạm vi đồng bộ không hợp lệ."
    );
    anyhow::ensure!(
        queries.iter().all(|q| q.from <= q.to
            && q.to <= 9_007_199_254_740_991
            && (q.limit == -1 || q.limit > 0)),
        "Khoảng lịch sử không hợp lệ."
    );
    Ok(serde_json::json!({
        "syncId":id,"syncType":0,"ik":identity,"ek":ephemeral,"toDevice":0,
        "tempKey":"","deviceName":name,"req":{"type":kind,"priority":1,"queries":queries,"batchSize":2000},
        "ver":1,"ussidx":index
    }))
}

pub fn sync_message_to_db(
    db: &zalo_store::ZaloDb,
    own_uid: &str,
    partition: &str,
    message: &zalo_proto::sync_codec::SyncMessage,
) -> anyhow::Result<zalo_store::DbMessage> {
    use serde_json::{Value, json};
    use zalo_proto::models::{RawZaloMessage, ThreadType, ZaloMessage};
    let (group, id) = parse_partition(partition)?;
    let positive_global_id = message.global_id.parse::<u64>().is_ok_and(|id| id > 0);
    anyhow::ensure!(
        positive_global_id || message.client_id != 0,
        "Tin nhắn không có định danh."
    );
    let timestamp = i64::try_from(message.timestamp)?;
    let meta = message.meta.clone().unwrap_or_else(|| json!({}));
    let attachment = meta
        .get("attachsList")
        .and_then(Value::as_array)
        .and_then(|a| a.first());
    let content = if message.msg_type == 0 {
        attachment
            .filter(|a| a.get("action").and_then(Value::as_str) == Some("rtf"))
            .cloned()
            .unwrap_or_else(|| Value::String(message.content.clone()))
    } else {
        attachment
            .cloned()
            .unwrap_or_else(|| Value::String(message.content.clone()))
    };
    let kind = match message.msg_type {
        0 => "webchat",
        2 => "chat.doodle",
        3 | 4 | 31 => "chat.photo",
        6 => "chat.voice",
        10 => "chat.sticker",
        12 => "chat.recommended",
        15 => "chat.list.action",
        18 => "chat.location.new",
        19 => "chat.video.msg",
        20 => "chat.info",
        21 => "chat.ecard",
        22 => "share.file",
        23 => "chat.gif",
        24 => "chat.webcontent",
        25 => "chat.video.live.msg",
        26 => "chat.poll",
        33 => "chat.delete",
        36 => "chat.undo",
        53 => "chat.webcontent.v2",
        _ => "",
    };
    let kind = if kind.is_empty() {
        format!("sync.unknown.{}", message.msg_type)
    } else {
        kind.to_string()
    };
    let self_message = message.sender_id == own_uid || message.sender_id == "0";
    let raw: RawZaloMessage = serde_json::from_value(json!({
        "msgId":if positive_global_id{message.global_id.as_str()}else{""},"cliMsgId":message.client_id.to_string(),"msgType":kind,
        "uidFrom":if self_message {own_uid}else{message.sender_id.as_str()},
        "idTo":if group || self_message {id}else{own_uid},"ts":timestamp,
        "content":content,"quote":meta.get("quote"),"mentions":meta.get("mentionsList").cloned().unwrap_or_else(||json!([])),
        "propertyExt":meta.get("property"),"ttl":meta.get("ttl").and_then(Value::as_i64).unwrap_or(0),
        "src":"sync_mobile_db"
    }))?;
    let mut proto = ZaloMessage::from_raw(
        own_uid,
        raw,
        if group {
            ThreadType::Group
        } else {
            ThreadType::User
        },
    );
    proto.thread_id = id.to_string();
    let mut row = crate::runtime::proto_msg_to_db(&proto, db, own_uid);
    let mut extra: Value = serde_json::from_str(&row.extra_json).unwrap_or_else(|_| json!({}));
    if !extra.is_object() {
        extra = json!({});
    }
    extra["mobile_sync"] = json!({"message":message,"partition":partition});
    row.extra_json = extra.to_string();
    if row.uid_from.is_empty() {
        row.sender_name = "Người gửi chưa đối chiếu được".into();
    }
    Ok(row)
}

pub fn parse_partition(partition: &str) -> anyhow::Result<(bool, &str)> {
    let (group, id) = if let Some(id) = partition.strip_prefix("oneone/") {
        (false, id)
    } else if let Some(id) = partition.strip_prefix("group/") {
        (true, id)
    } else {
        anyhow::bail!("Loại hội thoại đồng bộ không hợp lệ.")
    };
    anyhow::ensure!(
        !id.trim().is_empty() && !id.contains('/'),
        "Định danh hội thoại không hợp lệ."
    );
    Ok((group, id))
}

type ClassifiedIds = (Vec<(String, i32, String)>, BTreeSet<(String, i32)>);
fn classify_conversation_ids(
    items: &[(String, i32)],
    map: &BTreeMap<(String, i32), String>,
) -> ClassifiedIds {
    let mut known = Vec::new();
    let mut unresolved = BTreeSet::new();
    for (id, tt) in items {
        if let Some(local) = map.get(&(id.clone(), *tt)).filter(|id| !id.is_empty()) {
            known.push((id.clone(), *tt, local.clone()));
        } else {
            unresolved.insert((id.clone(), *tt));
        }
    }
    (known, unresolved)
}

fn normalize_sync_message(
    message: &zalo_proto::sync_codec::SyncMessage,
    map: &BTreeMap<(String, i32), String>,
    missing: &mut BTreeSet<String>,
) -> zalo_proto::sync_codec::SyncMessage {
    let mut lookup = |id: &str| {
        if id == "0" || id == "-1" {
            id.to_string()
        } else {
            match map
                .get(&(id.to_string(), thread_type::USER))
                .filter(|local| !local.is_empty())
            {
                Some(local) => local.clone(),
                None => {
                    if !id.is_empty() {
                        missing.insert(id.to_string());
                    }
                    String::new()
                }
            }
        }
    };
    let mut message = message.clone();
    message.sender_id = lookup(&message.sender_id);
    if let Some(meta) = message.meta.as_mut() {
        if let Some(q) = meta.get_mut("quote").and_then(|v| v.get_mut("ownerId"))
            && let Some(id) = q.as_str()
        {
            *q = Value::String(lookup(id));
        }
        if let Some(mentions) = meta.get_mut("mentionsList").and_then(Value::as_array_mut) {
            for mention in mentions {
                if let Some(uid) = mention.get_mut("uid")
                    && let Some(id) = uid.as_str()
                {
                    *uid = Value::String(lookup(id));
                }
            }
        }
        if let Some(cards) = meta.get_mut("attachsList").and_then(Value::as_array_mut) {
            for card in cards {
                if matches!(
                    card.get("action").and_then(Value::as_str),
                    Some("recommened.user" | "recommened.vip")
                ) && let Some(uid) = card.get_mut("params")
                    && let Some(id) = uid.as_str()
                {
                    *uid = Value::String(lookup(id));
                }
            }
        }
    }
    message
}

fn validate_sync_ack(ack: &Value) -> anyhow::Result<()> {
    for value in [Some(ack), ack.get("data")].into_iter().flatten() {
        for key in ["error_code", "errorCode", "err", "code"] {
            if let Some(code) = value.get(key).and_then(|n| {
                n.as_i64()
                    .or_else(|| n.as_str().and_then(|s| s.parse().ok()))
            }) {
                anyhow::ensure!(
                    code == 0,
                    "Máy chủ từ chối yêu cầu đồng bộ (mã {code}). Mở Zalo trên điện thoại rồi thử lại."
                );
            }
        }
    }
    Ok(())
}

#[derive(Debug)]
struct SyncRequestTransportError {
    error: zalo_proto::ZaloError,
    revision: u64,
}
impl std::fmt::Display for SyncRequestTransportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Không gửi được yêu cầu đồng bộ. Kiểm tra kết nối rồi thử lại.")
    }
}
impl std::error::Error for SyncRequestTransportError {}

#[derive(Debug)]
struct PhoneStalledError;
impl std::fmt::Display for PhoneStalledError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Điện thoại tạm ngưng đồng bộ. Mở Zalo trên điện thoại để tiếp tục.")
    }
}
impl std::error::Error for PhoneStalledError {}

#[derive(Default)]
struct SyncRetryBudget {
    used: usize,
}
impl SyncRetryBudget {
    fn retry(&mut self, error: &zalo_proto::ZaloError) -> bool {
        if self.used >= 2
            || !matches!(
                error,
                zalo_proto::ZaloError::WebSocket(_) | zalo_proto::ZaloError::Timeout(_)
            )
        {
            return false;
        }
        self.used += 1;
        true
    }
}

type Notify = Arc<dyn Fn(SyncProgress) + Send + Sync>;
type Saved = Arc<dyn Fn() + Send + Sync>;

#[derive(Clone)]
struct SyncConnection {
    client: ZaloClient,
    ws: WsHandle,
    ready: bool,
    revision: u64,
}

#[derive(Clone)]
struct SyncTransport(Arc<watch::Sender<SyncConnection>>);
impl SyncTransport {
    fn new(client: ZaloClient, ws: WsHandle) -> Self {
        let (state, _) = watch::channel(SyncConnection {
            client,
            ws,
            ready: true,
            revision: 0,
        });
        Self(Arc::new(state))
    }
    fn snapshot(&self) -> SyncConnection {
        self.0.borrow().clone()
    }
    fn suspend(&self) {
        self.0.send_modify(|connection| connection.ready = false);
    }
    async fn wait_ready(&self) -> anyhow::Result<SyncConnection> {
        self.wait_ready_after(None).await
    }
    async fn wait_ready_after(&self, after: Option<u64>) -> anyhow::Result<SyncConnection> {
        let mut changes = self.0.subscribe();
        tokio::time::timeout(Duration::from_secs(180), async {
            loop {
                let connection = { changes.borrow_and_update().clone() };
                if connection.ready && after.is_none_or(|previous| connection.revision > previous) {
                    return Ok(connection);
                }
                changes
                    .changed()
                    .await
                    .map_err(|_| anyhow::anyhow!("Phiên đồng bộ đã đóng."))?;
            }
        })
        .await
        .map_err(|_| {
            anyhow::anyhow!(
                "Chưa khôi phục được kết nối để tiếp tục đồng bộ. Tin đã tải vẫn được giữ trên máy."
            )
        })?
    }
    fn stage(&self, client: ZaloClient, ws: WsHandle) -> bool {
        self.0.send_if_modified(|connection| {
            if connection.client.uid() != client.uid() {
                return false;
            }
            *connection = SyncConnection {
                client,
                ws,
                ready: false,
                revision: connection.revision,
            };
            true
        })
    }
    fn rebind(&self, client: ZaloClient, ws: WsHandle) -> bool {
        self.0.send_if_modified(|connection| {
            if connection.client.uid() != client.uid() {
                return false;
            }
            *connection = SyncConnection {
                client,
                ws,
                ready: true,
                revision: connection.revision.saturating_add(1),
            };
            true
        })
    }
}

pub struct MobileSyncHandle {
    input: mpsc::Sender<(String, Value)>,
    stop: watch::Sender<bool>,
    running: Arc<AtomicBool>,
    transport: SyncTransport,
}
impl MobileSyncHandle {
    pub fn stage_transport(&self, client: ZaloClient, ws: WsHandle) {
        if !self.transport.stage(client, ws) {
            self.cancel();
        }
    }
    pub fn suspend_transport(&self) {
        self.transport.suspend();
    }
    pub fn rebind_transport(&self, client: ZaloClient, ws: WsHandle) {
        if !self.transport.rebind(client, ws) {
            self.cancel();
        }
    }
    pub fn active(&self) -> bool {
        self.running.load(Ordering::Acquire)
    }
    pub fn control(&self, act: String, payload: Value) {
        if self.active() && self.input.try_send((act, payload)).is_err() {
            self.cancel();
        }
    }
    pub fn cancel(&self) {
        let _ = self.stop.send(true);
    }
}
impl Drop for MobileSyncHandle {
    fn drop(&mut self) {
        self.cancel();
    }
}

/// Starts one account-scoped transfer. Keys remain in memory; only public keys go on the wire.
pub fn start(
    client: ZaloClient,
    ws: WsHandle,
    db: ZaloDb,
    notify: Notify,
    saved: Saved,
) -> MobileSyncHandle {
    let (tx, rx) = mpsc::channel(256);
    let (stop, mut stopped) = watch::channel(false);
    let running = Arc::new(AtomicBool::new(true));
    let run_flag = running.clone();
    let transport = SyncTransport::new(client, ws);
    let actor_transport = transport.clone();
    tokio::spawn(async move {
        let mut transfer = Transfer {
            transport: actor_transport,
            db,
            notify,
            saved,
            messages: 0,
            conversations: BTreeSet::new(),
            local_ids: BTreeMap::new(),
            unresolved: BTreeSet::new(),
            unmapped_users: BTreeSet::new(),
            sync_id: None,
        };
        let result = tokio::select! {
            result=transfer.run(rx)=>result,
            _=stopped.changed()=>Err(anyhow::anyhow!("cancelled")),
        };
        let cancelled = *stopped.borrow();
        if let Some(id) = transfer.sync_id.take() {
            let reason = if cancelled {
                0
            } else if result.is_ok() {
                1
            } else {
                2
            };
            let ws = transfer.ws();
            tokio::spawn(async move {
                let _ = tokio::time::timeout(
                    Duration::from_secs(5),
                    ws.ack_delete_sync_session(&id, 0, reason),
                )
                .await;
            });
        }
        run_flag.store(false, Ordering::Release);
        match result {
            Ok(()) => {
                let progress = completed_progress(
                    transfer.messages,
                    transfer.conversations.len(),
                    transfer.unresolved.len(),
                    transfer.unmapped_users.len(),
                );
                transfer.report(progress);
            }
            Err(_) if cancelled => transfer.progress(
                SyncPhase::Cancelled,
                "Đã hủy đồng bộ. Tin đã tải vẫn được giữ trên máy.".into(),
            ),
            Err(error) => transfer.progress(SyncPhase::Failed, error.to_string()),
        }
    });
    MobileSyncHandle {
        input: tx,
        stop,
        running,
        transport,
    }
}

struct Transfer {
    transport: SyncTransport,
    db: ZaloDb,
    notify: Notify,
    saved: Saved,
    messages: usize,
    conversations: BTreeSet<(String, i32)>,
    local_ids: BTreeMap<(String, i32), String>,
    unresolved: BTreeSet<(String, i32)>,
    unmapped_users: BTreeSet<String>,
    sync_id: Option<String>,
}

impl Transfer {
    async fn connection(&self) -> anyhow::Result<SyncConnection> {
        if !self.transport.snapshot().ready {
            self.progress(
                SyncPhase::Downloading,
                "Đang kết nối lại để tiếp tục đồng bộ...".into(),
            );
        }
        self.transport.wait_ready().await
    }
    fn client(&self) -> ZaloClient {
        self.transport.snapshot().client
    }
    fn ws(&self) -> WsHandle {
        self.transport.snapshot().ws
    }
    fn report(&self, progress: SyncProgress) {
        if let Ok(mut stored) = serde_json::to_value(&progress) {
            stored["updated_at"] = serde_json::json!(chrono::Utc::now().timestamp_millis());
            if self
                .db
                .set_kv("mobile_sync_progress", &stored.to_string())
                .is_err()
            {
                tracing::warn!("Could not persist mobile sync status");
            }
        }
        (self.notify)(progress);
    }
    fn progress(&self, phase: SyncPhase, detail: String) {
        self.report(SyncProgress {
            phase,
            messages: self.messages,
            conversations: self.conversations.len(),
            detail,
        });
    }
    async fn run(&mut self, mut input: mpsc::Receiver<(String, Value)>) -> anyhow::Result<()> {
        use zalo_proto::sync_crypto::KeyPair;
        let identity = KeyPair::generate();
        self.progress(
            SyncPhase::WaitingForPhone,
            "Đang chuẩn bị đồng bộ lịch sử...".into(),
        );
        self.prepare_id_map().await?;
        self.progress(SyncPhase::WaitingForPhone, mobile_status_text(3).into());
        let mut request_index = 1;
        self.receive_with_recovery(
            &identity,
            "conversation",
            vec![SyncQuery {
                partition: String::new(),
                from: 0,
                to: 9_007_199_254_740_991,
                limit: -1,
            }],
            &mut request_index,
            &mut input,
        )
        .await?;
        let partitions: Vec<_> = self
            .conversations
            .iter()
            .map(|(id, tt)| {
                format!(
                    "{}/{id}",
                    if *tt == thread_type::GROUP {
                        "group"
                    } else {
                        "oneone"
                    }
                )
            })
            .collect();
        for group in partitions.chunks(20) {
            let queries = group
                .iter()
                .map(|p| SyncQuery {
                    partition: p.clone(),
                    from: 0,
                    to: 9_007_199_254_740_991,
                    limit: -1,
                })
                .collect();
            self.receive_with_recovery(
                &identity,
                "message",
                queries,
                &mut request_index,
                &mut input,
            )
            .await?;
        }
        Ok(())
    }

    async fn receive_with_recovery(
        &mut self,
        identity: &zalo_proto::sync_crypto::KeyPair,
        kind: &str,
        queries: Vec<SyncQuery>,
        request_index: &mut u64,
        input: &mut mpsc::Receiver<(String, Value)>,
    ) -> anyhow::Result<()> {
        let mut budget = SyncRetryBudget::default();
        let mut stall_retries = 0usize;
        loop {
            let index = *request_index;
            *request_index = request_index.saturating_add(1);
            match self
                .receive_session(identity, kind, queries.clone(), index, input)
                .await
            {
                Ok(()) => return Ok(()),
                Err(error) => {
                    if error.downcast_ref::<PhoneStalledError>().is_some() {
                        if stall_retries >= 40 {
                            anyhow::bail!(
                                "Điện thoại chưa gửi đủ lịch sử. Mở Zalo trên điện thoại rồi thử đồng bộ lại."
                            );
                        }
                        stall_retries += 1;
                        self.progress(
                            SyncPhase::WaitingForPhone,
                            "Mở Zalo trên điện thoại để tiếp tục đồng bộ.".into(),
                        );
                        let connection = self.transport.wait_ready_after(None).await?;
                        if let Some(id) = self.sync_id.take() {
                            let ws = connection.ws;
                            tokio::spawn(async move {
                                let _ = tokio::time::timeout(
                                    Duration::from_secs(5),
                                    ws.ack_delete_sync_session(&id, 0, 2),
                                )
                                .await;
                            });
                        }
                        tokio::time::sleep(Duration::from_secs(3)).await;
                        continue;
                    }
                    let Some(request_error) = error.downcast_ref::<SyncRequestTransportError>()
                    else {
                        return Err(error);
                    };
                    if !budget.retry(&request_error.error) {
                        return Err(error);
                    }
                    let after = matches!(request_error.error, zalo_proto::ZaloError::WebSocket(_))
                        .then_some(request_error.revision);
                    self.progress(SyncPhase::Downloading, "Đang khôi phục kết nối cho phần lịch sử chưa tải; tin đã lưu được giữ nguyên...".into());
                    let connection = self.transport.wait_ready_after(after).await?;
                    if let Some(id) = self.sync_id.take() {
                        let ws = connection.ws;
                        tokio::spawn(async move {
                            let _ = tokio::time::timeout(
                                Duration::from_secs(5),
                                ws.ack_delete_sync_session(&id, 0, 2),
                            )
                            .await;
                        });
                    }
                    tokio::time::sleep(Duration::from_secs(1)).await;
                }
            }
        }
    }

    async fn receive_session(
        &mut self,
        identity: &zalo_proto::sync_crypto::KeyPair,
        kind: &str,
        queries: Vec<SyncQuery>,
        index: u64,
        input: &mut mpsc::Receiver<(String, Value)>,
    ) -> anyhow::Result<()> {
        use zalo_proto::{
            signal::encode_wire_b64,
            sync_crypto::{self, KeyPair},
        };
        let ephemeral = KeyPair::generate();
        let id: String = ephemeral.public_key[1..17]
            .iter()
            .map(|v| format!("{v:02x}"))
            .collect();
        self.sync_id = Some(id.clone());
        let payload = build_sync_request(
            &id,
            &encode_wire_b64(&identity.public_key),
            &encode_wire_b64(&ephemeral.public_key),
            &zalo_proto::desktop_computer_name(),
            kind,
            &queries,
            index,
        )?;
        let connection = self.connection().await?;
        let revision = connection.revision;
        let ack = connection
            .ws
            .send_mobile_sync_request(payload)
            .await
            .map_err(|error| SyncRequestTransportError { error, revision })?;
        validate_sync_ack(&ack)?;
        let mut pending = BTreeMap::<u32, Value>::new();
        let mut next = 0;
        let mut tracker = BatchTracker::default();
        let mut record = None;
        let mut deadline = tokio::time::Instant::now() + Duration::from_secs(180);
        let mut can_auto_resume = false;
        loop {
            let (act, payload) = tokio::select! {
                value=input.recv()=>value.ok_or_else(||anyhow::anyhow!("Phiên đồng bộ đã đóng."))?,
                _=tokio::time::sleep_until(deadline)=>{
                    if can_auto_resume {
                        return Err(PhoneStalledError.into());
                    }
                    anyhow::bail!("Điện thoại chưa gửi đủ lịch sử. Mở Zalo trên điện thoại rồi thử đồng bộ lại.");
                }
            };
            if payload.get("syncId").and_then(Value::as_str) != Some(id.as_str()) {
                continue;
            }
            if act == "transfer_status" {
                if payload.get("fromDevice").and_then(Value::as_i64) != Some(0) {
                    continue;
                }
                let status = payload.get("status").and_then(Value::as_i64).unwrap_or(0);
                anyhow::ensure!(
                    !(6..=10).contains(&status),
                    "{}",
                    mobile_status_text(status)
                );
                self.progress(
                    SyncPhase::WaitingForPhone,
                    mobile_status_text(status).into(),
                );
                if status == 2 {
                    // Phone app went to background / screen locked: wait briefly, then re-issue
                    // sync request so reopening Zalo on phone resumes automatically.
                    can_auto_resume = true;
                    deadline = tokio::time::Instant::now() + Duration::from_secs(15);
                } else if matches!(status, 1 | 4 | 5) {
                    can_auto_resume = true;
                    deadline = tokio::time::Instant::now() + Duration::from_secs(45);
                } else {
                    deadline = tokio::time::Instant::now() + Duration::from_secs(180);
                }
                continue;
            }
            if !matches!(act.as_str(), "upload_batch" | "transfer_error") {
                continue;
            }
            can_auto_resume = true;
            let error = payload
                .get("err")
                .or_else(|| payload.get("errorCode"))
                .and_then(Value::as_i64)
                .unwrap_or(0);
            anyhow::ensure!(
                error == 0,
                "Điện thoại không chuẩn bị được lịch sử (mã {error}). Hãy thử lại."
            );
            let batch = u32::try_from(
                payload
                    .get("idx")
                    .and_then(Value::as_u64)
                    .ok_or_else(|| anyhow::anyhow!("Thiếu số thứ tự đợt đồng bộ."))?,
            )?;
            anyhow::ensure!(
                batch < 10_000 && pending.len() < 256,
                "Quá nhiều đợt dữ liệu đang chờ. Hãy thử đồng bộ lại."
            );
            if batch < next {
                continue;
            }
            pending.entry(batch).or_insert(payload);
            // Prefetch up to 4 contiguous/queued batches concurrently when available.
            let mut prefetched: BTreeMap<u32, Vec<u8>> = BTreeMap::new();
            while pending.contains_key(&next) {
                let mut to_download: Vec<(u32, String)> = Vec::new();
                for idx in next..next.saturating_add(4) {
                    if prefetched.contains_key(&idx) {
                        continue;
                    }
                    if let Some(b) = pending.get(&idx)
                        && let Some(url) = b.get("msgUrl").and_then(Value::as_str)
                    {
                        to_download.push((idx, url.to_string()));
                    } else {
                        break;
                    }
                }
                if to_download.len() > 1 {
                    let dl_client = self.connection().await?.client;
                    let mut join_set = tokio::task::JoinSet::new();
                    for (idx, url) in to_download {
                        let c = dl_client.clone();
                        join_set.spawn(async move {
                            let res = download_batch(&c, &url).await;
                            (idx, res)
                        });
                    }
                    while let Some(joined) = join_set.join_next().await {
                        let (idx, res) = joined.map_err(|err| anyhow::anyhow!(err))?;
                        prefetched.insert(idx, res?);
                    }
                }
                let Some(batch) = pending.remove(&next) else {
                    break;
                };
                let batch_type = batch.get("batchType").and_then(Value::as_i64).unwrap_or(0);
                anyhow::ensure!(
                    matches!(batch_type, 1 | 2),
                    "Định dạng đợt đồng bộ chưa được hỗ trợ."
                );
                self.progress(
                    SyncPhase::Downloading,
                    format!("Đang tải và lưu lịch sử: {} tin nhắn...", self.messages),
                );
                let url = batch
                    .get("msgUrl")
                    .and_then(Value::as_str)
                    .ok_or_else(|| anyhow::anyhow!("Thiếu địa chỉ dữ liệu đồng bộ."))?;
                let data = match prefetched.remove(&next) {
                    Some(bytes) => bytes,
                    None => download_batch(&self.connection().await?.client, url).await?,
                };
                for (frame_idx, frame) in sync_codec::split_frames(&data, CodecLimits::default())?
                    .iter()
                    .enumerate()
                {
                    let plain = if batch_type == 2 {
                        let meta = sync_crypto::decrypt_metadata(frame, identity, &ephemeral)
                            .map_err(|_|anyhow::anyhow!("Không xác thực được khóa lịch sử từ điện thoại. Hãy đồng bộ lại."))?;
                        record = Some(Zeroizing::new(meta.session_record));
                        meta.plaintext
                    } else {
                        let record = record.as_deref().ok_or_else(|| {
                            anyhow::anyhow!("Thiếu khóa xác thực dữ liệu đồng bộ.")
                        })?;
                        sync_crypto::decrypt_message(frame, record).map_err(|_| {
                            anyhow::anyhow!("Không xác thực được dữ liệu lịch sử. Hãy đồng bộ lại.")
                        })?
                    };
                    let decoded = decompress_batch(&plain)?;
                    // Retain authenticated bytes before ID normalization for recoverable diagnostics.
                    self.db.set_kv(
                        &format!("mobile_sync_archive_{id}_{next}_{frame_idx}"),
                        &encode_wire_b64(&decoded),
                    )?;
                    if kind == "conversation" {
                        self.import_conversations(&decoded).await?;
                    } else {
                        self.import_messages(&decoded).await?;
                    }
                }
                let is_last = batch
                    .get("isLast")
                    .and_then(Value::as_bool)
                    .unwrap_or_else(|| batch.get("isLast").and_then(Value::as_i64) == Some(1));
                tracker.persisted(next, is_last)?;
                next += 1;
                (self.saved)();
                if tracker.complete() {
                    let _ = tokio::time::timeout(
                        Duration::from_secs(5),
                        self.ws().ack_delete_sync_session(&id, 0, 1),
                    )
                    .await;
                    self.sync_id = None;
                    return Ok(());
                }
            }
            deadline = tokio::time::Instant::now() + Duration::from_secs(35);
        }
    }

    async fn prepare_id_map(&mut self) -> anyhow::Result<()> {
        use std::sync::Arc;
        use zalo_proto::AvatarSize;
        let client = self.connection().await?.client;
        let ids: Vec<_> = self
            .db
            .list_groups()?
            .into_iter()
            .map(|g| g.group_id)
            .collect();
        let uid = self.client().uid().to_string();

        let (me_res, friends_res, group_maps) = tokio::join!(
            client.fetch_account_info(),
            client.get_all_friends(20_000, 1, AvatarSize::Small),
            async {
                let sem = Arc::new(tokio::sync::Semaphore::new(6));
                let mut join_set = tokio::task::JoinSet::new();
                for chunk in ids.chunks(50) {
                    let chunk_vec: Vec<String> = chunk.to_vec();
                    let sem_c = Arc::clone(&sem);
                    let c = client.clone();
                    join_set.spawn(async move {
                        let _permit = sem_c.acquire_owned().await;
                        let refs: Vec<_> = chunk_vec.iter().map(String::as_str).collect();
                        c.get_group_info(&refs).await
                    });
                }
                let mut out = Vec::new();
                while let Some(res) = join_set.join_next().await {
                    if let Ok(Ok(groups)) = res {
                        out.push(groups);
                    }
                }
                out
            }
        );

        if let Ok(me) = me_res
            && !me.global_id.is_empty()
        {
            self.local_ids
                .insert((me.global_id, thread_type::USER), uid);
        }
        if let Ok(friends) = friends_res {
            for u in friends {
                if !u.global_id.is_empty() {
                    self.local_ids
                        .insert((u.global_id, thread_type::USER), u.user_id);
                }
            }
        }
        for groups in group_maps {
            for (_, g) in groups.grid_info_map {
                if !g.global_id.is_empty() {
                    self.local_ids
                        .insert((g.global_id, thread_type::GROUP), g.group_id);
                }
            }
        }
        Ok(())
    }
    async fn resolve_users(&mut self, ids: Vec<String>) -> anyhow::Result<()> {
        let missing: Vec<_> = ids
            .into_iter()
            .filter(|id| {
                id != "0"
                    && id != "-1"
                    && !self
                        .local_ids
                        .contains_key(&(id.clone(), thread_type::USER))
            })
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        for chunk in missing.chunks(100) {
            let resolved = self
                .connection()
                .await?
                .client
                .resolve_sync_user_ids(chunk)
                .await
                .map_err(|_| {
                    anyhow::anyhow!("Không đối chiếu được người gửi trong lịch sử. Hãy thử lại.")
                })?;
            for (global, local) in resolved {
                self.local_ids.insert((global, thread_type::USER), local);
            }
        }
        Ok(())
    }
    fn local_id(&self, global: &str, tt: i32) -> anyhow::Result<String> {
        if global == "0" || global == "-1" {
            return Ok(global.to_string());
        }
        self.local_ids.get(&(global.to_string(),tt)).cloned().ok_or_else(|| {
            tracing::warn!(thread_type=tt,known_users=self.local_ids.keys().filter(|(_,t)|*t==thread_type::USER).count(),known_groups=self.local_ids.keys().filter(|(_,t)|*t==thread_type::GROUP).count(),"Mobile history ID could not be resolved");
            anyhow::anyhow!("Chưa đối chiếu được định danh hội thoại từ điện thoại. Dữ liệu chưa được nhập để tránh ghép nhầm.")
        })
    }
    async fn import_conversations(&mut self, data: &[u8]) -> anyhow::Result<()> {
        let chunk = sync_codec::decode_conversation_chunk(data, CodecLimits::default())?;
        self.resolve_users(
            chunk
                .conversations
                .iter()
                .filter(|c| c.conv_type == 1)
                .map(|c| c.conv_id.clone())
                .collect(),
        )
        .await?;
        let items: Vec<_> = chunk
            .conversations
            .into_iter()
            .map(|c| {
                let tt = match c.conv_type {
                    1 => thread_type::USER,
                    2 => thread_type::GROUP,
                    _ => anyhow::bail!("Loại hội thoại điện thoại chưa được hỗ trợ."),
                };
                Ok((c.conv_id, tt))
            })
            .collect::<anyhow::Result<_>>()?;
        let (validated, unresolved) = classify_conversation_ids(&items, &self.local_ids);
        self.unresolved.extend(unresolved);
        let mut new_convs = Vec::new();
        let now = chrono::Utc::now().timestamp_millis();
        for (global, tt, local) in validated {
            self.conversations.insert((global, tt));
            if self.db.get_conversation(&local, tt)?.is_none() {
                let (title, avatar) = if tt == thread_type::USER {
                    self.db
                        .get_user(&local)?
                        .map(|u| (u.display_name, u.avatar))
                        .unwrap_or_else(|| (local.clone(), String::new()))
                } else {
                    self.db
                        .get_group(&local)?
                        .map(|g| (g.name, g.avatar))
                        .unwrap_or_else(|| (local.clone(), String::new()))
                };
                new_convs.push(DbConversation {
                    thread_id: local,
                    thread_type: tt,
                    title,
                    avatar,
                    updated_at: now,
                    ..Default::default()
                });
            }
        }
        if !new_convs.is_empty() {
            self.db.upsert_conversations_batch(&new_convs)?;
        }
        Ok(())
    }
    async fn import_messages(&mut self, data: &[u8]) -> anyhow::Result<()> {
        let chunk = sync_codec::decode_message_chunk(data, CodecLimits::default())?;
        let mut users = Vec::new();
        for p in &chunk.partitions {
            for m in &p.messages {
                users.push(m.sender_id.clone());
                if let Some(cards) = m
                    .meta
                    .as_ref()
                    .and_then(|v| v.get("attachsList"))
                    .and_then(Value::as_array)
                {
                    for card in cards {
                        if matches!(
                            card.get("action").and_then(Value::as_str),
                            Some("recommened.user" | "recommened.vip")
                        ) && let Some(id) = card.get("params").and_then(Value::as_str)
                        {
                            users.push(id.into());
                        }
                    }
                }
                if let Some(q) = m
                    .meta
                    .as_ref()
                    .and_then(|v| v.get("quote"))
                    .and_then(|v| v.get("ownerId"))
                    .and_then(Value::as_str)
                {
                    users.push(q.into());
                }
                if let Some(mentions) = m
                    .meta
                    .as_ref()
                    .and_then(|v| v.get("mentionsList"))
                    .and_then(Value::as_array)
                {
                    for mention in mentions {
                        if let Some(id) = mention.get("uid").and_then(Value::as_str) {
                            users.push(id.into());
                        }
                    }
                }
            }
        }
        self.resolve_users(users).await?;
        for partition in chunk.partitions {
            let (group, id) = parse_partition(&partition.id)?;
            let tt = if group {
                thread_type::GROUP
            } else {
                thread_type::USER
            };
            anyhow::ensure!(
                self.conversations.contains(&(id.to_string(), tt)),
                "Dữ liệu trả về ngoài hội thoại đã yêu cầu."
            );
            let local = self.local_id(id, tt)?;
            let local_partition = format!("{}/{local}", if group { "group" } else { "oneone" });
            let rows: Vec<_> = partition
                .messages
                .iter()
                .map(|m| {
                    let m = normalize_sync_message(m, &self.local_ids, &mut self.unmapped_users);
                    sync_message_to_db(&self.db, self.client().uid(), &local_partition, &m)
                })
                .collect::<anyhow::Result<_>>()?;
            self.db.upsert_messages_batch(&rows)?;
            self.db.refresh_conversation_last_preview(&local, tt)?;
            self.messages += rows.len();
        }
        Ok(())
    }
}

async fn download_batch(client: &ZaloClient, raw: &str) -> anyhow::Result<Vec<u8>> {
    let url = client.http().make_url(raw, &[], false)?;
    anyhow::ensure!(
        url.scheme() == "https" && url.host_str().is_some(),
        "Địa chỉ dữ liệu đồng bộ không hợp lệ."
    );
    let mut response =
        client.http().get(url, None).await.map_err(|_| {
            anyhow::anyhow!("Không tải được lịch sử. Kiểm tra kết nối rồi thử lại.")
        })?;
    anyhow::ensure!(
        response.status().is_success(),
        "Máy chủ lịch sử trả mã {}.",
        response.status().as_u16()
    );
    const MAX: usize = 64 * 1024 * 1024;
    anyhow::ensure!(
        response.content_length().is_none_or(|n| n <= MAX as u64),
        "Dữ liệu đồng bộ vượt giới hạn một đợt."
    );
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| anyhow::anyhow!("Tải lịch sử bị gián đoạn. Hãy thử lại."))?
    {
        anyhow::ensure!(
            bytes.len() + chunk.len() <= MAX,
            "Dữ liệu đồng bộ vượt giới hạn một đợt."
        );
        bytes.extend_from_slice(&chunk);
    }
    anyhow::ensure!(!bytes.is_empty(), "Máy chủ trả dữ liệu lịch sử rỗng.");
    Ok(bytes)
}

fn decompress_batch(data: &[u8]) -> anyhow::Result<Vec<u8>> {
    use std::io::Read;
    const MAX: u64 = 64 * 1024 * 1024;
    let mut decoder = zstd::stream::read::Decoder::new(data)?;
    decoder.window_log_max(26)?;
    let mut decoded = Vec::new();
    decoder.take(MAX + 1).read_to_end(&mut decoded)?;
    anyhow::ensure!(
        decoded.len() as u64 <= MAX,
        "Lịch sử giải nén vượt giới hạn một đợt."
    );
    Ok(decoded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn refreshed_transport_replaces_closed_socket_and_session_credentials() {
        let mk_client = |uid: &str, key: u8| {
            ZaloClient::from_session(zalo_proto::ZaloSession {
                uid: uid.into(),
                imei: "test-imei".into(),
                secret_key: zalo_proto::signal::encode_wire_b64(&[key; 16]),
                user_agent: "SyncTransportTest".into(),
                language: "vi".into(),
                api_version: zalo_proto::ApiVersionInfo::desktop_windows(),
                computer_name: "Test".into(),
                cookies: Vec::new(),
                login_info: Default::default(),
                server_info: Default::default(),
                zpw_chts_new: Vec::new(),
                zpw_ctrs_new: Vec::new(),
            })
            .unwrap()
        };
        let old_client = mk_client("self", 7);
        let new_client = mk_client("self", 9);
        let mk_ws = |client: &ZaloClient| {
            WsHandle::connect(
                client.http().clone(),
                zalo_proto::WsConfig {
                    uid: client.uid().into(),
                    urls: vec!["ws://127.0.0.1:1".into()],
                    socket_settings: Default::default(),
                    self_listen: false,
                    retry_on_close: true,
                },
                Arc::new(std::sync::Mutex::new(Default::default())),
            )
            .unwrap()
            .0
        };
        let old_ws = mk_ws(&old_client);
        let new_ws = mk_ws(&new_client);
        let transport = SyncTransport::new(old_client, old_ws.clone());
        let actor = transport.clone();
        old_ws.stop();
        tokio::time::timeout(Duration::from_secs(2), async {
            while old_ws
                .send_raw(1, 590, 0, serde_json::json!({}), false)
                .is_ok()
            {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        assert!(!transport.rebind(mk_client("other-account", 11), new_ws.clone()));
        assert_eq!(actor.snapshot().client.uid(), "self");
        assert!(transport.rebind(new_client.clone(), new_ws.clone()));
        let refreshed = actor.snapshot();
        assert_eq!(refreshed.client.secret_key(), new_client.secret_key());
        assert!(
            refreshed
                .ws
                .send_raw(
                    1,
                    590,
                    0,
                    serde_json::json!({"data":{"syncId":"test"}}),
                    false
                )
                .is_ok(),
            "next sync request must use the refreshed socket, never the stopped sender"
        );
        transport.suspend();
        new_ws.stop();
        let waiting_actor = actor.clone();
        let pending = tokio::spawn(async move { waiting_actor.wait_ready().await });
        tokio::task::yield_now().await;
        assert!(
            !pending.is_finished(),
            "a sync request in the refresh gap must wait for replacement, never use the stopped socket"
        );
        let latest_client = mk_client("self", 11);
        let latest_ws = mk_ws(&latest_client);
        assert!(transport.stage(latest_client.clone(), latest_ws.clone()));
        tokio::task::yield_now().await;
        assert!(
            !pending.is_finished(),
            "installing a sender before its handshake completes must not resume sync requests"
        );
        assert!(transport.rebind(latest_client.clone(), latest_ws.clone()));
        let resumed = tokio::time::timeout(Duration::from_secs(2), pending)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert!(resumed.ready);
        assert_eq!(resumed.client.secret_key(), latest_client.secret_key());
        assert!(
            resumed
                .ws
                .send_raw(
                    1,
                    590,
                    0,
                    serde_json::json!({"data":{"syncId":"after-gap"}}),
                    false
                )
                .is_ok()
        );
        let revision = transport.snapshot().revision;
        let retry_transport = transport.clone();
        let retry_wait =
            tokio::spawn(async move { retry_transport.wait_ready_after(Some(revision)).await });
        tokio::task::yield_now().await;
        assert!(
            !retry_wait.is_finished(),
            "retry after disconnected ACK must await a newer Connected event, even if suspension event has not been handled yet"
        );
        transport.rebind(latest_client, latest_ws.clone());
        let recovered = tokio::time::timeout(Duration::from_secs(2), retry_wait)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert!(recovered.revision > revision);
        latest_ws.stop();
    }

    #[test]
    fn only_transport_failures_retry_and_retry_budget_is_bounded() {
        let mut budget = SyncRetryBudget::default();
        assert!(!budget.retry(&zalo_proto::ZaloError::api(Some(211), "rejected")));
        assert!(!budget.retry(&zalo_proto::ZaloError::Crypto("bad metadata".into())));
        assert!(budget.retry(&zalo_proto::ZaloError::WebSocket(
            "WebSocket disconnected".into()
        )));
        assert!(budget.retry(&zalo_proto::ZaloError::Timeout("request timeout".into())));
        assert!(!budget.retry(&zalo_proto::ZaloError::WebSocket("still offline".into())));
    }

    #[test]
    fn unmapped_participants_are_reported_as_partial_without_misattribution() {
        let mut missing = BTreeSet::new();
        let msg = zalo_proto::sync_codec::SyncMessage {
            sender_id: "unknown-sender".into(),
            meta: Some(
                serde_json::json!({"quote":{"ownerId":"unknown-quote"},"mentionsList":[{"uid":"unknown-mention"},{"uid":"-1"}],"attachsList":[{"action":"recommened.user","params":"unknown-card"}]}),
            ),
            ..Default::default()
        };
        let normalized = normalize_sync_message(&msg, &BTreeMap::new(), &mut missing);
        assert!(normalized.sender_id.is_empty());
        assert_eq!(
            missing,
            BTreeSet::from([
                "unknown-sender".into(),
                "unknown-quote".into(),
                "unknown-mention".into(),
                "unknown-card".into()
            ])
        );
        assert_eq!(
            completed_progress(1, 1, 0, missing.len()).phase,
            SyncPhase::Partial
        );
    }

    #[test]
    fn skipped_history_is_clearly_described_as_not_synced() {
        let result = completed_progress(30, 2, 3, 0);
        assert_eq!(result.phase, SyncPhase::Partial);
        assert!(
            result.detail.contains("3 hội thoại chưa được đồng bộ"),
            "{}",
            result.detail
        );
        assert_eq!(completed_progress(30, 2, 0, 0).phase, SyncPhase::Complete);
        assert_eq!(completed_progress(30, 2, 0, 1).phase, SyncPhase::Partial);
    }

    #[test]
    fn unresolved_conversation_does_not_block_known_history_or_alias_raw_global_id() {
        let items = vec![
            ("global-a".into(), thread_type::USER),
            ("global-b".into(), thread_type::USER),
        ];
        let map = BTreeMap::from([(("global-a".into(), thread_type::USER), "desktop-a".into())]);
        let (known, unresolved) = classify_conversation_ids(&items, &map);
        assert_eq!(
            known,
            vec![("global-a".into(), thread_type::USER, "desktop-a".into())]
        );
        assert_eq!(
            unresolved,
            BTreeSet::from([("global-b".into(), thread_type::USER)])
        );
    }

    #[test]
    fn sender_quote_mention_and_contact_card_ids_use_local_mapping() {
        let map = BTreeMap::from([(("global".into(), thread_type::USER), "local".into())]);
        let msg = zalo_proto::sync_codec::SyncMessage {
            sender_id: "global".into(),
            meta: Some(serde_json::json!({
                "quote":{"ownerId":"global"},"mentionsList":[{"uid":"global"},{"uid":"-1"}],
                "attachsList":[{"action":"recommened.user","params":"global"}]
            })),
            ..Default::default()
        };
        let normalized = normalize_sync_message(&msg, &map, &mut BTreeSet::new());
        assert_eq!(normalized.sender_id, "local");
        let meta = normalized.meta.unwrap();
        assert_eq!(meta["quote"]["ownerId"], "local");
        assert_eq!(meta["mentionsList"][0]["uid"], "local");
        assert_eq!(meta["mentionsList"][1]["uid"], "-1");
        assert_eq!(meta["attachsList"][0]["params"], "local");
        assert_eq!(msg.sender_id, "global");
        let (_, unresolved) = classify_conversation_ids(
            &[
                ("0".into(), thread_type::USER),
                ("-1".into(), thread_type::USER),
            ],
            &map,
        );
        assert_eq!(unresolved.len(), 2);
    }

    #[test]
    fn phone_waiting_for_confirmation_is_never_reported_as_complete() {
        assert_eq!(
            mobile_status_text(3),
            "Mở Zalo trên điện thoại và xác nhận đồng bộ."
        );
        assert_eq!(
            mobile_status_text(4),
            "Điện thoại đã xác nhận, đang chuẩn bị lịch sử..."
        );
    }

    #[test]
    fn last_batch_does_not_complete_transfer_until_every_batch_is_persisted() {
        let mut t = BatchTracker::default();
        t.persisted(2, true).unwrap();
        assert!(!t.complete());
        t.persisted(0, false).unwrap();
        assert!(!t.complete());
        t.persisted(1, false).unwrap();
        assert!(t.complete());
        t.persisted(1, false).unwrap();
        assert!(t.complete());
    }

    #[test]
    fn contradictory_last_batch_is_an_error() {
        let mut t = BatchTracker::default();
        t.persisted(1, true).unwrap();
        assert!(t.persisted(2, true).is_err());
        assert!(!t.complete());
    }

    #[test]
    fn sync_request_uses_protocol_keys_and_unbounded_history_without_session_secret() {
        let request = build_sync_request(
            "s1",
            "identity-public",
            "ephemeral-public",
            "My Mac",
            "conversation",
            &[SyncQuery {
                partition: String::new(),
                from: 0,
                to: 9_007_199_254_740_991,
                limit: -1,
            }],
            1,
        )
        .unwrap();
        assert_eq!(
            request,
            serde_json::json!({
                "syncId":"s1","syncType":0,"ik":"identity-public","ek":"ephemeral-public",
                "toDevice":0,"tempKey":"","deviceName":"My Mac","req":{
                    "type":"conversation","priority":1,"queries":[{"partition":"","from":0,"to":9_007_199_254_740_991_u64,"limit":-1}],"batchSize":2000
                },"ver":1,"ussidx":1
            })
        );
        assert!(build_sync_request("s1", "ik", "ek", "Mac", "conversation", &[], 1).is_err());
    }

    #[test]
    fn mobile_history_is_unicode_safe_deduplicated_and_does_not_change_unread_count() {
        use zalo_store::{DbConversation, ZaloDb, thread_type};
        let db = ZaloDb::open_in_memory().unwrap();
        db.upsert_conversation(&DbConversation {
            thread_id: "peer".into(),
            thread_type: thread_type::USER,
            unread_count: 7,
            ..Default::default()
        })
        .unwrap();
        let m = zalo_proto::sync_codec::SyncMessage {
            sender_id: "self".into(),
            client_id: 18_446_744_073_709_551_614,
            global_id: "991".into(),
            timestamp: 123456,
            content: "Xin chào 👨‍👩‍👧‍👦".into(),
            meta: Some(
                serde_json::json!({"ttl":123,"mentionsList":[{"uid":"peer","pos":0,"len":3,"type":0}]}),
            ),
            ..Default::default()
        };
        let row = sync_message_to_db(&db, "self", "oneone/peer", &m).unwrap();
        assert_eq!(row.thread_id, "peer");
        assert_eq!(row.cli_msg_id, "18446744073709551614");
        assert_eq!(row.content_text, m.content);
        assert!(row.is_self);
        assert_eq!(row.ts, 123456);
        assert_eq!(row.ttl, 123);
        db.upsert_messages_batch(&[row.clone()]).unwrap();
        db.upsert_messages_batch(&[row]).unwrap();
        assert_eq!(
            db.get_messages("peer", thread_type::USER, 50, None)
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            db.get_conversation("peer", thread_type::USER)
                .unwrap()
                .unwrap()
                .unread_count,
            7
        );
    }

    #[test]
    fn media_metadata_and_unknown_types_remain_available_after_import() {
        let db = zalo_store::ZaloDb::open_in_memory().unwrap();
        let m = zalo_proto::sync_codec::SyncMessage {
            sender_id: "peer".into(),
            global_id: "3".into(),
            client_id: 9,
            msg_type: 3,
            meta: Some(
                serde_json::json!({"attachsList":[{"href":"https://example.test/photo","thumb":"thumb","title":"Ảnh"}],"quote":{"ownerId":"peer","msg":"Chào","cliMsgId":8,"globalMsgId":7,"ts":99,"cliMsgType":1,"fromD":"Người gửi","attach":""}}),
            ),
            ..Default::default()
        };
        let row = sync_message_to_db(&db, "self", "group/team", &m).unwrap();
        assert_eq!(row.msg_type, "chat.photo");
        assert_eq!(row.thread_type, zalo_store::thread_type::GROUP);
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&row.content_json).unwrap()["href"],
            "https://example.test/photo"
        );
        assert_eq!(row.quote.unwrap().content_text, "Chào");
        assert!(
            serde_json::from_str::<serde_json::Value>(&row.extra_json)
                .unwrap()
                .get("mobile_sync")
                .is_some()
        );
        let unknown = zalo_proto::sync_codec::SyncMessage {
            msg_type: 999,
            content: "future".into(),
            ..m
        };
        assert_eq!(
            sync_message_to_db(&db, "self", "group/team", &unknown)
                .unwrap()
                .msg_type,
            "sync.unknown.999"
        );
    }

    #[test]
    fn pending_phone_messages_with_zero_global_id_keep_distinct_client_ids() {
        let db = ZaloDb::open_in_memory().unwrap();
        let mut rows = Vec::new();
        for client_id in [100, 101] {
            let m = zalo_proto::sync_codec::SyncMessage {
                sender_id: "self".into(),
                global_id: "0".into(),
                client_id,
                content: format!("pending {client_id}"),
                ..Default::default()
            };
            rows.push(sync_message_to_db(&db, "self", "oneone/peer", &m).unwrap());
        }
        db.upsert_messages_batch(&rows).unwrap();
        let messages = db
            .get_messages("peer", thread_type::USER, 50, None)
            .unwrap();
        assert_eq!(messages.len(), 2);
        assert_ne!(messages[0].cli_msg_id, messages[1].cli_msg_id);
    }

    #[test]
    fn missing_client_id_uses_global_message_id_without_merging_history() {
        let db = ZaloDb::open_in_memory().unwrap();
        let rows: Vec<_> = ["91", "92"]
            .into_iter()
            .map(|id| {
                let msg = zalo_proto::sync_codec::SyncMessage {
                    sender_id: "self".into(),
                    global_id: id.into(),
                    client_id: 0,
                    content: id.into(),
                    ..Default::default()
                };
                sync_message_to_db(&db, "self", "oneone/peer", &msg).unwrap()
            })
            .collect();
        db.upsert_messages_batch(&rows).unwrap();
        assert_eq!(
            db.get_messages("peer", thread_type::USER, 50, None)
                .unwrap()
                .len(),
            2
        );
    }

    #[test]
    fn rejected_sync_request_fails_immediately_without_waiting_for_phone() {
        assert!(
            validate_sync_ack(&serde_json::json!({"reqId":"1","error_code":211,"data":{}}))
                .is_err()
        );
        assert!(validate_sync_ack(&serde_json::json!({"errorCode":"403"})).is_err());
        assert!(validate_sync_ack(&serde_json::json!({"data":{"err":-1}})).is_err());
        assert!(validate_sync_ack(&serde_json::json!({"reqId":"1","accepted":true})).is_ok());
    }

    #[tokio::test]
    async fn cancel_before_transfer_finishes_cannot_emit_complete_or_mutate_history() {
        let session = zalo_proto::ZaloSession {
            uid: "self".into(),
            imei: "test-imei".into(),
            secret_key: zalo_proto::signal::encode_wire_b64(&[7; 16]),
            user_agent: "SyncTest".into(),
            language: "vi".into(),
            api_version: zalo_proto::ApiVersionInfo::desktop_windows(),
            computer_name: "Test".into(),
            cookies: Vec::new(),
            login_info: zalo_proto::LoginInfo::default(),
            server_info: zalo_proto::ServerInfo::default(),
            zpw_chts_new: Vec::new(),
            zpw_ctrs_new: Vec::new(),
        };
        let client = ZaloClient::from_session(session).unwrap();
        let (ws, _) = WsHandle::connect(
            client.http().clone(),
            zalo_proto::WsConfig {
                uid: "self".into(),
                urls: vec!["ws://127.0.0.1:1".into()],
                socket_settings: zalo_proto::SocketSettings::default(),
                self_listen: false,
                retry_on_close: true,
            },
            Arc::new(std::sync::Mutex::new(std::collections::HashMap::new())),
        )
        .unwrap();
        let db = ZaloDb::open_in_memory().unwrap();
        let (tx, mut rx) = mpsc::unbounded_channel();
        let handle = start(
            client,
            ws.clone(),
            db.clone(),
            Arc::new(move |p| {
                let _ = tx.send(p);
            }),
            Arc::new(|| {}),
        );
        let started = rx
            .recv()
            .await
            .expect("transfer should report preparation before cancellation");
        assert!(started.active());
        handle.cancel();
        let terminal = tokio::time::timeout(Duration::from_secs(2), async {
            while let Some(progress) = rx.recv().await {
                if !progress.active() {
                    return progress;
                }
            }
            panic!("missing cancelled state")
        })
        .await
        .unwrap();
        assert_eq!(terminal.phase, SyncPhase::Cancelled);
        let stored: Value = serde_json::from_str(
            &db.get_kv("mobile_sync_progress")
                .unwrap()
                .expect("terminal sync status must survive UI observation failures"),
        )
        .unwrap();
        assert_eq!(stored["phase"], "Cancelled");
        assert_eq!(stored["messages"], 0);
        assert_eq!(stored["conversations"], 0);
        assert!(!handle.active());
        assert!(db.list_conversations().unwrap().is_empty());
        ws.stop();
    }
}
