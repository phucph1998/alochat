//! Bounds-checked Sync2 protobuf and little-endian frame decoding.
//! Schemas recovered from Zalo 26.11.20 generated protobuf factories; see sync-codec.md.
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

#[derive(Clone, Copy, Debug)]
pub struct CodecLimits {
    pub max_bytes: usize,
    pub max_frame_bytes: usize,
    pub max_frames: usize,
    pub max_fields: usize,
    pub max_depth: usize,
}
impl Default for CodecLimits {
    fn default() -> Self {
        Self {
            max_bytes: 64 * 1024 * 1024,
            max_frame_bytes: 16 * 1024 * 1024,
            max_frames: 4096,
            max_fields: 1_000_000,
            max_depth: 16,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecError(pub &'static str);
impl std::fmt::Display for CodecError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}
impl std::error::Error for CodecError {}
type Result<T> = std::result::Result<T, CodecError>;

/// Parses the downloaded outer framing, before decryption/decompression. No partial results on error.
pub fn split_frames(data: &[u8], limits: CodecLimits) -> Result<Vec<&[u8]>> {
    if data.len() > limits.max_bytes {
        return Err(CodecError("frame stream exceeds byte limit"));
    }
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos < data.len() {
        if out.len() >= limits.max_frames {
            return Err(CodecError("frame count exceeds limit"));
        }
        let header_end = pos
            .checked_add(4)
            .ok_or(CodecError("frame offset overflow"))?;
        let header = data
            .get(pos..header_end)
            .ok_or(CodecError("truncated frame length"))?;
        let len = u32::from_le_bytes([header[0], header[1], header[2], header[3]]) as usize;
        if len > limits.max_frame_bytes {
            return Err(CodecError("frame exceeds byte limit"));
        }
        let end = header_end
            .checked_add(len)
            .ok_or(CodecError("frame length overflow"))?;
        out.push(
            data.get(header_end..end)
                .ok_or(CodecError("truncated frame body"))?,
        );
        pos = end;
    }
    Ok(out)
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncMessage {
    pub sender_id: String,
    pub client_id: u64,
    pub msg_status: i32,
    pub msg_type: i32,
    pub timestamp: u64,
    /// Signed int64 on the wire, kept as a decimal string by the original schema.
    pub global_id: String,
    pub content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta: Option<Value>,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Partition {
    pub id: String,
    #[serde(rename = "messagesList")]
    pub messages: Vec<SyncMessage>,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MessageChunk {
    pub platform: i32,
    #[serde(rename = "partitionsList")]
    pub partitions: Vec<Partition>,
    /// Retains unknown fields for future schema revisions; never discard this for archival storage.
    #[serde(skip)]
    pub raw_protobuf: Vec<u8>,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncConversation {
    pub conv_id: String,
    /// Generated schema: 0 unspecified, 1 one-to-one, 2 group. Preserve unknown enum values.
    pub conv_type: i32,
    pub responded_by_me: bool,
    pub last_ts: u64,
    pub last_global_id: String,
    pub last_client_id: u64,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ConversationChunk {
    pub platform: i32,
    #[serde(rename = "conversationsList")]
    pub conversations: Vec<SyncConversation>,
    #[serde(skip)]
    pub raw_protobuf: Vec<u8>,
}
impl MessageChunk {
    /// Matches generated toObject shape but keeps uint64 as exact JSON integers.
    pub fn to_wire_json(&self) -> Value {
        json!(self)
    }
}
impl ConversationChunk {
    pub fn to_wire_json(&self) -> Value {
        json!(self)
    }
}

#[derive(Clone, Copy)]
enum Kind {
    String,
    U64,
    I32,
    I64,
    I64String,
    U64String,
    Bool,
    Message(Schema),
}
#[derive(Clone, Copy)]
enum Schema {
    Chunk,
    Partition,
    Message,
    Meta,
    Attach,
    Mention,
    Quote,
    Reference,
    Property,
    ConvChunk,
    Conversation,
}
struct Field {
    name: &'static str,
    kind: Kind,
    repeated: bool,
    default: Option<Value>,
}
fn scalar(name: &'static str, kind: Kind, default: Value) -> Field {
    Field {
        name,
        kind,
        repeated: false,
        default: Some(default),
    }
}
fn optional(name: &'static str, kind: Kind) -> Field {
    Field {
        name,
        kind,
        repeated: false,
        default: None,
    }
}
fn repeated(name: &'static str, schema: Schema) -> Field {
    Field {
        name,
        kind: Kind::Message(schema),
        repeated: true,
        default: Some(json!([])),
    }
}
fn field(schema: Schema, n: u32) -> Option<Field> {
    use Kind::*;
    Some(match (schema, n) {
        (Schema::Chunk, 1) | (Schema::ConvChunk, 1) => scalar("platform", I32, json!(0)),
        (Schema::Chunk, 2) => repeated("partitionsList", Schema::Partition),
        (Schema::ConvChunk, 2) => repeated("conversationsList", Schema::Conversation),
        (Schema::Partition, 1) => scalar("id", String, json!("")),
        (Schema::Partition, 2) => repeated("messagesList", Schema::Message),
        (Schema::Message, 1) => scalar("senderId", String, json!("")),
        (Schema::Message, 2) => scalar("clientId", U64, json!(0)),
        (Schema::Message, 3) => scalar("msgStatus", I32, json!(0)),
        (Schema::Message, 4) => scalar("msgType", I32, json!(0)),
        (Schema::Message, 5) => scalar("timestamp", U64, json!(0)),
        (Schema::Message, 6) => scalar("globalId", I64String, json!("0")),
        (Schema::Message, 7) => scalar("content", String, json!("")),
        (Schema::Message, 8) => optional("meta", Message(Schema::Meta)),
        (Schema::Meta, 1) => repeated("attachsList", Schema::Attach),
        (Schema::Meta, 2) => repeated("mentionsList", Schema::Mention),
        (Schema::Meta, 3) => optional("reference", Message(Schema::Reference)),
        (Schema::Meta, 4) => optional("quote", Message(Schema::Quote)),
        (Schema::Meta, 5) => optional("property", Message(Schema::Property)),
        (Schema::Meta, 6) => optional("ttl", U64),
        (Schema::Attach, 1..=14) => {
            const NAMES: [&str; 14] = [
                "type",
                "extInfo",
                "action",
                "params",
                "title",
                "href",
                "thumb",
                "description",
                "catId",
                "id",
                "childNumber",
                "remains",
                "zinstantData",
                "zinstantMsg",
            ];
            optional(
                NAMES[n as usize - 1],
                if (9..=11).contains(&n) { I32 } else { String },
            )
        }
        (Schema::Mention, 1) => scalar("uid", String, json!("")),
        (Schema::Mention, 2) => scalar("pos", I32, json!(0)),
        (Schema::Mention, 3) => scalar("len", I32, json!(0)),
        (Schema::Mention, 4) => scalar("type", I32, json!(0)),
        (Schema::Quote, 1) => scalar("attach", String, json!("")),
        (Schema::Quote, 2) => scalar("ownerId", String, json!("")),
        (Schema::Quote, 3) => scalar("ts", I64, json!(0)),
        (Schema::Quote, 4) => scalar("fromD", String, json!("")),
        (Schema::Quote, 5) => scalar("cliMsgId", U64, json!(0)),
        (Schema::Quote, 6) => scalar("globalMsgId", U64String, json!("0")),
        (Schema::Quote, 7) => scalar("msg", String, json!("")),
        (Schema::Quote, 8) => scalar("cliMsgType", I32, json!(0)),
        (Schema::Quote, 9) => optional("ttl", U64),
        (Schema::Quote, 10) => optional("partialQuote", String),
        (Schema::Reference, 1) => scalar("type", I32, json!(0)),
        (Schema::Reference, 2) => scalar("data", String, json!("")),
        (Schema::Property, 1..=5) => {
            const NAMES: [&str; 5] = ["size", "color", "type", "subType", "ext"];
            optional(NAMES[n as usize - 1], if n == 5 { String } else { I32 })
        }
        (Schema::Conversation, 1) => scalar("convId", String, json!("")),
        (Schema::Conversation, 2) => scalar("convType", I32, json!(0)),
        (Schema::Conversation, 3) => scalar("respondedByMe", Bool, json!(false)),
        (Schema::Conversation, 4) => scalar("lastTs", U64, json!(0)),
        (Schema::Conversation, 5) => scalar("lastGlobalId", U64String, json!("0")),
        (Schema::Conversation, 6) => scalar("lastClientId", U64, json!(0)),
        _ => return None,
    })
}
struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}
impl<'a> Reader<'a> {
    fn take(&mut self, len: usize) -> Result<&'a [u8]> {
        let end = self
            .pos
            .checked_add(len)
            .ok_or(CodecError("protobuf offset overflow"))?;
        let result = self
            .bytes
            .get(self.pos..end)
            .ok_or(CodecError("truncated protobuf field"))?;
        self.pos = end;
        Ok(result)
    }
    fn varint(&mut self) -> Result<u64> {
        let mut value = 0u64;
        for shift in (0..70).step_by(7) {
            let b = self.take(1)?[0];
            if shift == 63 && b > 1 {
                return Err(CodecError("protobuf varint overflow"));
            }
            value |= u64::from(b & 127) << shift;
            if b & 128 == 0 {
                return Ok(value);
            }
        }
        Err(CodecError("protobuf varint overflow"))
    }
    fn blob(&mut self) -> Result<&'a [u8]> {
        let len =
            usize::try_from(self.varint()?).map_err(|_| CodecError("protobuf length overflow"))?;
        self.take(len)
    }
    fn skip(&mut self, wire: u8) -> Result<()> {
        match wire {
            0 => {
                self.varint()?;
            }
            1 => {
                self.take(8)?;
            }
            2 => {
                self.blob()?;
            }
            5 => {
                self.take(4)?;
            }
            _ => return Err(CodecError("unsupported protobuf wire type")),
        }
        Ok(())
    }
}
fn decode(
    data: &[u8],
    schema: Schema,
    limits: CodecLimits,
    depth: usize,
    budget: &mut usize,
) -> Result<Value> {
    if depth > limits.max_depth {
        return Err(CodecError("protobuf nesting exceeds limit"));
    }
    let mut out = Map::new();
    for n in 1..=14 {
        if let Some(f) = field(schema, n)
            && let Some(default) = f.default
        {
            out.insert(f.name.into(), default);
        }
    }
    let mut r = Reader {
        bytes: data,
        pos: 0,
    };
    while r.pos < data.len() {
        if *budget == 0 {
            return Err(CodecError("protobuf field count exceeds limit"));
        }
        *budget -= 1;
        let tag = r.varint()?;
        let num =
            u32::try_from(tag >> 3).map_err(|_| CodecError("invalid protobuf field number"))?;
        if num == 0 || num > 0x1fff_ffff {
            return Err(CodecError("invalid protobuf field number"));
        }
        let wire = (tag & 7) as u8;
        let Some(f) = field(schema, num) else {
            r.skip(wire)?;
            continue;
        };
        let expected = match f.kind {
            Kind::String | Kind::Message(_) => 2,
            _ => 0,
        };
        if wire != expected {
            return Err(CodecError("protobuf field has wrong wire type"));
        }
        let value = match f.kind {
            Kind::String => json!(
                std::str::from_utf8(r.blob()?)
                    .map_err(|_| CodecError("protobuf string is not UTF-8"))?
            ),
            Kind::Message(s) => decode(r.blob()?, s, limits, depth + 1, budget)?,
            Kind::U64 => json!(r.varint()?),
            Kind::I64 => json!(r.varint()? as i64),
            Kind::I32 => json!(r.varint()? as u32 as i32),
            Kind::I64String => json!((r.varint()? as i64).to_string()),
            Kind::U64String => json!(r.varint()?.to_string()),
            Kind::Bool => json!(r.varint()? != 0),
        };
        if f.repeated {
            let values = out
                .get_mut(f.name)
                .and_then(Value::as_array_mut)
                .ok_or(CodecError("invalid repeated field schema"))?;
            values.push(value);
        } else {
            out.insert(f.name.into(), value);
        }
    }
    Ok(Value::Object(out))
}
fn decode_value(data: &[u8], schema: Schema, limits: CodecLimits) -> Result<Value> {
    if data.len() > limits.max_bytes {
        return Err(CodecError("protobuf exceeds byte limit"));
    }
    {
        let mut budget = limits.max_fields;
        decode(data, schema, limits, 0, &mut budget)
    }
}
pub fn decode_message_chunk(data: &[u8], limits: CodecLimits) -> Result<MessageChunk> {
    let mut out: MessageChunk = serde_json::from_value(decode_value(data, Schema::Chunk, limits)?)
        .map_err(|_| CodecError("invalid decoded message chunk"))?;
    out.raw_protobuf = data.to_vec();
    Ok(out)
}
pub fn decode_conversation_chunk(data: &[u8], limits: CodecLimits) -> Result<ConversationChunk> {
    let mut out: ConversationChunk =
        serde_json::from_value(decode_value(data, Schema::ConvChunk, limits)?)
            .map_err(|_| CodecError("invalid decoded conversation chunk"))?;
    out.raw_protobuf = data.to_vec();
    Ok(out)
}
