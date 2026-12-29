//! Windows takes a maximized window without a frame of the system for a program that fills the screen, like a game. A task bar that hides
//! itself then stays behind the window and does not come when the mouse goes to the edge of the screen.

/// Tells Windows that no window of the program fills the screen. Needs the main thread, and again after a new window was made.
#[cfg(windows)]
pub fn keep_in_reach() {
    use windows::{
        Win32::{
            Foundation::{HANDLE, HWND, LPARAM},
            System::Threading::GetCurrentThreadId,
            UI::WindowsAndMessaging::{EnumThreadWindows, SetPropW},
        },
        core::BOOL,
    };

    unsafe extern "system" fn mark(window: HWND, _: LPARAM) -> BOOL {
        // SAFETY: the window belongs to this thread, and the value is only a number.
        if let Err(problem) = unsafe { SetPropW(window, MARK, Some(HANDLE(std::ptr::without_provenance_mut(1)))) } {
            eprintln!("the task bar may stay hidden: {problem}");
        }
        true.into()
    }
    // SAFETY: `mark` fits, and it is only called while this runs.
    let _ = unsafe { EnumThreadWindows(GetCurrentThreadId(), Some(mark), LPARAM(0)) };
}

#[cfg(not(windows))]
pub fn keep_in_reach() {}

/// The name is Microsoft's, from the page about `ITaskbarList2::MarkFullscreenWindow`.
#[cfg(windows)]
const MARK: windows::core::PCWSTR = windows::core::w!("NonRudeHWND");

#[cfg(all(test, windows))]
mod tests {
    use windows::{
        Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, GetPropW, WINDOW_EX_STYLE, WS_OVERLAPPEDWINDOW},
        core::w,
    };

    use super::*;

    #[test]
    fn every_window_of_the_program_is_marked() {
        // SAFETY: the windows are made and destroyed here.
        unsafe {
            let windows = [(); 2].map(|()| CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("a window"), WS_OVERLAPPEDWINDOW, 0, 0, 100, 100, None, None, None, None).unwrap());
            assert!(windows.iter().all(|window| GetPropW(*window, MARK).is_invalid()));
            keep_in_reach();
            assert!(windows.iter().all(|window| !GetPropW(*window, MARK).is_invalid()));
            for window in windows {
                DestroyWindow(window).unwrap();
            }
        }
    }
}
