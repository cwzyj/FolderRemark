use core::ffi::c_void;
use crate::win32::{GUID, HANDLE, HBRUSH, HCURSOR, HDC, HICON, HINSTANCE, HKEY, HWND, VARIANT};

#[repr(C)]
pub struct SIZE { pub cx: i32, pub cy: i32 }

#[link(name = "gdi32", kind = "raw-dylib")]
extern "system" {
    pub fn GetTextExtentPoint32W(hdc: HDC, lp_string: *const u16, cb: i32, lp_size: *mut SIZE) -> i32;
    pub fn GetTextMetricsW(hdc: HDC, lptm: *mut c_void) -> i32;
}

#[link(name = "ole32", kind = "raw-dylib")]
extern "system" {
    pub fn CoCreateInstance(rclsid: *const GUID, outer: *mut c_void, clsctx: u32, riid: *const GUID, ppv: *mut *mut c_void) -> i32;
}

#[link(name = "oleaut32", kind = "raw-dylib")]
extern "system" {
    pub fn SysFreeString(bstr: *mut u16);
    pub fn VariantClear(pvarg: *mut VARIANT);
}

#[link(name = "kernel32", kind = "raw-dylib")]
extern "system" {
    pub fn OpenProcess(access: u32, inherit: i32, pid: u32) -> HANDLE;
}


#[repr(C)]
pub struct POINT { pub x: i32, pub y: i32 }

#[repr(C)]
#[derive(Clone, Copy, PartialEq)]
pub struct RECT { pub left: i32, pub top: i32, pub right: i32, pub bottom: i32 }

#[repr(C)]
pub struct MSG { pub hwnd: HWND, pub message: u32, pub wparam: usize, pub lparam: isize, pub time: u32, pub pt: POINT }

#[repr(C)]
pub struct PAINTSTRUCT {
    pub hdc: HDC, pub erase: i32, pub rc_paint: RECT, pub restore: i32, pub inc_update: i32, pub reserved: [u8; 32],
}

#[repr(C)]
pub struct WNDCLASSEXW {
    pub cb_size: u32, pub style: u32, pub wnd_proc: usize, pub cls_extra: i32, pub wnd_extra: i32,
    pub inst: HINSTANCE, pub icon: HICON, pub cursor: HCURSOR, pub background: HBRUSH,
    pub menu_name: *const u16, pub class_name: *const u16, pub icon_sm: HICON,
}

#[repr(C)]
pub struct TRACKMOUSEEVENT { pub cb_size: u32, pub flags: u32, pub hwnd: HWND, pub hover_time: u32 }

#[repr(C)]
#[allow(dead_code)]
pub struct SHELLEXECUTEINFOW {
    pub cb_size: u32, pub f_mask: u32, pub hwnd: HWND,
    pub lp_verb: *const u16, pub lp_file: *const u16, pub lp_parameters: *const u16, pub lp_directory: *const u16,
    pub n_show: i32, pub h_inst_app: HINSTANCE, pub lp_id_list: *mut c_void, pub lp_class: *const u16,
    pub hkey_class: HKEY, pub dw_hot_key: u32, pub h_icon_or_monitor: HANDLE, pub h_process: HANDLE,
}

#[cfg(target_pointer_width = "64")]
const _: () = assert!(std::mem::size_of::<SHELLEXECUTEINFOW>() == 112);

#[repr(C)]
pub struct OPENFILENAMEW {
    pub l_struct_size: u32,
    pub hwnd_owner: HWND,
    pub h_instance: HINSTANCE,
    pub lpstr_filter: *const u16,
    pub lpstr_custom_filter: *mut u16,
    pub n_max_cust_filter: u32,
    pub n_filter_index: u32,
    pub lpstr_file: *mut u16,
    pub n_max_file: u32,
    pub lpstr_file_title: *mut u16,
    pub n_max_file_title: u32,
    pub lpstr_initial_dir: *const u16,
    pub lpstr_title: *const u16,
    pub flags: u32,
    pub n_file_offset: u16,
    pub n_file_extension: u16,
    pub lpstr_def_ext: *const u16,
    pub l_cust_data: isize,
    pub lpfn_hook: *const c_void,
    pub lp_template_name: *const u16,
    pub pv_reserved: *mut c_void,
    pub dw_reserved: u32,
    pub flags_ex: u32,
}

#[repr(C)]
pub struct BROWSEINFOW {
    pub hwnd_owner: HWND,
    pub pidl_root: *const c_void,
    pub psz_display_name: *mut u16,
    pub lpsz_title: *const u16,
    pub ul_flags: u32,
    pub lpfn: *const c_void,
    pub l_param: isize,
    pub i_image: i32,
}

#[repr(C)]
pub struct NOTIFYICONDATAW {
    pub cb_size: u32,
    pub hwnd: HWND,
    pub u_id: u32,
    pub u_flags: u32,
    pub u_callback_message: u32,
    pub h_icon: HICON,
    pub sz_tip: [u16; 128],
    pub dw_state: u32,
    pub dw_state_mask: u32,
    pub sz_info: [u16; 256],
    pub u_version: u32,
    pub sz_info_title: [u16; 64],
    pub dw_info_flags: u32,
    pub guid_item: [u8; 16],
    pub h_balloon_icon: HICON,
}

const _: () = assert!(std::mem::size_of::<NOTIFYICONDATAW>() == 976);


