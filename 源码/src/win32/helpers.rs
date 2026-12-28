use core::ffi::c_void;
use core::ptr::{null, null_mut};
use std::ops::Deref;
use crate::win32::{AttachConsole, GetConsoleMode, GetStdHandle, HANDLE, HWND, MessageBoxW, WriteConsoleW, WriteFile};

const WIDE_INLINE: usize = 96;

/// 短字符串零堆分配 UTF-16 缓冲；保留尾部 NUL，`Deref` 得到的切片长度包含 NUL（与旧 `Vec<u16>` 一致）。
/// 超过 96 个 UTF-16 单元的长路径/长文本自动回退堆缓冲。
#[derive(Clone)]
pub enum WideBuf {
    Inline { buf: [u16; WIDE_INLINE], len: usize },
    Heap(Vec<u16>),
}

impl WideBuf {
    pub fn as_ptr(&self) -> *const u16 {
        match self {
            WideBuf::Inline { buf, .. } => buf.as_ptr(),
            WideBuf::Heap(v) => v.as_ptr(),
        }
    }
}

impl Deref for WideBuf {
    type Target = [u16];
    fn deref(&self) -> &[u16] {
        match self {
            WideBuf::Inline { buf, len } => &buf[..(*len + 1).min(WIDE_INLINE)],
            WideBuf::Heap(v) => v.as_slice(),
        }
    }
}

pub fn wide(s: &str) -> WideBuf {
    let n = s.encode_utf16().count();
    if n < WIDE_INLINE {
        let mut buf = [0u16; WIDE_INLINE];
        for (i, u) in s.encode_utf16().enumerate() { buf[i] = u; }
        buf[n] = 0;
        WideBuf::Inline { buf, len: n }
    } else {
        let v: Vec<u16> = s.encode_utf16().chain(std::iter::once(0)).collect();
        WideBuf::Heap(v)
    }
}

pub fn attach_console() {
    unsafe {
        AttachConsole(u32::MAX);
    }
}

pub fn console_out(s: &str) {
    unsafe {
        let h = GetStdHandle(0xFFFF_FFF5); // STD_OUTPUT_HANDLE = -11
        if h.is_null() || h == (-1isize) as HANDLE {
            return;
        }
        let mut mode: u32 = 0;
        if GetConsoleMode(h, &mut mode) != 0 {
            let w: Vec<u16> = s.encode_utf16().collect();
            let mut written: u32 = 0;
            WriteConsoleW(h, w.as_ptr() as *const c_void, w.len() as u32, &mut written, null());
        } else {
            let mut written: u32 = 0;
            WriteFile(h, s.as_ptr() as *const c_void, s.len() as u32, &mut written, null());
        }
    }
}

pub fn msgbox_err_owner(owner: HWND, text: &str) {
    unsafe {
        let t = wide(text);
        let c = wide("文件夹备注");
        MessageBoxW(owner, t.as_ptr(), c.as_ptr(), 0x10); // MB_ICONERROR
    }
}

pub fn msgbox_err(text: &str) {
    msgbox_err_owner(null_mut(), text);
}

pub fn confirm_yes(owner: HWND, text: &str, caption: &str) -> bool {
    unsafe {
        let t = wide(text);
        let c = wide(caption);
        MessageBoxW(owner, t.as_ptr(), c.as_ptr(), 0x4 | 0x30 /*MB_YESNO|MB_ICONWARNING*/) == 6 /*IDYES*/
    }
}