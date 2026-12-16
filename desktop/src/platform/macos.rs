use crate::error::{AviError, AviResult};
use crate::models::{
    BrowserTabInfo, DesktopWindowInfo, DisplayInfo, PermissionAuditStatus, ScreenInspection,
    ScreenTextRegion,
};
use crate::process::std_command;
use base64::{engine::general_purpose::STANDARD, Engine};
use block2::RcBlock;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{msg_send, AnyThread, MainThreadMarker};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationOptions, NSApplicationActivationPolicy, NSColor, NSEvent,
    NSPasteboard, NSPasteboardTypeString, NSRunningApplication, NSScreen, NSWindow,
    NSWindowCollectionBehavior, NSWorkspace,
};
use objc2_foundation::{
    NSArray, NSBundle, NSDictionary, NSError, NSLocale, NSPoint, NSRect, NSSize, NSString, NSURL,
};
use objc2_speech::{
    SFSpeechRecognitionResult, SFSpeechRecognizer, SFSpeechRecognizerAuthorizationStatus,
    SFSpeechURLRecognitionRequest,
};
use std::ffi::c_void;
use std::process::{Child, Stdio};
use std::sync::Mutex;
use tauri::{
    window::{Effect, EffectState, EffectsBuilder},
    AppHandle, WebviewWindow,
};

static SPEECH_CHILD: Mutex<Option<Child>> = Mutex::new(None);

#[repr(C)]
#[derive(Clone, Copy)]
struct CgPoint {
    x: f64,
    y: f64,
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGPreflightScreenCaptureAccess() -> bool;
    fn CGRequestScreenCaptureAccess() -> bool;
    fn CGWindowListCopyWindowInfo(option: u32, relative_to_window: u32) -> *const c_void;
    fn CGWarpMouseCursorPosition(new_cursor_position: CgPoint) -> i32;
    fn CGEventCreateMouseEvent(
        source: *const c_void,
        mouse_type: u32,
        mouse_cursor_position: CgPoint,
        mouse_button: u32,
    ) -> *mut c_void;
    fn CGEventCreateScrollWheelEvent(
        source: *const c_void,
        units: u32,
        wheel_count: u32,
        wheel1: i32,
    ) -> *mut c_void;
    fn CGEventCreateKeyboardEvent(
        source: *const c_void,
        virtual_key: u16,
        key_down: bool,
    ) -> *mut c_void;
    fn CGEventKeyboardSetUnicodeString(
        event: *mut c_void,
        string_length: usize,
        unicode_string: *const u16,
    );
    fn CGEventSetFlags(event: *mut c_void, flags: u64);
    fn CGEventSetIntegerValueField(event: *mut c_void, field: u32, value: i64);
    fn CGEventPost(tap: u32, event: *mut c_void);
}

#[link(name = "Vision", kind = "framework")]
extern "C" {}

const K_CG_EVENT_LEFT_MOUSE_DOWN: u32 = 1;
const K_CG_EVENT_LEFT_MOUSE_UP: u32 = 2;
const K_CG_EVENT_RIGHT_MOUSE_DOWN: u32 = 3;
const K_CG_EVENT_RIGHT_MOUSE_UP: u32 = 4;
const K_CG_EVENT_MOUSE_MOVED: u32 = 5;
const K_CG_MOUSE_BUTTON_LEFT: u32 = 0;
const K_CG_MOUSE_BUTTON_RIGHT: u32 = 1;
const K_CG_MOUSE_EVENT_CLICK_STATE: u32 = 1;
const K_CG_HID_EVENT_TAP: u32 = 0;
const K_CG_SCROLL_EVENT_UNIT_LINE: u32 = 1;

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrusted() -> bool;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFArrayGetCount(the_array: *const c_void) -> isize;
    fn CFArrayGetValueAtIndex(the_array: *const c_void, idx: isize) -> *const c_void;
    fn CFDictionaryGetValue(the_dict: *const c_void, key: *const c_void) -> *const c_void;
    fn CFStringCreateWithCString(
        alloc: *const c_void,
        c_str: *const i8,
        encoding: u32,
    ) -> *const c_void;
    fn CFStringGetCString(
        the_string: *const c_void,
        buffer: *mut i8,
        buffer_size: isize,
        encoding: u32,
    ) -> bool;
    fn CFNumberGetValue(number: *const c_void, the_type: isize, value_ptr: *mut c_void) -> bool;
    fn CFRelease(cf: *const c_void);
}

extern "C" {
    fn getppid() -> i32;
}

const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
const K_CF_NUMBER_SINT64_TYPE: isize = 4;
const K_CF_NUMBER_FLOAT64_TYPE: isize = 6;
const K_CG_WINDOW_LIST_OPTION_ON_SCREEN_ONLY: u32 = 1 << 0;
const K_CG_WINDOW_LIST_EXCLUDE_DESKTOP_ELEMENTS: u32 = 1 << 4;

fn primary_screen_height() -> f64 {
    let Some(mtm) = MainThreadMarker::new() else {
        return 900.0;
    };
    let screens = NSScreen::screens(mtm);
    if screens.is_empty() {
        return 900.0;
    }
    let primary = screens.objectAtIndex(0);
    primary.frame().size.height
}

pub fn get_cursor_position() -> Option<(f64, f64)> {
    let point = NSEvent::mouseLocation();
    let height = primary_screen_height();
    Some((point.x, height - point.y))
}

