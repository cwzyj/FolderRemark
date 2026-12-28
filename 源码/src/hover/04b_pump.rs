
pub unsafe fn hover_pump() {
    let mut msg: MSG = std::mem::zeroed();
    while PeekMessageW(&mut msg, null_mut(), 0, 0, 1) != 0 {
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
}

