//! Optional Windows Hello gate. No browser profile is opened before verification.
//! This is a local convenience lock, not protection against code running as the user.
use std::time::Duration;
use windows::Security::Credentials::UI::{UserConsentVerificationResult, UserConsentVerifier};
use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_SINGLETHREADED, IUserConsentVerifierInterop};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_core::{HSTRING, w};
use windows_future::{AsyncStatus, IAsyncOperation};

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) { unsafe { RoUninitialize() }; }
}
struct Owner(windows::Win32::Foundation::HWND);
impl Drop for Owner {
    fn drop(&mut self) { unsafe { let _ = DestroyWindow(self.0); } }
}

pub fn verify(portuguese: bool) -> bool {
    let result = unsafe { verify_inner(portuguese) };
    if !matches!(result, Ok(true)) {
        let message = if portuguese {
            w!("Não foi possível verificar sua identidade. Configure o Windows Hello nas opções de entrada do Windows e tente novamente. O Velix será fechado.")
        } else {
            w!("Identity verification did not complete. Set up Windows Hello in Windows sign-in options and try again. Velix will close.")
        };
        unsafe { MessageBoxW(None, message, w!("Velix Browser"), MB_OK | MB_ICONWARNING); }
    }
    matches!(result, Ok(true))
}

unsafe fn verify_inner(portuguese: bool) -> windows_core::Result<bool> {
    unsafe { RoInitialize(RO_INIT_SINGLETHREADED)?; }
    let _apartment = Apartment;
    // A real top-level owner is required by the desktop Windows Hello API.
    let owner = Owner(unsafe {
        CreateWindowExW(WINDOW_EX_STYLE::default(), w!("STATIC"), w!("Velix Browser"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE, 0x80000000u32 as i32, 0x80000000u32 as i32,
            420, 140, None, None, None, None)?
    });
    let interop: IUserConsentVerifierInterop = windows_core::factory::<UserConsentVerifier, _>()?;
    let message = HSTRING::from(if portuguese { "Desbloqueie o Velix Browser" } else { "Unlock Velix Browser" });
    let operation: IAsyncOperation<UserConsentVerificationResult> =
        unsafe { interop.RequestVerificationForWindowAsync(owner.0, &message)? };
    loop {
        if operation.Status()? != AsyncStatus::Started {
            return Ok(operation.GetResults()? == UserConsentVerificationResult::Verified);
        }
        if !unsafe { IsWindow(Some(owner.0)) }.as_bool() { return Ok(false); }
        let mut msg = MSG::default();
        while unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
            if msg.message == WM_QUIT { return Ok(false); }
            unsafe { let _ = TranslateMessage(&msg); DispatchMessageW(&msg); }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}