pub fn list_displays(_app: &AppHandle) -> Vec<DisplayInfo> {
    let Some(mtm) = MainThreadMarker::new() else {
        return Vec::new();
    };
    let screens = NSScreen::screens(mtm);
    if screens.is_empty() {
        return Vec::new();
    }
    let primary_height = screens.objectAtIndex(0).frame().size.height;
    let mut out = Vec::with_capacity(screens.len());

    for i in 0..screens.len() {
        let screen = screens.objectAtIndex(i);
        let frame = screen.frame();
        let vis = screen.visibleFrame();
        let insets = screen.safeAreaInsets();
        let scale = screen.backingScaleFactor();
        let name = screen.localizedName().to_string();

        let x = frame.origin.x;
        let y = primary_height - (frame.origin.y + frame.size.height);
        let width = frame.size.width;
        let height = frame.size.height;

        let vis_x_raw = vis.origin.x;
        let vis_y_raw = primary_height - (vis.origin.y + vis.size.height);
        let (safe_top, safe_right, safe_bottom, safe_left, corner_radius) =
            super::compute_display_safe_metrics(
                width,
                height,
                vis_x_raw - x,
                vis_y_raw - y,
                vis.size.width,
                vis.size.height,
                insets.top,
                insets.right,
                insets.bottom,
                insets.left,
            );

        out.push(DisplayInfo {
            id: format!("display-{i}"),
            name,
            x,
            y,
            width,
            height,
            visible_x: x + safe_left,
            visible_y: y + safe_top,
            visible_width: (width - safe_left - safe_right).max(1.0),
            visible_height: (height - safe_top - safe_bottom).max(1.0),
            safe_top,
            safe_right,
            safe_bottom,
            safe_left,
            corner_radius,
            scale_factor: scale,
            is_primary: i == 0,
        });
    }
    out
}

unsafe fn ns_window_ref(window: &WebviewWindow) -> Option<&NSWindow> {
    let ptr = window.ns_window().ok()?;
    if ptr.is_null() {
        return None;
    }
    Some(&*(ptr as *const NSWindow))
}

pub fn configure_orb_window(window: &WebviewWindow) {
    unsafe {
        if let Some(ns_win) = ns_window_ref(window) {
            ns_win.setIgnoresMouseEvents(true);
            ns_win.setLevel(1000);
            ns_win.setHasShadow(false);
            ns_win.setOpaque(false);
            let clear = NSColor::clearColor();
            ns_win.setBackgroundColor(Some(&clear));
            ns_win.setCollectionBehavior(
                NSWindowCollectionBehavior::CanJoinAllSpaces
                    | NSWindowCollectionBehavior::FullScreenAuxiliary
                    | NSWindowCollectionBehavior::Stationary
                    | NSWindowCollectionBehavior::IgnoresCycle,
            );
        }
    }
}

pub fn configure_canvas_window(window: &WebviewWindow, interactive: bool) {
    unsafe {
        if let Some(ns_win) = ns_window_ref(window) {
            ns_win.setIgnoresMouseEvents(!interactive);
            ns_win.setLevel(999);
            ns_win.setHasShadow(false);
            ns_win.setOpaque(false);
            let clear = NSColor::clearColor();
            ns_win.setBackgroundColor(Some(&clear));
            ns_win.setCollectionBehavior(
                NSWindowCollectionBehavior::CanJoinAllSpaces
                    | NSWindowCollectionBehavior::FullScreenAuxiliary
                    | NSWindowCollectionBehavior::Stationary
                    | NSWindowCollectionBehavior::IgnoresCycle,
            );
        }
    }
}

pub fn configure_surface_window(window: &WebviewWindow) {
    let _ = window.set_effects(
        EffectsBuilder::new()
            .effects([Effect::UnderWindowBackground])
            .state(EffectState::FollowsWindowActiveState)
            .build(),
    );
}

pub fn configure_command_window(window: &WebviewWindow) {
    configure_surface_window(window);
    unsafe {
        if let Some(ns_win) = ns_window_ref(window) {
            ns_win.setLevel(3);
            ns_win.setHasShadow(true);
            ns_win.setCollectionBehavior(
                NSWindowCollectionBehavior::MoveToActiveSpace
                    | NSWindowCollectionBehavior::FullScreenAuxiliary,
            );
        }
    }
}

pub fn set_window_click_through(window: &WebviewWindow, ignore: bool) {
    unsafe {
        if let Some(ns_win) = ns_window_ref(window) {
            ns_win.setIgnoresMouseEvents(ignore);
        }
    }
}

pub fn position_window_top_left(window: &WebviewWindow, x: f64, y: f64) {
    unsafe {
        if let Some(ns_win) = ns_window_ref(window) {
            let height = primary_screen_height();
            let frame = ns_win.frame();
            let ns_y = height - y - frame.size.height;
            ns_win.setFrameOrigin(NSPoint::new(x, ns_y));
        }
    }
}

pub fn set_window_frame_top_left(window: &WebviewWindow, x: f64, y: f64, width: f64, height: f64) {
    unsafe {
        if let Some(ns_win) = ns_window_ref(window) {
            let primary_h = primary_screen_height();
            let ns_y = primary_h - y - height;
            let rect = NSRect::new(NSPoint::new(x, ns_y), NSSize::new(width, height));
            ns_win.setFrame_display(rect, true);
        }
    }
}

unsafe fn cf_str(s: &std::ffi::CStr) -> *const c_void {
    CFStringCreateWithCString(std::ptr::null(), s.as_ptr(), K_CF_STRING_ENCODING_UTF8)
}

unsafe fn read_cf_string(dict: *const c_void, key: *const c_void) -> Option<String> {
    let val = CFDictionaryGetValue(dict, key);
    if val.is_null() {
        return None;
    }
    let mut buf = [0i8; 512];
    if CFStringGetCString(
        val,
        buf.as_mut_ptr(),
        buf.len() as isize,
        K_CF_STRING_ENCODING_UTF8,
    ) {
        let cstr = std::ffi::CStr::from_ptr(buf.as_ptr());
        return Some(cstr.to_string_lossy().into_owned());
    }
    None
}

unsafe fn read_cf_i64(dict: *const c_void, key: *const c_void) -> Option<i64> {
    let val = CFDictionaryGetValue(dict, key);
    if val.is_null() {
        return None;
    }
    let mut out: i64 = 0;
    if CFNumberGetValue(
        val,
        K_CF_NUMBER_SINT64_TYPE,
        (&mut out as *mut i64).cast::<c_void>(),
    ) {
        Some(out)
    } else {
        None
    }
}

unsafe fn read_cf_f64(dict: *const c_void, key: *const c_void) -> Option<f64> {
    let val = CFDictionaryGetValue(dict, key);
    if val.is_null() {
        return None;
    }
    let mut out: f64 = 0.0;
    if CFNumberGetValue(
        val,
        K_CF_NUMBER_FLOAT64_TYPE,
        (&mut out as *mut f64).cast::<c_void>(),
    ) {
        Some(out)
    } else {
        None
    }
}

