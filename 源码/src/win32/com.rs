#![allow(clippy::missing_safety_doc)] // FFI/Windows 指针入口，调用前提由调用约定与函数注释约束
use core::ffi::c_void;
use core::ptr::null_mut;
use crate::consts::GUID_NULL;
use crate::win32::wide;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct GUID { pub d1: u32, pub d2: u16, pub d3: u16, pub d4: [u8; 8] }

#[repr(C)]
#[derive(Clone, Copy)]
pub struct VARIANT {
    pub vt: u16,
    pub r1: u16,
    pub r2: u16,
    pub r3: u16,
    pub data: [usize; 2],
}

const _: () = assert!(std::mem::size_of::<VARIANT>() == 24);

#[repr(C)]
pub struct DISPPARAMS {
    pub rgvarg: *mut VARIANT,
    pub rgdispid_named_args: *mut i32,
    pub c_args: u32,
    pub c_named_args: u32,
}

pub fn variant_empty() -> VARIANT { VARIANT { vt: 0, r1: 0, r2: 0, r3: 0, data: [0, 0] } }

pub fn variant_i4(v: i32) -> VARIANT {
    let mut x = variant_empty();
    x.vt = 3;
    x.data[0] = v as u32 as usize;
    x
}

pub unsafe fn com_fn<T: Copy>(p: *mut c_void, idx: usize) -> T {
    let vt = *(p as *const *const usize);
    let fp = *vt.add(idx);
    std::mem::transmute_copy::<usize, T>(&fp)
}

pub unsafe fn com_release(p: *mut c_void) {
    if p.is_null() {
        return;
    }
    let f: unsafe extern "system" fn(*mut c_void) -> u32 = com_fn(p, 2);
    f(p);
}

pub unsafe fn variant_bstr_value(v: &VARIANT) -> Option<String> {
    if v.vt != 8 {
        return None;
    }
    let p = v.data[0] as *const u16;
    if p.is_null() {
        return None;
    }
    let mut len = 0usize;
    while len < 8192 && *p.add(len) != 0 {
        len += 1;
    }
    Some(String::from_utf16_lossy(std::slice::from_raw_parts(p, len)))
}

pub unsafe fn variant_int(v: &VARIANT) -> Option<i64> {
    match v.vt {
        2 => Some(v.data[0] as u16 as i16 as i64),
        3 => Some(v.data[0] as u32 as i32 as i64),
        20 | 21 => Some(v.data[0] as i64),
        _ => None,
    }
}

/// 通过 IDispatch 调用属性/方法（flags：2=PROPERTYGET，3=METHOD|PROPERTYGET）
pub unsafe fn disp_invoke(idisp: *mut c_void, name: &str, args: &[VARIANT], flags: u16) -> Option<VARIANT> {
    if idisp.is_null() {
        return None;
    }
    let getids: unsafe extern "system" fn(*mut c_void, *const GUID, *const *const u16, u32, u32, *mut i32) -> i32 = com_fn(idisp, 5);
    let wname = wide(name);
    let names: [*const u16; 1] = [wname.as_ptr()];
    let mut dispid: i32 = 0;
    if getids(idisp, &GUID_NULL, names.as_ptr(), 1, 0x0400, &mut dispid) < 0 {
        return None;
    }
    let invoke: unsafe extern "system" fn(*mut c_void, i32, *const GUID, u32, u16, *mut DISPPARAMS, *mut VARIANT, *mut c_void, *mut u32) -> i32 = com_fn(idisp, 6);
    let mut rev: Vec<VARIANT> = args.iter().rev().cloned().collect();
    let mut dp = DISPPARAMS {
        rgvarg: if rev.is_empty() { null_mut() } else { rev.as_mut_ptr() },
        rgdispid_named_args: null_mut(),
        c_args: rev.len() as u32,
        c_named_args: 0,
    };
    let mut res = variant_empty();
    let hr = invoke(idisp, dispid, &GUID_NULL, 0x0400, flags, &mut dp, &mut res, null_mut(), null_mut());
    if hr < 0 { None } else { Some(res) }
}

pub fn utf16le_lossy(bytes: &[u8]) -> String {
    let mut units: Vec<u16> = Vec::with_capacity(bytes.len() / 2);
    for ch in bytes.as_chunks::<2>().0 {
        units.push(u16::from_le_bytes([ch[0], ch[1]]));
    }
    String::from_utf16_lossy(&units)
}
