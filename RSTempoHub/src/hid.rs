//! Win32 HID 访问层：使用 SetupAPI + HidD_* + overlapped ReadFile/WriteFile 直接与 EDIFIER 设备通信，
//! 不依赖任何 C 库绑定。

use std::ffi::c_void;
use std::ptr;

use windows_sys::core::GUID;
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::*;
use windows_sys::Win32::Devices::HumanInterfaceDevice::*;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::IO::*;
use windows_sys::Win32::System::Threading::*;

use crate::protocol::VID_EDIFIER;

#[derive(Debug, Clone)]
pub struct HidDeviceInfo {
    pub path: String,
    pub vid: u16,
    pub pid: u16,
    pub usage_page: u16,
    pub usage: u16,
    pub input_len: u16,
    pub output_len: u16,
    pub product: String,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn inspect_path(path: &str) -> Option<HidDeviceInfo> {
    unsafe {
        let wpath = wide(path);
        // 仅查询属性，不需要读写权限。
        let handle = CreateFileW(
            wpath.as_ptr(),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            ptr::null(),
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            ptr::null_mut(),
        );
        if handle == INVALID_HANDLE_VALUE || handle.is_null() {
            return None;
        }
        let mut attrs: HIDD_ATTRIBUTES = std::mem::zeroed();
        attrs.Size = std::mem::size_of::<HIDD_ATTRIBUTES>() as u32;
        let mut info = None;
        if HidD_GetAttributes(handle, &mut attrs) && attrs.VendorID == VID_EDIFIER {
            let mut preparsed: PHIDP_PREPARSED_DATA = 0;
            if HidD_GetPreparsedData(handle, &mut preparsed) && preparsed != 0 {
                let mut caps: HIDP_CAPS = std::mem::zeroed();
                let status = HidP_GetCaps(preparsed, &mut caps);
                HidD_FreePreparsedData(preparsed);
                if status == 0x0011_0000 {
                    let mut pbuf = [0u16; 128];
                    let mut product = String::new();
                    if HidD_GetProductString(
                        handle,
                        pbuf.as_mut_ptr() as *mut c_void,
                        (pbuf.len() * 2) as u32,
                    ) {
                        let len = pbuf.iter().position(|&c| c == 0).unwrap_or(0);
                        product = String::from_utf16_lossy(&pbuf[..len]);
                    }
                    info = Some(HidDeviceInfo {
                        path: path.to_string(),
                        vid: attrs.VendorID,
                        pid: attrs.ProductID,
                        usage_page: caps.UsagePage,
                        usage: caps.Usage,
                        input_len: caps.InputReportByteLength,
                        output_len: caps.OutputReportByteLength,
                        product,
                    });
                }
            }
        }
        CloseHandle(handle);
        info
    }
}

fn is_private_usage(info: &HidDeviceInfo) -> bool {
    (info.usage_page == 65300 || info.usage_page == 65280) && info.usage == 1
}

/// 枚举当前连接的 EDIFIER HID 候选接口，私有用途页 / 已知 PID 优先。
pub fn enumerate_edifier() -> Vec<HidDeviceInfo> {
    let mut result = Vec::new();
    unsafe {
        let mut guid: GUID = std::mem::zeroed();
        HidD_GetHidGuid(&mut guid);
        let set = SetupDiGetClassDevsW(
            &guid,
            ptr::null(),
            ptr::null_mut(),
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        );
        if set == 0 || set == -1 {
            return result;
        }
        let mut idx = 0u32;
        loop {
            let mut did: SP_DEVICE_INTERFACE_DATA = std::mem::zeroed();
            did.cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;
            if SetupDiEnumDeviceInterfaces(set, ptr::null(), &guid, idx, &mut did) == 0 {
                break;
            }
            idx += 1;
            let mut needed = 0u32;
            SetupDiGetDeviceInterfaceDetailW(
                set,
                &did,
                ptr::null_mut(),
                0,
                &mut needed,
                ptr::null_mut(),
            );
            if needed == 0 {
                continue;
            }
            let mut words = vec![0u64; (needed as usize + 7) / 8];
            let detail = words.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*detail).cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            if SetupDiGetDeviceInterfaceDetailW(
                set,
                &did,
                detail,
                needed,
                &mut needed,
                ptr::null_mut(),
            ) == 0
            {
                continue;
            }
            let path_ptr = (*detail).DevicePath.as_ptr();
            let mut len = 0usize;
            while *path_ptr.add(len) != 0 && len < 4096 {
                len += 1;
            }
            let path = String::from_utf16_lossy(std::slice::from_raw_parts(path_ptr, len));
            if let Some(info) = inspect_path(&path) {
                if is_private_usage(&info) || crate::catalog::product_name(info.pid).is_some() {
                    result.push(info);
                }
            }
        }
        SetupDiDestroyDeviceInfoList(set);
    }
    result.sort_by_key(|i| {
        (
            !is_private_usage(i),
            crate::catalog::product_name(i.pid).is_none(),
            i.path.clone(),
        )
    });
    result
}