pub fn list_windows() -> Vec<DesktopWindowInfo> {
    unsafe {
        let array = CGWindowListCopyWindowInfo(
            K_CG_WINDOW_LIST_OPTION_ON_SCREEN_ONLY | K_CG_WINDOW_LIST_EXCLUDE_DESKTOP_ELEMENTS,
            0,
        );
        if array.is_null() {
            return Vec::new();
        }

        let k_owner = cf_str(c"kCGWindowOwnerName");
        let k_name = cf_str(c"kCGWindowName");
        let k_number = cf_str(c"kCGWindowNumber");
        let k_layer = cf_str(c"kCGWindowLayer");
        let k_bounds = cf_str(c"kCGWindowBounds");
        let k_x = cf_str(c"X");
        let k_y = cf_str(c"Y");
        let k_w = cf_str(c"Width");
        let k_h = cf_str(c"Height");

        let count = CFArrayGetCount(array);
        let mut out = Vec::new();

        for idx in 0..count {
            let dict = CFArrayGetValueAtIndex(array, idx);
            if dict.is_null() {
                continue;
            }
            let layer = read_cf_i64(dict, k_layer).unwrap_or(0);
            if layer != 0 {
                continue;
            }
            let owner_name = read_cf_string(dict, k_owner).unwrap_or_default();
            if owner_name == "avi." || owner_name == "Window Server" || owner_name.is_empty() {
                continue;
            }
            let bounds = CFDictionaryGetValue(dict, k_bounds);
            if bounds.is_null() {
                continue;
            }
            let x = read_cf_f64(bounds, k_x).unwrap_or(0.0);
            let y = read_cf_f64(bounds, k_y).unwrap_or(0.0);
            let width = read_cf_f64(bounds, k_w).unwrap_or(0.0);
            let height = read_cf_f64(bounds, k_h).unwrap_or(0.0);
            if width < 60.0 || height < 60.0 {
                continue;
            }
            let window_id = read_cf_i64(dict, k_number).unwrap_or(0) as u32;
            let title = read_cf_string(dict, k_name).unwrap_or_default();
            out.push(DesktopWindowInfo {
                window_id,
                owner_name,
                title,
                x,
                y,
                width,
                height,
                layer,
            });
        }

        for k in [
            k_owner, k_name, k_number, k_layer, k_bounds, k_x, k_y, k_w, k_h,
        ] {
            if !k.is_null() {
                CFRelease(k);
            }
        }
        CFRelease(array);
        out
    }
}

pub fn check_permissions() -> PermissionAuditStatus {
    let screen_recording = unsafe { CGPreflightScreenCaptureAccess() };
    let accessibility = unsafe { AXIsProcessTrusted() };
    PermissionAuditStatus {
        screen_recording,
        accessibility,
        microphone: true,
        keychain_available: crate::secrets::SecretStore::is_available(),
        platform: "macos".to_string(),
    }
}

pub fn request_permission(kind: &str) -> AviResult<bool> {
    match kind {
        "screen_recording" => {
            let granted = unsafe { CGRequestScreenCaptureAccess() };
            if !granted {
                let _ = std_command("open")
                    .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture")
                    .spawn();
            }
            Ok(granted)
        }
        "accessibility" => {
            let trusted = unsafe { AXIsProcessTrusted() };
            if !trusted {
                let _ = std_command("open")
                    .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
                    .spawn();
            }
            Ok(trusted)
        }
        "microphone" => {
            let _ = std_command("open")
                .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone")
                .spawn();
            Ok(true)
        }
        _ => Ok(false),
    }
}

pub fn open_privacy_pane(kind: &str) -> AviResult<()> {
    let target = match kind {
        "screen_recording" => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture"
        }
        "accessibility" => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
        }
        "microphone" => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone"
        }
        _ => "x-apple.systempreferences:com.apple.preference.security?Privacy",
    };
    std_command("open").arg(target).spawn()?;
    Ok(())
}

pub fn read_clipboard_text() -> AviResult<String> {
    let pasteboard = NSPasteboard::generalPasteboard();
    let ns_type = unsafe { NSPasteboardTypeString };
    if let Some(content) = pasteboard.stringForType(ns_type) {
        return Ok(content.to_string());
    }
    Ok(String::new())
}

pub fn write_clipboard_text(text: &str) -> AviResult<()> {
    let mut child = std_command("pbcopy")
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| AviError::Message(format!("pbcopy failed: {e}")))?;
    if let Some(mut stdin) = child.stdin.take() {
        use std::io::Write;
        stdin.write_all(text.as_bytes())?;
    }
    let _ = child.wait()?;
    Ok(())
}

pub fn capture_screen_png(display: Option<&DisplayInfo>) -> AviResult<String> {
    let has_access = unsafe { CGPreflightScreenCaptureAccess() };
    if !has_access {
        let _ = unsafe { CGRequestScreenCaptureAccess() };
        return Err(AviError::PermissionDenied(
            "Screen Recording permission is required. Grant access in System Settings > Privacy & Security > Screen Recording.".to_string(),
        ));
    }

    let tmp_path = std::env::temp_dir().join(format!("avi-capture-{}.png", uuid::Uuid::new_v4()));
    let mut cmd = std_command("screencapture");
    cmd.arg("-x").arg("-t").arg("png");
    if let Some(d) = display {
        cmd.arg(format!(
            "-R{},{},{},{}",
            d.x as i32, d.y as i32, d.width as i32, d.height as i32
        ));
    }
    cmd.arg(&tmp_path);
    let status = cmd.status()?;
    if !status.success() || !tmp_path.exists() {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(AviError::Message("Screen capture failed".to_string()));
    }
    let bytes = std::fs::read(&tmp_path)?;
    let _ = std::fs::remove_file(&tmp_path);
    Ok(STANDARD.encode(bytes))
}

