//! Windows system backdrop integration for LUCENT.
//!
//! GPUI 0.3 exposes Mica backdrops and a legacy accent-policy blur option.
//! On Windows 11 22H2+, DWMSBT_TRANSIENTWINDOW requests the system-drawn
//! Desktop Acrylic material. The editor canvas itself remains opaque.

#[cfg(target_os = "windows")]
mod platform {
    use std::{
        ffi::c_void,
        mem::size_of,
        ptr::null_mut,
    };

    type Hwnd = *mut c_void;
    type Hmodule = *mut c_void;
    type Bool = i32;
    type EnumWindowsProc = Option<unsafe extern "system" fn(Hwnd, isize) -> Bool>;
    type FarProc = unsafe extern "system" fn() -> isize;
    type SetWindowCompositionAttribute =
        unsafe extern "system" fn(Hwnd, *mut WindowCompositionAttributeData) -> Bool;

    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    const DWMWA_BORDER_COLOR: u32 = 34;
    const DWMWA_CAPTION_COLOR: u32 = 35;
    const DWMWA_TEXT_COLOR: u32 = 36;
    const DWMWA_SYSTEM_BACKDROP_TYPE: u32 = 38;
    const DWMSBT_TRANSIENTWINDOW: u32 = 3;

    const WCA_ACCENT_POLICY: u32 = 19;
    const ACCENT_ENABLE_ACRYLICBLURBEHIND: u32 = 4;

    #[repr(C)]
    struct AccentPolicy {
        accent_state: u32,
        accent_flags: u32,
        gradient_color: u32,
        animation_id: u32,
    }

    #[repr(C)]
    struct WindowCompositionAttributeData {
        attribute: u32,
        data: *mut c_void,
        size: u32,
    }