/// 已打开的 HID 句柄（overlapped 模式）。
pub struct HidHandle {
    handle: HANDLE,
    event: HANDLE,
    read_buf: Vec<u8>,
    pub info: HidDeviceInfo,
}

unsafe impl Send for HidHandle {}

impl HidHandle {
    pub fn open(info: &HidDeviceInfo) -> Result<HidHandle, String> {
        unsafe {
            let wpath = wide(&info.path);
            let handle = CreateFileW(
                wpath.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                ptr::null(),
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                ptr::null_mut(),
            );
            if handle == INVALID_HANDLE_VALUE || handle.is_null() {
                return Err(format!("CreateFileW 失败: {}", std::io::Error::last_os_error()));
            }
            let event = CreateEventW(ptr::null(), 1, 0, ptr::null());
            if event.is_null() {
                CloseHandle(handle);
                return Err("CreateEventW 失败".into());
            }
            HidD_SetNumInputBuffers(handle, 64);
            HidD_FlushQueue(handle);
            let rlen = (info.input_len.max(64) as usize).min(512);
            Ok(HidHandle {
                handle,
                event,
                read_buf: vec![0u8; rlen],
                info: info.clone(),
            })
        }
    }

    /// 写入 64 字节输出报告（首字节 0x2E 即 Report ID）。
    pub fn write(&mut self, data: &[u8; 64]) -> Result<(), String> {
        unsafe {
            ResetEvent(self.event);
            let mut ov: OVERLAPPED = std::mem::zeroed();
            ov.hEvent = self.event;
            let mut written = 0u32;
            let ok = WriteFile(
                self.handle,
                data.as_ptr(),
                data.len() as u32,
                &mut written,
                &mut ov,
            );
            if ok != 0 {
                return Ok(());
            }
            let err = GetLastError();
            if err != ERROR_IO_PENDING {
                return Err(format!("WriteFile 失败: {err}"));
            }
            let w = WaitForSingleObject(self.event, 800);
            if w == WAIT_OBJECT_0 {
                let mut done = 0u32;
                if GetOverlappedResult(self.handle, &ov, &mut done, 0) != 0 {
                    return Ok(());
                }
                return Err(format!(
                    "写入未完成: {}",
                    std::io::Error::last_os_error()
                ));
            }
            CancelIoEx(self.handle, &ov);
            let mut done = 0u32;
            GetOverlappedResult(self.handle, &ov, &mut done, 1);
            Err("写入超时".into())
        }
    }

    /// 读取一条输入报告；`Ok(None)` 表示超时无数据，`Err` 表示设备断开或 I/O 错误。
    pub fn read(&mut self, timeout_ms: u32) -> Result<Option<Vec<u8>>, String> {
        unsafe {
            ResetEvent(self.event);
            let mut ov: OVERLAPPED = std::mem::zeroed();
            ov.hEvent = self.event;
            let mut got = 0u32;
            let ok = ReadFile(
                self.handle,
                self.read_buf.as_mut_ptr(),
                self.read_buf.len() as u32,
                &mut got,
                &mut ov,
            );
            if ok != 0 {
                return Ok(Some(self.read_buf[..got as usize].to_vec()));
            }
            let err = GetLastError();
            if err != ERROR_IO_PENDING {
                return Err(format!("ReadFile 失败: {err}"));
            }
            let w = WaitForSingleObject(self.event, timeout_ms);
            match w {
                WAIT_OBJECT_0 => {
                    let mut done = 0u32;
                    if GetOverlappedResult(self.handle, &ov, &mut done, 0) != 0 {
                        Ok(Some(self.read_buf[..done as usize].to_vec()))
                    } else {
                        let e = GetLastError();
                        if e == ERROR_OPERATION_ABORTED {
                            Ok(None)
                        } else {
                            Err(format!("读取未完成: {e}"))
                        }
                    }
                }
                WAIT_TIMEOUT => {
                    CancelIoEx(self.handle, &ov);
                    let mut done = 0u32;
                    GetOverlappedResult(self.handle, &ov, &mut done, 1);
                    Ok(None)
                }
                _ => Err("等待读取事件失败".into()),
            }
        }
    }
}

impl Drop for HidHandle {
    fn drop(&mut self) {
        unsafe {
            CancelIoEx(self.handle, ptr::null());
            CloseHandle(self.event);
            CloseHandle(self.handle);
        }
    }
}
