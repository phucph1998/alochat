//! UserNotifications bridge. Cocoa objects stay on the main queue; Rust owns no ObjC pointers.
use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::path::Path;
use std::sync::atomic::{AtomicI64, Ordering};

unsafe extern "C" {
    fn zalo_notifications_init();
    fn zalo_notifications_secure_umask();
    fn zalo_notifications_permission() -> i32;
    fn zalo_notifications_error() -> i32;
    fn zalo_notifications_refresh();
    fn zalo_notifications_request();
    fn zalo_notifications_send(json: *const c_char) -> i32;
    fn zalo_notifications_clear_group(group: *const c_char);
    fn zalo_notifications_clear_all();
    fn zalo_notifications_badge(count: i32);
    fn zalo_notifications_take_action() -> *mut c_char;
    fn zalo_notifications_free(value: *mut c_char);
    fn zalo_notifications_pump(milliseconds: i32);
    fn zalo_notifications_stat(which: i32) -> u32;
}

pub fn secure_umask() {
    unsafe { zalo_notifications_secure_umask() }
}

pub fn init() {
    unsafe { zalo_notifications_init() }
}
pub fn permission() -> super::NotificationPermission {
    static NEXT_REFRESH: AtomicI64 = AtomicI64::new(0);
    let now = chrono::Utc::now().timestamp();
    let next = NEXT_REFRESH.load(Ordering::Relaxed);
    if now >= next
        && NEXT_REFRESH
            .compare_exchange(next, now + 5, Ordering::Relaxed, Ordering::Relaxed)
            .is_ok()
    {
        unsafe { zalo_notifications_refresh() };
    }
    match unsafe { zalo_notifications_permission() } {
        1 => super::NotificationPermission::NotDetermined,
        2 => super::NotificationPermission::Denied,
        3 => super::NotificationPermission::Granted,
        -1 => super::NotificationPermission::Unavailable,
        _ => super::NotificationPermission::Loading,
    }
}
pub fn request_permission() {
    unsafe { zalo_notifications_request() }
}
pub fn last_error() -> i32 {
    unsafe { zalo_notifications_error() }
}

pub fn send(
    title: &str,
    body: &str,
    group: &str,
    kind: &str,
    route: &str,
    image: Option<&Path>,
) -> bool {
    let payload = serde_json::json!({
        "title": title, "body": body, "group": group,
        "identifier": format!("{kind}:{group}"), "route": route,
        "image": image.and_then(Path::to_str),
    });
    send_payload(payload)
}
fn send_payload(payload: serde_json::Value) -> bool {
    let Ok(payload) = CString::new(payload.to_string()) else {
        return false;
    };
    unsafe { zalo_notifications_send(payload.as_ptr()) != 0 }
}
pub fn send_reminder(
    title: &str,
    body: &str,
    thread: &str,
    thread_type: i32,
    identifier: &str,
    receipt: &str,
) -> bool {
    send_payload(serde_json::json!({
        "title": title, "body": body, "group": super::thread_toast_group(thread_type, thread),
        "identifier": identifier, "receipt": receipt, "route": format!("thread={thread_type}:{thread}"),
    }))
}
#[unsafe(no_mangle)]
extern "C" fn zingalo_notification_receipt(receipt: *const c_char, code: i32) {
    if receipt.is_null() {
        return;
    }
    // Cocoa owns the string for this callback; copy it before returning.
    let receipt = unsafe { CStr::from_ptr(receipt) }
        .to_string_lossy()
        .into_owned();
    super::record_notification_receipt(super::NotificationReceipt { receipt, code });
}

pub fn clear_group(group: &str) {
    if let Ok(group) = CString::new(group) {
        unsafe { zalo_notifications_clear_group(group.as_ptr()) }
    }
}
pub fn clear_all() {
    unsafe { zalo_notifications_clear_all() }
}
pub fn set_badge(count: i32) {
    unsafe { zalo_notifications_badge(count.max(0)) }
}
pub fn poll_actions() {
    loop {
        let route = unsafe { zalo_notifications_take_action() };
        if route.is_null() {
            break;
        }
        let text = unsafe { CStr::from_ptr(route) }
            .to_string_lossy()
            .into_owned();
        unsafe { zalo_notifications_free(route) };
        if let Some(action) = super::parse_toast_activation_args(&text, None) {
            super::enqueue_toast_action(action);
        }
    }
}

pub fn run_probe(request: bool) {
    init();
    unsafe { zalo_notifications_pump(1_000) };
    if request {
        request_permission();
        unsafe { zalo_notifications_pump(60_000) };
    }
    set_badge(7);
    let before_invalidated = unsafe { zalo_notifications_stat(0) };
    let queued = std::thread::spawn(|| {
        send(
            "Private test",
            "Must be invalidated",
            "invalidated",
            "test",
            "show",
            None,
        )
    })
    .join()
    .unwrap_or(false);
    clear_all();
    unsafe { zalo_notifications_pump(500) };
    let invalidated_was_blocked =
        !queued || unsafe { zalo_notifications_stat(0) } == before_invalidated;
    let accepted = send(
        "ZingAlo",
        "Thông báo thử — không gửi tin nhắn cho ai.",
        "probe",
        "test",
        "show",
        None,
    );
    unsafe { zalo_notifications_pump(12_000) };
    println!(
        "{}",
        serde_json::json!({
            "permission": format!("{:?}", permission()), "accepted": accepted,
            "invalidated_send_blocked": invalidated_was_blocked,
            "error_code": last_error(), "submitted": unsafe { zalo_notifications_stat(0) },
            "presented": unsafe { zalo_notifications_stat(1) }, "activated": unsafe { zalo_notifications_stat(2) },
            "in_notification_center": unsafe { zalo_notifications_stat(3) }, "badge": unsafe { zalo_notifications_stat(4) },
        })
    );
    set_badge(0);
}
