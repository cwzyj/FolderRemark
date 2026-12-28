thread_local! {
    /// 复用离屏双缓冲 DC/位图：避免每次 WM_PAINT 反复创建销毁 GDI 位图与 DC
    static HOVER_BACKBUF: std::cell::RefCell<(HDC, HGDIOBJ, i32, i32)> =
        const { std::cell::RefCell::new((null_mut(), null_mut(), 0, 0)) };
}

unsafe fn hover_card_context_menu(card: HWND, sp: *mut HoverCardState) {
    let menu = CreatePopupMenu();
    if menu.is_null() { return; }
    for (label, id) in [("编辑备注", 1usize), ("复制备注", 2), ("复制路径", 3), ("打开文件夹", 4)] {
        let w = wide(label);
        AppendMenuW(menu, 0, id, w.as_ptr());
    }
    AppendMenuW(menu, 0x0800, 0, null()); // MF_SEPARATOR
    let wdel = wide("删除备注");
    AppendMenuW(menu, 0, 5usize, wdel.as_ptr());
    let mut pt = POINT { x: 0, y: 0 };
    GetCursorPos(&mut pt);
    SetForegroundWindow(card);
    let cmd = TrackPopupMenu(menu, 0x0100 | 0x0002, pt.x, pt.y, 0, card, null());
    DestroyMenu(menu);
    PostMessageW(card, 0, 0, 0);
    if cmd == 0 { return; }
    let st = &mut *sp;
    match cmd {
        1 => hover_start_edit(card, sp, -1, -1),
        2 => {
            if copy_text_clipboard(card, &st.note_raw) {
                st.flash_ok_until = mono_ms() + 700;
                SetTimer(card, 2, 700, null());
                InvalidateRect(card, null(), 0);
            }
        }
        3 => {
            if copy_text_clipboard(card, &st.folder) {
                st.flash_ok_until = mono_ms() + 700;
                SetTimer(card, 2, 700, null());
                InvalidateRect(card, null(), 0);
            }
        }
        4 => { open_folder_in_explorer(&st.folder); }
        5 => {
            let f = st.folder.clone();
            if f.is_empty() { return; }
            match note_apply(&f, "", SRC_MANUAL, next_undo_batch()) {
                Ok(_) => {
                    st.dismissed_folder = Some(f);
                    st.flash_ok_until = 0;
                    hover_hide_card(card, sp);
                }
                Err(e) => {
                    let msgw = wide(&format!("删除备注失败：{}", e));
                    let titlew = wide("删除失败");
                    MessageBoxW(card, msgw.as_ptr(), titlew.as_ptr(), 0x10);
                }
            }
        }
        _ => {}
    }
}

