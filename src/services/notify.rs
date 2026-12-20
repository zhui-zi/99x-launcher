/// Display a native Windows Toast notification without blocking the UI thread.
pub fn show_notification(title: String, body: String) {
    #[cfg(windows)]
    {
        std::thread::spawn(move || {
            use tauri_winrt_notification::{Duration, Sound, Toast};
            let _ = Toast::new(Toast::POWERSHELL_APP_ID)
                .title(&title)
                .text1(&body)
                .sound(Some(Sound::Default))
                .duration(Duration::Short)
                .show();
        });
    }
    #[cfg(not(windows))]
    {
        let _ = (title, body);
    }
}