pub fn speak_text(text: &str, rate: f64, voice: Option<&str>) -> AviResult<()> {
    stop_speaking();
    let natural = crate::voice::naturalize_for_speech(text);
    if natural.is_empty() {
        return Ok(());
    }
    let wpm = (162.0 * rate.clamp(0.5, 2.0)).round() as u32;
    let mut cmd = std_command("say");
    cmd.arg("-r").arg(wpm.to_string());
    if let Some(v) = voice.map(str::trim).filter(|s| !s.is_empty()) {
        cmd.arg("-v").arg(v);
    }
    cmd.arg(&natural)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let child = cmd.spawn()?;
    if let Ok(mut guard) = SPEECH_CHILD.lock() {
        *guard = Some(child);
    }
    Ok(())
}

pub fn stop_speaking() {
    if let Ok(mut guard) = SPEECH_CHILD.lock() {
        if let Some(mut child) = guard.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

pub fn is_speaking() -> bool {
    if let Ok(mut guard) = SPEECH_CHILD.lock() {
        if let Some(child) = guard.as_mut() {
            if matches!(child.try_wait(), Ok(None)) {
                return true;
            }
            *guard = None;
        }
    }
    false
}

#[allow(deprecated)]
pub fn list_voices(preferred_locale: &str) -> Vec<String> {
    use objc2_app_kit::{
        NSSpeechSynthesizer, NSVoiceIdentifier, NSVoiceLocaleIdentifier, NSVoiceName,
    };
    let available = NSSpeechSynthesizer::availableVoices();
    let mut entries: Vec<(String, String, u8)> = Vec::new();
    for voice_id in available {
        let attrs = NSSpeechSynthesizer::attributesForVoice(&voice_id);
        let id_str = unsafe {
            attrs
                .objectForKey(NSVoiceIdentifier)
                .and_then(|v| v.downcast_ref::<NSString>().map(|s| s.to_string()))
        }
        .unwrap_or_default();

        if id_str.starts_with("com.apple.speech.synthesis.")
            || id_str.starts_with("com.apple.eloquence.")
        {
            continue;
        }

        let Some(name_str) = (unsafe {
            attrs
                .objectForKey(NSVoiceName)
                .and_then(|v| v.downcast_ref::<NSString>().map(|s| s.to_string()))
        }) else {
            continue;
        };

        let locale_str = unsafe {
            attrs
                .objectForKey(NSVoiceLocaleIdentifier)
                .and_then(|v| v.downcast_ref::<NSString>().map(|s| s.to_string()))
        }
        .unwrap_or_default();

        let quality_tier = if id_str.contains(".premium")
            || id_str.contains(".enhanced")
            || id_str.starts_with("com.apple.ttsbundle.")
            || (!id_str.contains(".compact.") && !id_str.contains(".super-compact."))
        {
            0
        } else if id_str.contains(".compact.") {
            1
        } else {
            2
        };

        entries.push((name_str, locale_str, quality_tier));
    }

    super::filter_and_sort_voices(entries, preferred_locale)
}

pub fn set_dock_visibility(_app: &AppHandle, show: bool) {
    if let Some(mtm) = MainThreadMarker::new() {
        let ns_app = NSApplication::sharedApplication(mtm);
        let policy = if show {
            NSApplicationActivationPolicy::Regular
        } else {
            NSApplicationActivationPolicy::Accessory
        };
        ns_app.setActivationPolicy(policy);
    }
}

pub fn set_launch_at_login(enabled: bool) -> AviResult<()> {
    let Some(home) = dirs::home_dir() else {
        return Ok(());
    };
    let plist_path = home
        .join("Library")
        .join("LaunchAgents")
        .join("com.jackablett.avi.plist");

    if !enabled {
        if plist_path.exists() {
            std::fs::remove_file(&plist_path)?;
        }
        return Ok(());
    }

    let exe = std::env::current_exe()?;
    if let Some(parent) = plist_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let plist = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n\
<dict>\n\
\t<key>Label</key>\n\
\t<string>com.jackablett.avi</string>\n\
\t<key>ProgramArguments</key>\n\
\t<array>\n\
\t\t<string>{}</string>\n\
\t</array>\n\
\t<key>RunAtLoad</key>\n\
\t<true/>\n\
</dict>\n\
</plist>\n",
        exe.to_string_lossy()
    );
    std::fs::write(&plist_path, plist)?;
    Ok(())
}

fn can_safely_invoke_speech_framework() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    if !exe.to_string_lossy().contains(".app/Contents/MacOS/") {
        return false;
    }
    if unsafe { getppid() } != 1 {
        return false;
    }
    let bundle = NSBundle::mainBundle();
    let key = NSString::from_str("NSSpeechRecognitionUsageDescription");
    bundle.objectForInfoDictionaryKey(&key).is_some()
}

