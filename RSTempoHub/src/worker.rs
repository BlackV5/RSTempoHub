//! 后台工作线程：负责枚举 / 握手 / 读写 HID 设备（或驱动演示设备），
//! 与界面线程之间通过 `mpsc` 通道和 `cpui::Waker` 通信。

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use cpui::Waker;

use crate::catalog;
use crate::demo::{DemoDevice, DEMO_PID};
use crate::hid::{self, HidDeviceInfo, HidHandle};
use crate::protocol::{self, Encryption, VID_EDIFIER};

const READ_SLICE: Duration = Duration::from_millis(20);
const HANDSHAKE_TIMEOUT: Duration = Duration::from_millis(450);
const IDLE_SCAN_INTERVAL: Duration = Duration::from_millis(650);

pub enum UiCommand {
    /// 发送一条 EC 指令（未加密负载由 worker 按会话加密方式处理）
    Send { index: u16, payload: Vec<u8> },
    SetWaker(Waker),
    SetDemo(bool),
    Rescan,
}

#[derive(Debug, Clone)]
pub enum Event {
    Scanning,
    Connected {
        path: String,
        pid: u16,
        vid: u16,
        product: String,
        is_demo: bool,
    },
    Disconnected {
        reason: Option<String>,
    },
    Report {
        index: u16,
        payload: Vec<u8>,
    },
}

pub fn spawn(rx: Receiver<UiCommand>, tx: Sender<Event>, initial_demo: bool) {
    let _ = thread::Builder::new()
        .name("rstempohub-worker".into())
        .spawn(move || {
            let mut waker: Option<Waker> = None;
            let mut demo = initial_demo;
            run(rx, tx, &mut waker, &mut demo);
        });
}

fn wake(waker: &Option<Waker>) {
    if let Some(w) = waker {
        w.wake();
    }
}

fn run(
    rx: Receiver<UiCommand>,
    tx: Sender<Event>,
    waker: &mut Option<Waker>,
    demo: &mut bool,
) {
    let mut need_scan_event = true;
    loop {
        if *demo {
            need_scan_event = true;
            if !run_demo(&rx, &tx, waker, demo) {
                return;
            }
            continue;
        }
        if need_scan_event {
            let _ = tx.send(Event::Scanning);
            wake(waker);
            need_scan_event = false;
        }
        let devices = hid::enumerate_edifier();
        if devices.is_empty() {
            match wait_idle(&rx, waker, demo, IDLE_SCAN_INTERVAL) {
                Idle::Continue => continue,
                Idle::Closed => return,
            }
        }
        let mut any = false;
        for info in &devices {
            match serve_device(info, &rx, &tx, waker, demo) {
                Serve::Ended => {
                    any = true;
                    need_scan_event = true;
                    if *demo {
                        break;
                    }
                }
                Serve::Failed => {
                    if *demo {
                        break;
                    }
                }
                Serve::Closed => return,
            }
        }
        if any {
            // 回到循环顶部：重新广播 Scanning 并重新枚举
            need_scan_event = true;
        }
    }
}

enum Idle {
    Continue,
    Closed,
}

/// 没有可连接设备时等待；期间仍响应界面发来的演示模式 / 唤醒器等指令。
fn wait_idle(
    rx: &Receiver<UiCommand>,
    waker: &mut Option<Waker>,
    demo: &mut bool,
    timeout: Duration,
) -> Idle {
    let deadline = Instant::now() + timeout;
    loop {
        let now = Instant::now();
        if now >= deadline {
            return Idle::Continue;
        }
        let wait = (deadline - now).min(Duration::from_millis(120));
        match rx.recv_timeout(wait) {
            Ok(UiCommand::SetWaker(w)) => *waker = Some(w),
            Ok(UiCommand::SetDemo(true)) => *demo = true,
            Ok(UiCommand::Rescan) => return Idle::Continue,
            Ok(UiCommand::SetDemo(false)) | Ok(UiCommand::Send { .. }) => {}
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Idle::Closed,
        }
        if *demo {
            return Idle::Continue;
        }
    }
}

enum Serve {
    /// 会话结束（断开或切换到演示模式），需要重新扫描
    Ended,
    /// 握手失败，尝试下一个候选接口
    Failed,
    /// 界面通道已关闭，线程退出
    Closed,
}

fn end_session(tx: &Sender<Event>, waker: &Option<Waker>, reason: Option<String>) -> Serve {
    let _ = tx.send(Event::Disconnected { reason });
    wake(waker);
    Serve::Ended
}

