//! The UI and video textures carry sRGB values. Let AppKit convert that space
//! to the current display profile, including when the window changes screens.
#[cfg(target_os = "macos")]
pub fn configure(creation: &eframe::CreationContext<'_>) -> Result<String, String> {
    use objc2::{
        msg_send,
        runtime::{AnyClass, AnyObject},
    };
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    let handle = creation.window_handle().map_err(|e| e.to_string())?;
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return Err("窗口不是 AppKit 类型".into());
    };
    // run_native invokes this on the AppKit main thread. Borrow the view only
    // for this call; the renderer/window retains ownership of native objects.
    unsafe {
        let view = handle.ns_view.as_ptr().cast::<AnyObject>();
        let window: *mut AnyObject = msg_send![view, window];
        if window.is_null() {
            return Err("窗口尚未创建，未设置显示颜色空间".into());
        }
        let class = AnyClass::get("NSColorSpace").ok_or("NSColorSpace 不可用")?;
        let space: *mut AnyObject = msg_send![class, sRGBColorSpace];
        if space.is_null() {
            return Err("系统 sRGB 颜色空间不可用".into());
        }
        let _: () = msg_send![window, setColorSpace: space];
        let actual: *mut AnyObject = msg_send![window, colorSpace];
        let equal: bool = msg_send![space, isEqual: actual];
        if !equal {
            return Err("窗口未接受 sRGB 颜色空间".into());
        }
    }
    Ok("sRGB（系统负责显示器颜色转换）".into())
}

#[cfg(not(target_os = "macos"))]
pub fn configure(_: &eframe::CreationContext<'_>) -> Result<String, String> {
    Ok("系统默认（输出 sRGB）".into())
}