pub fn transcribe_wav_native(wav_path: &std::path::Path, language: &str) -> AviResult<String> {
    if !can_safely_invoke_speech_framework() {
        return Err(AviError::NotFound(
            "Native Speech framework skipped outside standalone .app launch; falling back to dynamic provider transcription".to_string(),
        ));
    }

    objc2::rc::autoreleasepool(|_| unsafe {
        let mut auth = SFSpeechRecognizer::authorizationStatus();
        if auth == SFSpeechRecognizerAuthorizationStatus::NotDetermined {
            let (tx, rx) = std::sync::mpsc::channel();
            let block = RcBlock::new(move |status: SFSpeechRecognizerAuthorizationStatus| {
                let _ = tx.send(status);
            });
            SFSpeechRecognizer::requestAuthorization(&block);
            auth = rx
                .recv_timeout(std::time::Duration::from_secs(20))
                .unwrap_or(SFSpeechRecognizerAuthorizationStatus::Denied);
        }

        if auth != SFSpeechRecognizerAuthorizationStatus::Authorized {
            return Err(AviError::PermissionDenied(
                "Speech Recognition permission is not granted on macOS. Enable it in System Settings > Privacy & Security > Speech Recognition.".to_string(),
            ));
        }

        let locale_id = NSString::from_str(language);
        let locale = NSLocale::initWithLocaleIdentifier(NSLocale::alloc(), &locale_id);
        let recognizer = SFSpeechRecognizer::initWithLocale(SFSpeechRecognizer::alloc(), &locale)
            .or_else(|| SFSpeechRecognizer::init(SFSpeechRecognizer::alloc()))
            .ok_or_else(|| {
                AviError::Provider("Unable to initialize macOS SFSpeechRecognizer".to_string())
            })?;

        if !recognizer.isAvailable() {
            return Err(AviError::Provider(
                "macOS Speech Recognition is currently unavailable".to_string(),
            ));
        }

        let path_str = NSString::from_str(&wav_path.to_string_lossy());
        let url = NSURL::fileURLWithPath(&path_str);
        let req = SFSpeechURLRecognitionRequest::initWithURL(
            SFSpeechURLRecognitionRequest::alloc(),
            &url,
        );
        req.setShouldReportPartialResults(false);

        let (tx, rx) = std::sync::mpsc::channel::<Result<String, String>>();
        let tx_cell = std::sync::Mutex::new(Some(tx));
        let handler = RcBlock::new(
            move |result: *mut SFSpeechRecognitionResult, err: *mut NSError| {
                if !err.is_null() {
                    let msg = (&*err).localizedDescription().to_string();
                    if let Ok(mut guard) = tx_cell.lock() {
                        if let Some(sender) = guard.take() {
                            let _ = sender.send(Err(msg));
                        }
                    }
                    return;
                }
                if !result.is_null() {
                    let res_ref = &*result;
                    if res_ref.isFinal() {
                        let text = res_ref.bestTranscription().formattedString().to_string();
                        if let Ok(mut guard) = tx_cell.lock() {
                            if let Some(sender) = guard.take() {
                                let _ = sender.send(Ok(text));
                            }
                        }
                    }
                }
            },
        );

        let task = recognizer.recognitionTaskWithRequest_resultHandler(&req, &handler);
        let outcome = match rx.recv_timeout(std::time::Duration::from_secs(20)) {
            Ok(Ok(text)) => Ok(text),
            Ok(Err(msg)) => Err(AviError::Provider(format!(
                "Speech recognition failed: {msg}"
            ))),
            Err(_) => {
                task.cancel();
                Err(AviError::Provider(
                    "Speech recognition timed out".to_string(),
                ))
            }
        };
        drop(task);
        outcome
    })
}

pub fn move_mouse(x: f64, y: f64) -> AviResult<()> {
    unsafe {
        let pt = CgPoint { x, y };
        CGWarpMouseCursorPosition(pt);
        let ev = CGEventCreateMouseEvent(
            std::ptr::null(),
            K_CG_EVENT_MOUSE_MOVED,
            pt,
            K_CG_MOUSE_BUTTON_LEFT,
        );
        if !ev.is_null() {
            CGEventPost(K_CG_HID_EVENT_TAP, ev);
            CFRelease(ev.cast::<c_void>());
        }
    }
    Ok(())
}

pub fn mouse_click(x: f64, y: f64, button: &str, clicks: u32) -> AviResult<bool> {
    let trusted = unsafe { AXIsProcessTrusted() };
    let is_right = button.eq_ignore_ascii_case("right");
    let (down_type, up_type, btn) = if is_right {
        (
            K_CG_EVENT_RIGHT_MOUSE_DOWN,
            K_CG_EVENT_RIGHT_MOUSE_UP,
            K_CG_MOUSE_BUTTON_RIGHT,
        )
    } else {
        (
            K_CG_EVENT_LEFT_MOUSE_DOWN,
            K_CG_EVENT_LEFT_MOUSE_UP,
            K_CG_MOUSE_BUTTON_LEFT,
        )
    };
    let pt = CgPoint { x, y };
    unsafe {
        CGWarpMouseCursorPosition(pt);
        for click_state in 1..=i64::from(clicks.clamp(1, 3)) {
            let down = CGEventCreateMouseEvent(std::ptr::null(), down_type, pt, btn);
            if !down.is_null() {
                CGEventSetIntegerValueField(down, K_CG_MOUSE_EVENT_CLICK_STATE, click_state);
                CGEventPost(K_CG_HID_EVENT_TAP, down);
                CFRelease(down.cast::<c_void>());
            }
            let up = CGEventCreateMouseEvent(std::ptr::null(), up_type, pt, btn);
            if !up.is_null() {
                CGEventSetIntegerValueField(up, K_CG_MOUSE_EVENT_CLICK_STATE, click_state);
                CGEventPost(K_CG_HID_EVENT_TAP, up);
                CFRelease(up.cast::<c_void>());
            }
        }
    }
    Ok(trusted)
}

pub fn scroll_mouse(x: Option<f64>, y: Option<f64>, delta_y: i32) -> AviResult<bool> {
    if let (Some(px), Some(py)) = (x, y) {
        move_mouse(px, py)?;
    }
    let trusted = unsafe { AXIsProcessTrusted() };
    unsafe {
        let ev = CGEventCreateScrollWheelEvent(
            std::ptr::null(),
            K_CG_SCROLL_EVENT_UNIT_LINE,
            1,
            delta_y,
        );
        if !ev.is_null() {
            CGEventPost(K_CG_HID_EVENT_TAP, ev);
            CFRelease(ev.cast::<c_void>());
        }
    }
    Ok(trusted)
}

pub fn type_keyboard_text(text: &str) -> AviResult<bool> {
    let trusted = unsafe { AXIsProcessTrusted() };
    let units: Vec<u16> = text.encode_utf16().collect();
    unsafe {
        for chunk in units.chunks(16) {
            let down = CGEventCreateKeyboardEvent(std::ptr::null(), 0, true);
            if !down.is_null() {
                CGEventKeyboardSetUnicodeString(down, chunk.len(), chunk.as_ptr());
                CGEventPost(K_CG_HID_EVENT_TAP, down);
                CFRelease(down.cast::<c_void>());
            }
            let up = CGEventCreateKeyboardEvent(std::ptr::null(), 0, false);
            if !up.is_null() {
                CGEventKeyboardSetUnicodeString(up, chunk.len(), chunk.as_ptr());
                CGEventPost(K_CG_HID_EVENT_TAP, up);
                CFRelease(up.cast::<c_void>());
            }
        }
    }
    Ok(trusted)
}

