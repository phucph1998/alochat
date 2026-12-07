//! Local diagnosis: reports only protocol states, never credentials or message contents.
use std::time::Duration;
use zalo_proto::{ZaloClient, WsEvent, cookies::StoredCookie};
use zalo_store::SessionVault;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).ok_or_else(|| anyhow::anyhow!("vault path required"))?;
    let queue_mode = std::env::args().nth(2).unwrap_or_default();
    let db = std::env::args().nth(3).map(zalo_store::ZaloDb::open).transpose()?;
    let creds = SessionVault::new(path).load()?.ok_or_else(|| anyhow::anyhow!("vault unavailable"))?;
    let cookies:Vec<StoredCookie> = creds.cookies.into_iter().map(|c| StoredCookie {
        name:c.name,value:c.value,domain:c.domain,path:c.path,expires_epoch:c.expires_epoch,
        secure:c.secure,http_only:c.http_only,host_only:c.host_only,
    }).collect();
    let client=ZaloClient::login_with_credentials_full(cookies,creds.imei,creds.user_agent,
        Some(creds.language),Some(creds.api_type),Some(creds.api_version),Some(creds.computer_name),None)
        .await.map_err(|_|anyhow::anyhow!("credential handshake failed; details suppressed"))?;
    println!("credential_handshake=ok");
    let (ws,mut events)=client.connect_ws(true,true)?;
    let deadline=tokio::time::Instant::now()+Duration::from_secs(35);
    let mut message_events=0usize;
    let mut e2ee_started=false;
    loop {
        let event=tokio::select! {
            value=events.recv()=>match value {Some(e)=>e,None=>break},
            _=tokio::time::sleep_until(deadline)=>break,
        };
        match event {
            WsEvent::Connected=>println!("ws_connected=true"),
            WsEvent::CipherKey(_)=>println!("cipher_key_received=true"),
            WsEvent::QueueCommands{q_cmds,ctrl_q_cmds}=>{
                println!("advertised_queues={:?}",q_cmds.iter().chain(ctrl_q_cmds.iter()).map(|q|(q.cmd,q.sub_cmd)).collect::<Vec<_>>());
                if queue_mode == "--e2ee" && !e2ee_started {
                    e2ee_started=true;
                    let db=db.as_ref().ok_or_else(||anyhow::anyhow!("db path required for E2EE probe"))?.clone();
                    let service=zalo_app::e2ee_service::E2eeService::new(db,client.clone(),ws.clone());
                    match service.initialize_on_startup().await {
                        Ok(snapshot)=>println!("e2ee_initialize_ok={} device_initialized={}",true,snapshot.initialized),
                        Err(_)=>println!("e2ee_initialize_ok=false details_suppressed=true"),
                    }
                    let queues:Vec<_>=q_cmds.iter().chain(ctrl_q_cmds.iter()).filter(|q|zalo_app::e2ee_service::E2eeService::is_e2ee_offline_cmd(q.cmd)).map(|q|(q.cmd,q.sub_cmd)).collect();
                    println!("e2ee_queue_request_ok={}",service.sync_advertised_offline_queues(&queues).is_ok());
                }
                let mut seen=std::collections::BTreeSet::new();
                for q in q_cmds.iter().chain(ctrl_q_cmds.iter()) {
                    if queue_mode.is_empty() || matches!(q.cmd,513|514|515|516|517|518|519|713|715) || !seen.insert((q.cmd,q.sub_cmd)) {continue;}
                    if let Some(wanted)=queue_mode.strip_prefix("--cmd=") {
                        if wanted.parse::<u16>().ok()!=Some(q.cmd){continue;}
                    }
                    let cached=db.as_ref().and_then(|db| {
                        let action_key=match q.cmd {510=>Some("ws_q_510_action"),511=>Some("ws_q_511_action"),_=>None};
                        action_key.and_then(|key|db.get_kv(key).ok().flatten()).or_else(||db.get_kv(&format!("ws_q_{}_{}",q.cmd,q.sub_cmd)).ok().flatten())
                    });
                    println!("request_queue_cmd={} sub_cmd={} cached_cursor={}",q.cmd,q.sub_cmd,cached.is_some());
                    ws.request_offline_queue(q.cmd,q.sub_cmd,cached.is_none(),cached.as_deref())?;
                }
            },
            WsEvent::Disconnected{code,..}=>println!("ws_disconnected_code={code}"),
            WsEvent::Closed{code,..}=>println!("ws_closed_code={code}"),
            WsEvent::DuplicateConnection=>println!("duplicate_connection=true"),
            WsEvent::Error(error)=>{
                let kind=if error.contains("403"){"http_403"}else if error.contains("timed out")||error.contains("timeout"){"timeout"}else if error.contains("TLS")||error.contains("tls"){"tls"}else if error.contains("Protocol")||error.contains("protocol"){"protocol"}else if error.contains("IO")||error.contains("I/O"){"io"}else{"other"};
                println!("ws_error_kind={kind}");
            },
            WsEvent::Message(_)=>message_events+=1,
            _=>{},
        }
    }
    ws.stop();
    println!("observed_message_events={message_events}");
    Ok(())
}