    struct WindowSearch {
        process_id: u32,
        preferred: Hwnd,
        fallback: Hwnd,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn EnumWindows(callback: EnumWindowsProc, lparam: isize) -> Bool;
        fn GetWindowThreadProcessId(hwnd: Hwnd, process_id: *mut u32) -> u32;
        fn IsWindowVisible(hwnd: Hwnd) -> Bool;
        fn GetWindowTextLengthW(hwnd: Hwnd) -> i32;
        fn GetWindowTextW(hwnd: Hwnd, text: *mut u16, max_count: i32) -> i32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcessId() -> u32;
        fn GetModuleHandleA(module_name: *const u8) -> Hmodule;
        fn GetProcAddress(module: Hmodule, name: *const u8) -> Option<FarProc>;
    }

    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: Hwnd,
            attribute: u32,
            value: *const c_void,
            value_size: u32,
        ) -> i32;
    }

    unsafe extern "system" fn find_lucent_window(hwnd: Hwnd, lparam: isize) -> Bool {
        // SAFETY: EnumWindows calls this synchronously with the pointer supplied by
        // find_main_window; that stack value remains alive until enumeration returns.
        let search = unsafe { &mut *(lparam as *mut WindowSearch) };

        // SAFETY: These Win32 queries accept a valid HWND supplied by EnumWindows.
        if unsafe { IsWindowVisible(hwnd) } == 0 {
            return 1;
        }

        let mut process_id = 0;
        // SAFETY: process_id is a writable u32 for the duration of the call.
        unsafe { GetWindowThreadProcessId(hwnd, &mut process_id) };
        if process_id != search.process_id {
            return 1;
        }

        // SAFETY: hwnd is supplied by EnumWindows.
        let title_length = unsafe { GetWindowTextLengthW(hwnd) };
        if title_length <= 0 {
            return 1;
        }

        let mut title_buffer = vec![0u16; title_length as usize + 1];
        // SAFETY: title_buffer has title_length + 1 writable UTF-16 code units.
        let written = unsafe {
            GetWindowTextW(
                hwnd,
                title_buffer.as_mut_ptr(),
                title_buffer.len() as i32,
            )
        };
        if written <= 0 {
            return 1;
        }

        let title = String::from_utf16_lossy(&title_buffer[..written as usize]);
        if search.fallback.is_null() {
            search.fallback = hwnd;
        }

        if title.eq_ignore_ascii_case("LUCENT")
            || title.to_ascii_uppercase().contains("LUCENT")
        {
            search.preferred = hwnd;
            return 0;
        }

        1
    }

    fn find_main_window() -> Hwnd {
        let mut search = WindowSearch {
            // SAFETY: This process query has no pointer arguments.
            process_id: unsafe { GetCurrentProcessId() },
            preferred: null_mut(),
            fallback: null_mut(),
        };

        // SAFETY: The callback only uses the stack-owned search object while this
        // synchronous enumeration is in progress.
        unsafe {
            EnumWindows(
                Some(find_lucent_window),
                (&mut search as *mut WindowSearch) as isize,
            );
        }

        if !search.preferred.is_null() {
            search.preferred
        } else {
            search.fallback
        }
    }

    fn set_dwm_attribute<T>(hwnd: Hwnd, attribute: u32, value: &T) -> bool {
        // SAFETY: value points to a live T for the duration of the synchronous
        // DwmSetWindowAttribute call; the byte count matches T.
        unsafe {
            DwmSetWindowAttribute(
                hwnd,
                attribute,
                (value as *const T).cast(),
                size_of::<T>() as u32,
            ) >= 0
        }
    }

    fn colorref(red: u8, green: u8, blue: u8) -> u32 {
        u32::from(red) | (u32::from(green) << 8) | (u32::from(blue) << 16)
    }

    fn apply_legacy_acrylic(hwnd: Hwnd) -> bool {
        // SetWindowCompositionAttribute is resolved dynamically because it is an
        // exported user32 function that is not part of the stable Win32 SDK API.
        // SAFETY: user32.dll is loaded by every GPUI Windows desktop process.
        let user32 = unsafe { GetModuleHandleA(c"user32.dll".as_ptr().cast()) };
        if user32.is_null() {
            return false;
        }

        // SAFETY: The symbol name is NUL-terminated and the module handle is valid.
        let Some(raw_function) =
            (unsafe { GetProcAddress(user32, c"SetWindowCompositionAttribute".as_ptr().cast()) })
        else {
            return false;
        };

        // SAFETY: SetWindowCompositionAttribute uses this system ABI; FARPROC has
        // the same function-pointer representation and pointer width.
        let set_attribute: SetWindowCompositionAttribute =
            unsafe { std::mem::transmute::<FarProc, SetWindowCompositionAttribute>(raw_function) };

        let mut policy = AccentPolicy {
            accent_state: ACCENT_ENABLE_ACRYLICBLURBEHIND,
            accent_flags: 0,
            // AABBGGRR: deep navy tint with a restrained 83% alpha.
            gradient_color: 0xd42d2114,
            animation_id: 0,
        };
        let mut data = WindowCompositionAttributeData {
            attribute: WCA_ACCENT_POLICY,
            data: (&mut policy as *mut AccentPolicy).cast(),
            size: size_of::<AccentPolicy>() as u32,
        };

        // SAFETY: data and its nested policy both outlive this synchronous call.
        unsafe { set_attribute(hwnd, &mut data) != 0 }
    }

    pub fn apply_to_lucent_window() -> bool {
        let hwnd = find_main_window();
        if hwnd.is_null() {
            return false;
        }

        // DWMSBT_TRANSIENTWINDOW (3) is Desktop Acrylic on Windows 11 build
        // 22621+. Older builds fall back to the legacy Acrylic composition API.
        let acrylic = set_dwm_attribute(
            hwnd,
            DWMWA_SYSTEM_BACKDROP_TYPE,
            &DWMSBT_TRANSIENTWINDOW,
        );
        let applied = if acrylic {
            true
        } else {
            apply_legacy_acrylic(hwnd)
        };

        // Preserve native caption buttons and hit-testing; tune only non-client
        // colors so the titlebar belongs with the dark glass client area.
        let dark_mode = 1i32;
        let caption = colorref(17, 29, 45);
        let caption_text = colorref(238, 244, 252);
        let border = colorref(78, 101, 130);

        let _ = set_dwm_attribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark_mode);
        let _ = set_dwm_attribute(hwnd, DWMWA_CAPTION_COLOR, &caption);
        let _ = set_dwm_attribute(hwnd, DWMWA_TEXT_COLOR, &caption_text);
        let _ = set_dwm_attribute(hwnd, DWMWA_BORDER_COLOR, &border);

        applied
    }
}

#[cfg(target_os = "windows")]
pub fn apply_to_lucent_window() {
    let _ = platform::apply_to_lucent_window();
}

#[cfg(not(target_os = "windows"))]
pub fn apply_to_lucent_window() {}