pub fn detect_system_locale() -> Option<String> {
    let preferred = NSLocale::preferredLanguages();
    if let Some(first) = preferred.firstObject() {
        let tag = first.to_string().trim().to_string();
        if !tag.is_empty() {
            return Some(tag);
        }
    }
    let current = NSLocale::currentLocale();
    let tag = current.localeIdentifier().to_string().replace('_', "-");
    (!tag.trim().is_empty()).then_some(tag)
}

fn macos_keycode(key: &str) -> Option<u16> {
    match key.trim().to_ascii_lowercase().as_str() {
        "a" => Some(0),
        "s" => Some(1),
        "d" => Some(2),
        "f" => Some(3),
        "h" => Some(4),
        "g" => Some(5),
        "z" => Some(6),
        "x" => Some(7),
        "c" => Some(8),
        "v" => Some(9),
        "b" => Some(11),
        "q" => Some(12),
        "w" => Some(13),
        "e" => Some(14),
        "r" => Some(15),
        "y" => Some(16),
        "t" => Some(17),
        "1" => Some(18),
        "2" => Some(19),
        "3" => Some(20),
        "4" => Some(21),
        "6" => Some(22),
        "5" => Some(23),
        "=" => Some(24),
        "9" => Some(25),
        "7" => Some(26),
        "-" => Some(27),
        "8" => Some(28),
        "0" => Some(29),
        "]" => Some(30),
        "o" => Some(31),
        "u" => Some(32),
        "[" => Some(33),
        "i" => Some(34),
        "p" => Some(35),
        "enter" | "return" => Some(36),
        "l" => Some(37),
        "j" => Some(38),
        "k" => Some(40),
        "n" => Some(45),
        "m" => Some(46),
        "." => Some(47),
        "tab" => Some(48),
        "space" => Some(49),
        "backspace" => Some(51),
        "escape" | "esc" => Some(53),
        "/" => Some(44),
        "delete" | "forwarddelete" => Some(117),
        "home" => Some(115),
        "pageup" => Some(116),
        "end" => Some(119),
        "pagedown" => Some(121),
        "left" | "arrowleft" => Some(123),
        "right" | "arrowright" => Some(124),
        "down" | "arrowdown" => Some(125),
        "up" | "arrowup" => Some(126),
        "f1" => Some(122),
        "f2" => Some(120),
        "f3" => Some(99),
        "f4" => Some(118),
        "f5" => Some(96),
        "f6" => Some(97),
        "f7" => Some(98),
        "f8" => Some(100),
        "f9" => Some(101),
        "f10" => Some(109),
        "f11" => Some(103),
        "f12" => Some(111),
        _ => None,
    }
}

pub fn press_shortcut(key: &str, modifiers: &[String]) -> AviResult<bool> {
    let keycode = macos_keycode(key)
        .ok_or_else(|| AviError::Message(format!("Unsupported shortcut key: {key}")))?;
    let mut flags: u64 = 0;
    for m in modifiers {
        match m.trim().to_ascii_lowercase().as_str() {
            "primary" | "cmd" | "command" | "meta" | "super" => flags |= 0x0010_0000,
            "shift" => flags |= 0x0002_0000,
            "ctrl" | "control" => flags |= 0x0004_0000,
            "alt" | "option" => flags |= 0x0008_0000,
            _ => {}
        }
    }
    let trusted = unsafe { AXIsProcessTrusted() };
    unsafe {
        let down = CGEventCreateKeyboardEvent(std::ptr::null(), keycode, true);
        if !down.is_null() {
            CGEventSetFlags(down, flags);
            CGEventPost(K_CG_HID_EVENT_TAP, down);
            CFRelease(down.cast::<c_void>());
        }
        let up = CGEventCreateKeyboardEvent(std::ptr::null(), keycode, false);
        if !up.is_null() {
            CGEventSetFlags(up, flags);
            CGEventPost(K_CG_HID_EVENT_TAP, up);
            CFRelease(up.cast::<c_void>());
        }
    }
    Ok(trusted)
}

pub fn open_url(url: &str, app_hint: Option<&str>) -> AviResult<()> {
    let mut cmd = std_command("/usr/bin/open");
    if let Some(hint) = app_hint.map(str::trim).filter(|s| !s.is_empty()) {
        cmd.arg("-a").arg(hint);
    }
    cmd.arg(url);
    let status = cmd.status()?;
    if !status.success() {
        return Err(AviError::Message(format!("Unable to open URL: {url}")));
    }
    Ok(())
}

fn running_app_names() -> Vec<(String, Retained<NSRunningApplication>)> {
    let workspace = NSWorkspace::sharedWorkspace();
    let apps = workspace.runningApplications();
    let mut out = Vec::with_capacity(apps.len());
    for i in 0..apps.len() {
        let app = apps.objectAtIndex(i);
        let name = app
            .localizedName()
            .map(|n| n.to_string())
            .unwrap_or_default();
        if !name.is_empty() {
            out.push((name, app));
        }
    }
    out
}

pub fn focus_app(app_query: &str) -> AviResult<Option<DesktopWindowInfo>> {
    let q = app_query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return Err(AviError::Message("Missing appQuery".to_string()));
    }
    let mut activated = false;
    for (name, app) in running_app_names() {
        let bundle = app
            .bundleIdentifier()
            .map(|b| b.to_string().to_ascii_lowercase())
            .unwrap_or_default();
        if name.to_ascii_lowercase().contains(&q) || bundle.contains(&q) {
            activated = app.activateWithOptions(NSApplicationActivationOptions::ActivateAllWindows);
            if activated {
                break;
            }
        }
    }
    if !activated {
        let _ = std_command("/usr/bin/open")
            .arg("-a")
            .arg(app_query)
            .status();
    }
    std::thread::sleep(std::time::Duration::from_millis(120));
    let matched = list_windows().into_iter().find(|w| {
        w.owner_name.to_ascii_lowercase().contains(&q) || w.title.to_ascii_lowercase().contains(&q)
    });
    Ok(matched)
}

fn running_chromium_browsers() -> Vec<String> {
    const CANDIDATES: &[&str] = &[
        "Google Chrome",
        "Arc",
        "Brave Browser",
        "Microsoft Edge",
        "Chromium",
    ];
    let running: Vec<String> = running_app_names().into_iter().map(|(n, _)| n).collect();
    CANDIDATES
        .iter()
        .filter(|name| running.iter().any(|r| r == *name))
        .map(|s| (*s).to_string())
        .collect()
}

