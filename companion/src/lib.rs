use std::{
    sync::{
        LazyLock, Mutex, MutexGuard,
        atomic::{AtomicU32, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

use bandtotp_core::{MAX_ENTRIES, MAX_UNIX_MS, MIN_UNIX_MS};
use serde_json::Value;

mod about;
mod formats;
mod icons;
mod screen;
mod sync;

wit_bindgen::generate!({
    path: "wit",
    world: "bandauth",
    generate_all,
});

use astrobox::psys_host_v4::{canopusconnect as host_connect, device, dialog, timer};
use exports::astrobox::{psys_plugin_v4::canopusconnect, psys_web_v5::backend};
use screen::Action;
use sync::{Failure, Next, Operation, Pending, Step};

const MODULE_NAME: &str = "bandauth";
const SYNC_TIMEOUT_MS: u64 = 5_000;

static NEXT_TX: LazyLock<AtomicU32> = LazyLock::new(|| {
    use std::hash::{BuildHasher, RandomState};

    AtomicU32::new(RandomState::new().hash_one(MODULE_NAME) as u32)
});
static STATE: LazyLock<Mutex<AppState>> = LazyLock::new(|| Mutex::new(AppState::default()));

#[derive(Clone)]
struct Target {
    addr: String,
    name: String,
}

#[derive(Clone)]
struct Snapshot {
    token: u32,
    id: u64,
    labels: Vec<String>,
}

#[derive(Default)]
struct AppState {
    target: Option<Target>,
    choices: Vec<Target>,
    selected_device: String,
    snapshot: Option<Snapshot>,
    revision: u64,
    imported: u32,
    upload: Option<screen::Upload>,
    queued: Option<(u64, Action)>,
    message: String,
    read_notice: String,
    clear_draft_on_success: bool,
    error: bool,
    busy: bool,
    pending: Option<Pending>,
}

impl AppState {
    fn clear_list(&mut self) {
        self.snapshot = None;
    }

    fn disconnect(&mut self) {
        self.clear_list();
        self.target = None;
        self.set_status("手环已断开。重新连接后请读取手环数据。", true);
    }

    fn set_status(&mut self, message: impl Into<String>, error: bool) {
        self.message = message.into();
        self.error = error;
    }
}

struct Plugin;

impl backend::Guest for Plugin {
    async fn on_load() -> Result<(), String> {
        Ok(())
    }

    async fn on_event(kind: backend::EventType, payload: String) {
        match kind {
            backend::EventType::Timer => handle_timer_event(&payload).await,
            backend::EventType::DeviceAction => {
                let Ok(event) = serde_json::from_str::<Value>(&payload) else {
                    return;
                };
                let mut state = lock_state();
                // In-flight writes must still resolve through their acknowledgement or timeout.
                if !state.busy
                    && event["action"] == "disconnected"
                    && state
                        .target
                        .as_ref()
                        .is_some_and(|t| event["addr"] == t.addr)
                {
                    state.disconnect();
                    drop(state);
                    screen::publish();
                }
            }
            _ => {}
        }
    }

    async fn on_web_request(method: String, payload: String) -> Result<String, String> {
        screen::request(&method, &payload)
    }
}

impl canopusconnect::Guest for Plugin {
    async fn on_message(addr: String, module: String, payload: canopusconnect::Payload) {
        if module != MODULE_NAME {
            return;
        }
        let canopusconnect::Payload::Binary(bytes) = payload else {
            return;
        };
        let action = lock_state().pending.as_mut().and_then(|pending| {
            pending
                .receive(&addr, &bytes)
                .map(|(timer, next)| (pending.tx, timer, next))
        });
        if let Some((tx, timer_id, next)) = action {
            timer::clear_timer(timer_id);
            drive_sync(tx, next).await;
        }
    }
}

async fn run(action: Action) {
    let result = match action {
        Action::Read(chosen) => read_device(chosen).await,
        Action::Import(text) => append_entries(text).await,
        Action::Delete(mask) => delete_entries(mask).await,
        Action::Reorder(order) => reorder_entries(order).await,
        Action::About => {
            about::show().await;
            Ok(None)
        }
    };
    match result {
        Ok(Some(operation)) => start_sync(operation).await,
        Ok(None) => {
            lock_state().busy = false;
            screen::publish();
        }
        Err(error) => fail_local(error),
    }
}

fn next_tx() -> u32 {
    NEXT_TX.fetch_add(1, Ordering::Relaxed)
}

async fn read_device(chosen: bool) -> Result<Option<Pending>, String> {
    let devices: Vec<_> = device::get_connected_device_list()
        .await
        .into_iter()
        .filter(|item| !item.addr.is_empty())
        .map(|item| Target {
            addr: item.addr,
            name: item.name,
        })
        .collect();
    let mut state = lock_state();
    state.clear_list();
    state.target = None;
    let target = match devices.as_slice() {
        [] => {
            state.choices.clear();
            return Err("没有已连接的手环。请在 AstroBox 连接后重试。".to_owned());
        }
        _ if chosen => {
            let target = devices
                .iter()
                .find(|item| item.addr == state.selected_device)
                .cloned();
            if target.is_none() {
                state.selected_device = devices[0].addr.clone();
                state.choices = devices;
                return Err("所选设备已断开，请重新选择。".to_owned());
            }
            target.unwrap()
        }
        [only] => only.clone(),
        [first, ..] => {
            if !devices
                .iter()
                .any(|item| item.addr == state.selected_device)
            {
                state.selected_device = first.addr.clone();
            }
            state.choices = devices;
            state.set_status("", false);
            return Ok(None);
        }
    };
    state.selected_device.clone_from(&target.addr);
    state.choices.clear();
    let addr = target.addr.clone();
    state.target = Some(target);
    Ok(Some(Pending::read(addr, next_tx())))
}

fn current_band() -> Result<(Target, Snapshot), String> {
    let state = lock_state();
    state
        .target
        .clone()
        .zip(state.snapshot.clone())
        .ok_or_else(|| "请先读取手环数据。".to_owned())
}

async fn require_connection(addr: &str) -> Result<(), String> {
    if device::get_connected_device_list()
        .await
        .iter()
        .any(|item| item.addr == addr)
    {
        Ok(())
    } else {
        let mut state = lock_state();
        state.disconnect();
        Err(state.message.clone())
    }
}

async fn append_entries(text: Option<String>) -> Result<Option<Pending>, String> {
    let (target, list) = current_band()?;
    let from_file = text.is_none();
    let bytes = if let Some(text) = text {
        text.into_bytes()
    } else {
        match dialog::pick_file(
            dialog::PickConfig {
                read: true,
                copy_to: None,
            },
            dialog::FilterConfig {
                multiple: false,
                extensions: Vec::new(),
                default_directory: String::new(),
                default_file_name: String::new(),
            },
        )
        .await
        {
            Ok(file) if !file.name.is_empty() => file.data,
            Ok(_) => return Ok(None),
            Err(_) => return Err("未导入文件。请检查所选文件后重试。".to_owned()),
        }
    };
    let entries = formats::auto_import(&bytes)?;
    unix_time_ms()?;
    require_connection(&target.addr).await?;
    let pending = Pending::append(target.addr, next_tx(), list.id, &entries)
        .map_err(|_| "无法编码导入数据。".to_owned())?;
    lock_state().clear_draft_on_success = !from_file;
    Ok(Some(pending))
}

async fn delete_entries(mask: u32) -> Result<Option<Pending>, String> {
    let (target, list) = current_band()?;
    let result = dialog::show_dialog(
        dialog::DialogType::Alert,
        dialog::DialogStyle::System,
        dialog::DialogInfo {
            title: "删除选中的 TOTP？".to_owned(),
            content: format!(
                "将从 {} 删除 {} 项。删除后无法从手环恢复。",
                target.name,
                mask.count_ones()
            ),
            buttons: vec![
                dialog::DialogButton {
                    id: "cancel".to_owned(),
                    primary: false,
                    content: "取消".to_owned(),
                },
                dialog::DialogButton {
                    id: "delete".to_owned(),
                    primary: true,
                    content: "确认删除".to_owned(),
                },
            ],
        },
    )
    .await;
    if result.clicked_btn_id != "delete" {
        return Ok(None);
    }
    require_connection(&target.addr).await?;
    Ok(Some(Pending::delete(target.addr, next_tx(), list.id, mask)))
}

async fn reorder_entries(order: Vec<u8>) -> Result<Option<Pending>, String> {
    let (target, list) = current_band()?;
    require_connection(&target.addr).await?;
    Ok(Some(Pending::reorder(
        target.addr,
        next_tx(),
        list.id,
        &order,
    )))
}

fn fail_local(error: String) {
    {
        let mut state = lock_state();
        state.busy = false;
        state.set_status(error, true);
    }
    screen::publish();
}

async fn start_sync(pending: Pending) {
    let addr = pending.addr.clone();
    let tx = pending.tx;
    lock_state().pending = Some(pending);
    if host_connect::listen(addr, MODULE_NAME.to_owned())
        .await
        .is_err()
    {
        let message = {
            let mut state = lock_state();
            state.pending = None;
            state.clear_draft_on_success = false;
            "无法连接手环模块，请重试。".to_owned()
        };
        fail_local(message);
        return;
    }
    drive_sync(tx, Next::Send).await;
}

async fn drive_sync(mut tx: u32, mut next: Next) {
    loop {
        match next {
            Next::Wait => return,
            Next::Send => {
                let (addr, frame, changed) = {
                    let mut state = lock_state();
                    let Some(pending) = state.pending.as_mut().filter(|item| item.tx == tx) else {
                        return;
                    };
                    let frame = pending.start_send(unix_time_ms);
                    let addr = pending.addr.clone();
                    let progress = pending.progress();
                    let changed = state.message != progress;
                    state.set_status(progress, false);
                    (addr, frame, changed)
                };
                let frame = match frame {
                    Ok(Some(frame)) => frame,
                    Ok(None) => return,
                    Err(message) => {
                        let _ = finish_sync(tx, Err(message)).await;
                        return;
                    }
                };
                if changed {
                    screen::publish();
                }
                let failed = host_connect::send(
                    addr,
                    MODULE_NAME.to_owned(),
                    host_connect::Payload::Binary(frame.to_vec()),
                )
                .await
                .is_err();
                let mut state = lock_state();
                let Some(pending) = state.pending.as_mut().filter(|item| item.tx == tx) else {
                    return;
                };
                next = pending.sent(failed, || {
                    timer::set_timeout(SYNC_TIMEOUT_MS, sync::TIMEOUT_PAYLOAD)
                });
            }
            Next::Finish(result) => {
                if let Some(read_tx) = finish_sync(tx, result.map_err(sync_error)).await {
                    tx = read_tx;
                    next = Next::Send;
                } else {
                    return;
                }
            }
        }
    }
}

async fn finish_sync(tx: u32, result: Result<(), String>) -> Option<u32> {
    let addr = {
        let mut state = lock_state();
        if state.pending.as_ref().is_none_or(|item| item.tx != tx) {
            return None;
        }
        let pending = state.pending.take().unwrap();
        let notice = std::mem::take(&mut state.read_notice);
        let clear_draft = std::mem::take(&mut state.clear_draft_on_success);
        match (pending.operation, result) {
            (Operation::Read, Ok(())) => {
                let (icons, warning) = pending.icon_notice();
                state.set_status(notice + &icons, warning);
                state.snapshot = Some(Snapshot {
                    token: tx,
                    id: pending.snapshot,
                    labels: pending.labels,
                });
            }
            (Operation::Read, Err(error)) => {
                state.clear_list();
                state.set_status(
                    if notice.is_empty() {
                        error
                    } else {
                        format!("{notice} {error}")
                    },
                    true,
                );
            }
            (operation, Ok(())) => {
                state.clear_list();
                state.read_notice = match operation {
                    Operation::Append(count) => {
                        if clear_draft {
                            state.imported = state.imported.wrapping_add(1);
                        }
                        let skipped = pending.duplicates;
                        let added = count - skipped;
                        if skipped == 0 {
                            format!("已添加 {added} 项。")
                        } else {
                            format!("已添加 {added} 项，已跳过 {skipped} 项重复验证码。")
                        }
                    }
                    Operation::Delete(count) => format!("已删除 {count} 项。"),
                    Operation::Reorder => "已保存手环上的排序。".to_owned(),
                    Operation::Read => unreachable!(),
                };
                let read_tx = next_tx();
                state.pending = Some(Pending::read(pending.addr, read_tx));
                return Some(read_tx);
            }
            (_, Err(error)) => {
                state.clear_list();
                state.set_status(error, true);
            }
        }
        pending.addr
    };
    let _ = host_connect::unlisten(addr, MODULE_NAME.to_owned()).await;
    lock_state().busy = false;
    screen::publish();
    None
}

async fn handle_timer_event(payload: &str) {
    let Ok(value) = serde_json::from_str::<Value>(payload) else {
        return;
    };
    if value["kind"] != "timeout" {
        return;
    }
    let Some(timer_id) = value["timerId"].as_u64() else {
        return;
    };
    match value["payload"].as_str() {
        Some(screen::START) => {
            let queued = lock_state().queued.take_if(|(id, _)| *id == timer_id);
            if let Some((_, action)) = queued {
                run(action).await;
            }
            return;
        }
        Some(screen::EXPIRE) => return screen::expire(timer_id),
        Some(sync::TIMEOUT_PAYLOAD) => {}
        _ => return,
    }
    let action = lock_state()
        .pending
        .as_mut()
        .and_then(|pending| pending.timed_out(timer_id).map(|next| (pending.tx, next)));
    if let Some((tx, next)) = action {
        drive_sync(tx, next).await;
    }
}

fn sync_error(error: Failure) -> String {
    use bandtotp_core::sync::{ACK_FULL, ACK_NO_TRANSACTION, ACK_STALE, ACK_STORAGE_FAILED};

    match error {
        Failure::Unconfirmed {
            step: Step::Reorder,
            ..
        } => "手环未确认排序。请重新读取列表；如果仍不生效，请更新手环模块。",
        Failure::Device {
            status: ACK_STALE | ACK_NO_TRANSACTION,
            ..
        } => "手环列表或连接状态已变化，请重新读取后再操作。",
        Failure::Device {
            status: ACK_FULL, ..
        } => "手环容量不足，请重新读取列表。",
        Failure::Device {
            status: ACK_STORAGE_FAILED,
            step: Step::List(_),
        } => "手环无法读取密钥存储。请检查手环后重试。",
        Failure::Device {
            status: ACK_STORAGE_FAILED,
            ..
        } => "手环保存失败，原有条目未改变。请重新读取列表。",
        Failure::Device { .. } => "手环拒绝了请求，请重新读取列表后再试。",
        Failure::Unconfirmed {
            step: Step::List(_),
            ..
        } => "未能读取手环列表。请检查连接，并确认已安装模块 ID 为 bandauth 的手环包。",
        Failure::Unconfirmed {
            step: Step::Commit | Step::Delete,
            ..
        } => "手环未确认是否保存成功。请先重新读取列表，再决定是否重试。",
        Failure::Unconfirmed { .. } => "导入没有提交。请检查连接并重新读取手环数据。",
    }
    .to_owned()
}

fn unix_time_ms() -> Result<u64, String> {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "系统时间无效。".to_owned())?
        .as_millis() as u64;
    (MIN_UNIX_MS..MAX_UNIX_MS)
        .contains(&millis)
        .then_some(millis)
        .ok_or_else(|| "系统 UTC 时间须在 2000 至 2200 年之间。".to_owned())
}

fn lock_state() -> MutexGuard<'static, AppState> {
    STATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

export!(Plugin);