/// 对单个 HID 候选接口执行握手并进入读写循环。
fn serve_device(
    info: &HidDeviceInfo,
    rx: &Receiver<UiCommand>,
    tx: &Sender<Event>,
    waker: &mut Option<Waker>,
    demo: &mut bool,
) -> Serve {
    let mut handle = match HidHandle::open(info) {
        Ok(h) => h,
        Err(_) => return Serve::Failed,
    };

    // ---- 握手：发送 0x65（不加密），从应答第 2 字节获取会话加密方式 ----
    let hs_frame = protocol::build_frame(protocol::CM_BASE_INFO, &[], Encryption::None, info.pid);
    let mut mode = Encryption::None;
    let mut handshook = false;
    'attempts: for _ in 0..3 {
        if handle.write(&hs_frame).is_err() {
            return Serve::Failed;
        }
        let deadline = Instant::now() + HANDSHAKE_TIMEOUT;
        while Instant::now() < deadline {
            match handle.read(40) {
                Ok(Some(raw)) => {
                    if let Some(rep) = protocol::parse_report(&raw, Encryption::None, info.pid) {
                        if rep.index == protocol::CM_BASE_INFO {
                            let enc = rep.payload.get(1).copied().unwrap_or(0);
                            mode = Encryption::from_byte(enc);
                            handshook = true;
                            break 'attempts;
                        }
                    }
                }
                Ok(None) => {}
                Err(_) => return Serve::Failed,
            }
        }
    }
    if !handshook {
        return Serve::Failed;
    }

    let product = if info.product.trim().is_empty() {
        catalog::product_name(info.pid).unwrap_or("EDIFIER 设备").to_string()
    } else {
        info.product.trim().to_string()
    };
    let _ = tx.send(Event::Connected {
        path: info.path.clone(),
        pid: info.pid,
        vid: info.vid,
        product,
        is_demo: false,
    });
    wake(waker);

    // ---- 已连接：收发循环 ----
    loop {
        // 命令队列（非阻塞排空）
        loop {
            match rx.try_recv() {
                Ok(UiCommand::Send { index, payload }) => {
                    let frame = protocol::build_frame(index, &payload, mode, info.pid);
                    if let Err(e) = handle.write(&frame) {
                        return end_session(tx, waker, Some(e));
                    }
                }
                Ok(UiCommand::SetWaker(w)) => *waker = Some(w),
                Ok(UiCommand::SetDemo(true)) => {
                    *demo = true;
                    return end_session(tx, waker, None);
                }
                Ok(UiCommand::SetDemo(false)) => {}
                Ok(UiCommand::Rescan) => return end_session(tx, waker, None),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return Serve::Closed,
            }
        }
        match handle.read(READ_SLICE.as_millis() as u32) {
            Ok(Some(raw)) => {
                if let Some(rep) = protocol::parse_report(&raw, mode, info.pid) {
                    if rep.index == protocol::CM_BASE_INFO {
                        if let Some(&b) = rep.payload.get(1) {
                            mode = Encryption::from_byte(b);
                        }
                    } else {
                        let _ = tx.send(Event::Report {
                            index: rep.index,
                            payload: rep.payload,
                        });
                        wake(waker);
                    }
                }
            }
            Ok(None) => {}
            Err(e) => return end_session(tx, waker, Some(e)),
        }
    }
}

/// 演示模式会话。
fn run_demo(
    rx: &Receiver<UiCommand>,
    tx: &Sender<Event>,
    waker: &mut Option<Waker>,
    demo: &mut bool,
) -> bool {
    let mut dev = DemoDevice::new();
    let _ = tx.send(Event::Connected {
        path: "demo://halo-space".into(),
        pid: DEMO_PID,
        vid: VID_EDIFIER,
        product: "Halo Space (演示)".into(),
        is_demo: true,
    });
    wake(waker);
    loop {
        match rx.recv_timeout(Duration::from_millis(10)) {
            Ok(UiCommand::Send { index, payload }) => {
                for (i, p) in dev.handle(index, &payload) {
                    let _ = tx.send(Event::Report {
                        index: i,
                        payload: p,
                    });
                }
                wake(waker);
            }
            Ok(UiCommand::SetWaker(w)) => *waker = Some(w),
            Ok(UiCommand::SetDemo(false)) => {
                *demo = false;
                let _ = tx.send(Event::Disconnected { reason: None });
                wake(waker);
                return true;
            }
            Ok(UiCommand::SetDemo(true)) | Ok(UiCommand::Rescan) => {}
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return false,
        }
    }
}