fn running_safari() -> bool {
    running_app_names().into_iter().any(|(n, _)| n == "Safari")
}

fn run_jxa_with_env(script: &str, envs: &[(&str, &str)]) -> Option<String> {
    let mut cmd = std_command("/usr/bin/osascript");
    cmd.args(["-l", "JavaScript", "-e", script]);
    for (k, v) in envs {
        cmd.env(k, v);
    }
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

pub fn list_browser_tabs() -> Vec<BrowserTabInfo> {
    let mut tabs = Vec::new();
    let chromium_script = r#"
        ObjC.import("Foundation");
        const appName = ObjC.unwrap($.NSProcessInfo.processInfo.environment.objectForKey("AVI_BROWSER_APP"));
        const app = Application(appName);
        const list = [];
        try {
          const wins = app.windows();
          for (let wi = 0; wi < wins.length; wi++) {
            const w = wins[wi];
            const activeIdx = w.activeTabIndex();
            const wTabs = w.tabs();
            for (let ti = 0; ti < wTabs.length; ti++) {
              const t = wTabs[ti];
              list.push({
                appName: appName,
                windowIndex: wi + 1,
                tabIndex: ti + 1,
                title: String(t.title() || ""),
                url: String(t.url() || ""),
                active: (ti + 1) === activeIdx && wi === 0
              });
            }
          }
        } catch (e) {}
        JSON.stringify(list);
    "#;
    for browser in running_chromium_browsers() {
        if let Some(raw) = run_jxa_with_env(chromium_script, &[("AVI_BROWSER_APP", &browser)]) {
            if let Ok(mut parsed) = serde_json::from_str::<Vec<BrowserTabInfo>>(&raw) {
                tabs.append(&mut parsed);
            }
        }
    }
    if running_safari() {
        let safari_script = r#"
            const app = Application("Safari");
            const list = [];
            try {
              const wins = app.windows();
              for (let wi = 0; wi < wins.length; wi++) {
                const w = wins[wi];
                const cur = w.currentTab();
                const curIdx = cur ? cur.index() : 1;
                const wTabs = w.tabs();
                for (let ti = 0; ti < wTabs.length; ti++) {
                  const t = wTabs[ti];
                  list.push({
                    appName: "Safari",
                    windowIndex: wi + 1,
                    tabIndex: ti + 1,
                    title: String(t.name() || ""),
                    url: String(t.url() || ""),
                    active: (ti + 1) === curIdx && wi === 0
                  });
                }
              }
            } catch (e) {}
            JSON.stringify(list);
        "#;
        if let Some(raw) = run_jxa_with_env(safari_script, &[]) {
            if let Ok(mut parsed) = serde_json::from_str::<Vec<BrowserTabInfo>>(&raw) {
                tabs.append(&mut parsed);
            }
        }
    }
    tabs
}

pub fn activate_browser_tab(
    query: Option<&str>,
    direction: Option<&str>,
    index: Option<u32>,
    app_query: Option<&str>,
) -> AviResult<Option<BrowserTabInfo>> {
    if let Some(q_raw) = query.map(str::trim).filter(|s| !s.is_empty()) {
        let q = q_raw.to_ascii_lowercase();
        let all_tabs = list_browser_tabs();
        let found = all_tabs.into_iter().find(|t| {
            let app_ok = app_query
                .map(|aq| {
                    t.app_name
                        .to_ascii_lowercase()
                        .contains(&aq.to_ascii_lowercase())
                })
                .unwrap_or(true);
            app_ok
                && (t.title.to_ascii_lowercase().contains(&q)
                    || t.url.to_ascii_lowercase().contains(&q))
        });
        if let Some(mut tab) = found {
            let script = if tab.app_name == "Safari" {
                r#"
                    ObjC.import("Foundation");
                    const wi = parseInt(ObjC.unwrap($.NSProcessInfo.processInfo.environment.objectForKey("AVI_WIN_IDX")), 10) - 1;
                    const ti = parseInt(ObjC.unwrap($.NSProcessInfo.processInfo.environment.objectForKey("AVI_TAB_IDX")), 10) - 1;
                    const s = Application("Safari");
                    s.activate();
                    const w = s.windows()[wi];
                    w.currentTab = w.tabs()[ti];
                    w.index = 1;
                "#
            } else {
                r#"
                    ObjC.import("Foundation");
                    const appName = ObjC.unwrap($.NSProcessInfo.processInfo.environment.objectForKey("AVI_BROWSER_APP"));
                    const wi = parseInt(ObjC.unwrap($.NSProcessInfo.processInfo.environment.objectForKey("AVI_WIN_IDX")), 10) - 1;
                    const ti = parseInt(ObjC.unwrap($.NSProcessInfo.processInfo.environment.objectForKey("AVI_TAB_IDX")), 10);
                    const b = Application(appName);
                    b.activate();
                    const w = b.windows()[wi];
                    w.activeTabIndex = ti;
                    w.index = 1;
                "#
            };
            let _ = run_jxa_with_env(
                script,
                &[
                    ("AVI_BROWSER_APP", &tab.app_name),
                    ("AVI_WIN_IDX", &tab.window_index.to_string()),
                    ("AVI_TAB_IDX", &tab.tab_index.to_string()),
                ],
            );
            tab.active = true;
            return Ok(Some(tab));
        }
    }

    if let Some(aq) = app_query.map(str::trim).filter(|s| !s.is_empty()) {
        let _ = focus_app(aq);
    }
    if let Some(idx) = index {
        if (1..=9).contains(&idx) {
            press_shortcut(&idx.to_string(), &["primary".to_string()])?;
        }
    } else if let Some(dir) = direction {
        if dir.eq_ignore_ascii_case("prev") || dir.eq_ignore_ascii_case("previous") {
            press_shortcut("tab", &["ctrl".to_string(), "shift".to_string()])?;
        } else {
            press_shortcut("tab", &["ctrl".to_string()])?;
        }
    }
    std::thread::sleep(std::time::Duration::from_millis(90));
    Ok(list_browser_tabs().into_iter().find(|t| t.active))
}

fn ocr_image_file(
    png_path: &std::path::Path,
    region_x: f64,
    region_y: f64,
    region_w: f64,
    region_h: f64,
) -> Vec<ScreenTextRegion> {
    let Some(req_cls) = AnyClass::get(c"VNRecognizeTextRequest") else {
        return Vec::new();
    };
    let Some(handler_cls) = AnyClass::get(c"VNImageRequestHandler") else {
        return Vec::new();
    };
    unsafe {
        let req: Retained<AnyObject> = msg_send![req_cls, new];
        let _: () = msg_send![&*req, setRecognitionLevel: 0isize];
        let _: () = msg_send![&*req, setUsesLanguageCorrection: true];

        let path_str = NSString::from_str(&png_path.to_string_lossy());
        let url = NSURL::fileURLWithPath(&path_str);
        let empty_dict: Retained<NSDictionary<NSString, AnyObject>> = NSDictionary::new();
        let alloc_h: Allocated<AnyObject> = msg_send![handler_cls, alloc];
        let handler: Retained<AnyObject> =
            msg_send![alloc_h, initWithURL: &*url, options: &*empty_dict];

        let req_arr: Retained<NSArray<AnyObject>> =
            NSArray::from_retained_slice(std::slice::from_ref(&req));
        let mut err: *mut NSError = std::ptr::null_mut();
        let ok: bool = msg_send![&*handler, performRequests: &*req_arr, error: &mut err];
        if !ok {
            return Vec::new();
        }
        let results: Option<Retained<NSArray<AnyObject>>> = msg_send![&*req, results];
        let Some(observations) = results else {
            return Vec::new();
        };

        let mut out = Vec::with_capacity(observations.len());
        for i in 0..observations.len() {
            let obs = observations.objectAtIndex(i);
            let cands: Option<Retained<NSArray<AnyObject>>> =
                msg_send![&obs, topCandidates: 1usize];
            let Some(cand) = cands.and_then(|arr| arr.firstObject()) else {
                continue;
            };
            let text_obj: Option<Retained<NSString>> = msg_send![&*cand, string];
            let text = text_obj
                .map(|s| s.to_string().trim().to_string())
                .unwrap_or_default();
            if text.is_empty() {
                continue;
            }
            let bbox: NSRect = msg_send![&obs, boundingBox];
            out.push(ScreenTextRegion {
                text,
                x: (region_x + bbox.origin.x * region_w).round(),
                y: (region_y + (1.0 - bbox.origin.y - bbox.size.height) * region_h).round(),
                width: (bbox.size.width * region_w).round(),
                height: (bbox.size.height * region_h).round(),
            });
        }
        out.sort_by(|a, b| {
            a.y.partial_cmp(&b.y)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal))
        });
        out
    }
}

