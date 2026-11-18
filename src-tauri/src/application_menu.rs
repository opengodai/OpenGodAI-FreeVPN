//! Native menu labels follow the same preference and catalog as the WebView.
use crate::preferences::tr;
use tauri::{
    AppHandle,
    menu::{Menu, MenuItem, PredefinedMenuItem as P, Submenu},
};
pub fn install(app: &AppHandle) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "app-show", tr("显示主窗口"), true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "app-quit", tr("断开并退出"), true, Some("CmdOrCtrl+Q"))?;
    let sep = P::separator(app)?;
    let app_menu = Submenu::with_items(
        app,
        "OpenGodAI FreeVPN",
        true,
        &[
            &show,
            &sep,
            &P::hide(app, Some(&tr("隐藏 OpenGodAI FreeVPN")))?,
            &P::hide_others(app, Some(&tr("隐藏其他应用")))?,
            &P::show_all(app, Some(&tr("显示全部应用")))?,
            &P::separator(app)?,
            &quit,
        ],
    )?;
    let edit = Submenu::with_items(
        app,
        tr("编辑"),
        true,
        &[
            &P::undo(app, Some(&tr("撤销")))?,
            &P::redo(app, Some(&tr("重做")))?,
            &P::separator(app)?,
            &P::cut(app, Some(&tr("剪切")))?,
            &P::copy(app, Some(&tr("复制")))?,
            &P::paste(app, Some(&tr("粘贴")))?,
            &P::select_all(app, Some(&tr("全选")))?,
        ],
    )?;
    let window = Submenu::with_items(
        app,
        tr("窗口"),
        true,
        &[
            &P::minimize(app, Some(&tr("最小化")))?,
            &P::maximize(app, Some(&tr("缩放窗口")))?,
            &P::fullscreen(app, Some(&tr("切换全屏")))?,
            &P::close_window(app, Some(&tr("关闭窗口")))?,
        ],
    )?;
    app.set_menu(Menu::with_items(app, &[&app_menu, &edit, &window])?)?;
    Ok(())
}