pub fn inspect_screen(
    app: &AppHandle,
    window_query: Option<&str>,
    include_image: bool,
) -> AviResult<ScreenInspection> {
    let has_access = unsafe { CGPreflightScreenCaptureAccess() };
    if !has_access {
        let _ = unsafe { CGRequestScreenCaptureAccess() };
        return Err(AviError::PermissionDenied(
            "Screen Recording permission is required. Grant access in System Settings > Privacy & Security > Screen Recording.".to_string(),
        ));
    }

    let windows = list_windows();
    let matched_win = window_query
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(|q| {
            let ql = q.to_ascii_lowercase();
            windows.iter().find(|w| {
                w.owner_name.to_ascii_lowercase().contains(&ql)
                    || w.title.to_ascii_lowercase().contains(&ql)
            })
        })
        .cloned()
        .or_else(|| windows.first().cloned());

    if let Some(ref win) = matched_win {
        if crate::safety::is_protected_app(&win.owner_name) {
            return Err(AviError::PermissionDenied(format!(
                "{} is protected from screen reading.",
                win.owner_name
            )));
        }
    }

    let tmp_path = std::env::temp_dir().join(format!("avi-inspect-{}.png", uuid::Uuid::new_v4()));
    let mut cmd = std_command("screencapture");
    cmd.arg("-x").arg("-t").arg("png");

    let (rx, ry, rw, rh) = if let Some(ref win) = matched_win {
        if window_query.map(|s| !s.trim().is_empty()).unwrap_or(false) && win.window_id > 0 {
            cmd.arg(format!("-l{}", win.window_id));
            (win.x, win.y, win.width, win.height)
        } else {
            let disp = list_displays(app)
                .into_iter()
                .find(|d| d.is_primary)
                .unwrap_or(DisplayInfo {
                    id: "display-0".to_string(),
                    name: "Display".to_string(),
                    x: 0.0,
                    y: 0.0,
                    width: win.width.max(1440.0),
                    height: win.height.max(900.0),
                    visible_x: 0.0,
                    visible_y: 0.0,
                    visible_width: 1440.0,
                    visible_height: 900.0,
                    safe_top: 0.0,
                    safe_right: 0.0,
                    safe_bottom: 0.0,
                    safe_left: 0.0,
                    corner_radius: 0.0,
                    scale_factor: 2.0,
                    is_primary: true,
                });
            cmd.arg(format!(
                "-R{},{},{},{}",
                disp.x as i32, disp.y as i32, disp.width as i32, disp.height as i32
            ));
            (disp.x, disp.y, disp.width, disp.height)
        }
    } else {
        (0.0, 0.0, 1440.0, 900.0)
    };

    cmd.arg(&tmp_path);
    let status = cmd.status()?;
    if !status.success() || !tmp_path.exists() {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(AviError::Message(
            "Screen inspection capture failed".to_string(),
        ));
    }

    let visible_text = ocr_image_file(&tmp_path, rx, ry, rw, rh);
    let image_base64 = if include_image {
        std::fs::read(&tmp_path).ok().map(|b| STANDARD.encode(b))
    } else {
        None
    };
    let _ = std::fs::remove_file(&tmp_path);

    Ok(ScreenInspection {
        window: matched_win,
        visible_text,
        browser_tabs: list_browser_tabs(),
        image_base64,
    })
}
