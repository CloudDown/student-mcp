//! Notification-area icon so closing the browser tab still shows the app is up.
use std::sync::mpsc::{channel, Receiver, Sender};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Open,
    Quit,
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn run(
    serve: impl FnOnce(Receiver<Command>) -> Result<(), String>,
) -> Result<(), String> {
    let (sender, receiver) = channel();
    let _native = start_native(sender);
    serve(receiver)
}

// The settings server can run even when the desktop has no tray host.
fn start_native(sender: Sender<Command>) -> Option<NativeTray> {
    match NativeTray::new(sender) {
        Ok(native) => Some(native),
        Err(message) => {
            eprintln!("System tray unavailable: {message}");
            None
        }
    }
}

/// Milo, 64×64 straight RGBA for the tray; macOS tints the template's alpha.
const ICON_SIZE: u32 = 64;
#[cfg(not(target_os = "macos"))]
const ICON_RGBA: &[u8] = include_bytes!("resources/assets/app-icon-64.rgba");
#[cfg(target_os = "macos")]
const ICON_RGBA: &[u8] = include_bytes!("resources/assets/app-icon-template-64.rgba");

fn icon_rgba() -> Vec<u8> {
    debug_assert_eq!(ICON_RGBA.len(), (ICON_SIZE * ICON_SIZE * 4) as usize);
    ICON_RGBA.to_vec()
}

struct Events(Sender<Command>);

impl Events {
    fn send(&self, command: Command) {
        let _ = self.0.send(command);
    }
}

#[cfg(target_os = "linux")]
use linux::NativeTray;

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use ksni::blocking::TrayMethods;

    pub(super) struct NativeTray(ksni::blocking::Handle<LinuxTray>);

    impl NativeTray {
        pub(super) fn new(sender: Sender<Command>) -> Result<Self, String> {
            LinuxTray(Events(sender))
                .assume_sni_available(true)
                .spawn()
                .map(Self)
                .map_err(|error| error.to_string())
        }
    }

    impl Drop for NativeTray {
        fn drop(&mut self) {
            self.0.shutdown().wait();
        }
    }

    struct LinuxTray(Events);

    impl ksni::Tray for LinuxTray {
        const MENU_ON_ACTIVATE: bool = true;

        fn id(&self) -> String {
            "student-mcp".into()
        }
        fn title(&self) -> String {
            "student-mcp".into()
        }
        fn icon_pixmap(&self) -> Vec<ksni::Icon> {
            let mut argb = icon_rgba();
            for pixel in argb.as_chunks_mut::<4>().0 {
                pixel.rotate_right(1);
            }
            vec![ksni::Icon {
                width: ICON_SIZE as i32,
                height: ICON_SIZE as i32,
                data: argb,
            }]
        }
        fn tool_tip(&self) -> ksni::ToolTip {
            ksni::ToolTip {
                title: "student-mcp".into(),
                description: "Running — open configuration or quit".into(),
                ..Default::default()
            }
        }
        fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
            use ksni::menu::StandardItem;
            vec![
                StandardItem {
                    label: "Open".into(),
                    activate: Box::new(|tray: &mut Self| tray.0.send(Command::Open)),
                    ..Default::default()
                }
                .into(),
                ksni::MenuItem::Separator,
                StandardItem {
                    label: "Quit".into(),
                    activate: Box::new(|tray: &mut Self| tray.0.send(Command::Quit)),
                    ..Default::default()
                }
                .into(),
            ]
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use ksni::Tray as _;

        #[test]
        fn menu_opens_configuration_and_quits() {
            const { assert!(<LinuxTray as ksni::Tray>::MENU_ON_ACTIVATE) };
            let (sender, receiver) = channel();
            let mut tray = LinuxTray(Events(sender));
            let menu = tray.menu();
            for (item, label, command) in [
                (&menu[0], "Open", Command::Open),
                (&menu[2], "Quit", Command::Quit),
            ] {
                let ksni::MenuItem::Standard(item) = item else {
                    panic!("expected standard menu item");
                };
                assert_eq!(item.label, label);
                (item.activate)(&mut tray);
                assert_eq!(receiver.try_recv().unwrap(), command);
            }
        }
    }
}

#[cfg(target_os = "windows")]
use windows::NativeTray;

#[cfg(target_os = "windows")]
mod windows {
    use super::*;
    use std::{
        ptr,
        thread::{self, JoinHandle},
    };
    use windows_sys::Win32::{
        System::Threading::GetCurrentThreadId,
        UI::WindowsAndMessaging::{
            DispatchMessageW, GetMessageW, PostThreadMessageW, TranslateMessage, MSG, WM_QUIT,
        },
    };

    pub(super) struct NativeTray {
        thread_id: u32,
        thread: Option<JoinHandle<()>>,
    }

    impl NativeTray {
        pub(super) fn new(sender: Sender<Command>) -> Result<Self, String> {
            let (ready_sender, ready_receiver) = channel::<Result<u32, String>>();
            let thread = thread::Builder::new()
                .name("student-mcp-tray".into())
                .spawn(move || {
                    let thread_id = unsafe { GetCurrentThreadId() };
                    match build(sender) {
                        Ok(_icon) => {
                            if ready_sender.send(Ok(thread_id)).is_ok() {
                                pump_messages();
                            }
                        }
                        Err(error) => {
                            let _ = ready_sender.send(Err(error));
                        }
                    }
                })
                .map_err(|error| error.to_string())?;
            match ready_receiver.recv() {
                Ok(Ok(thread_id)) => Ok(Self {
                    thread_id,
                    thread: Some(thread),
                }),
                Ok(Err(error)) => {
                    let _ = thread.join();
                    Err(error)
                }
                Err(error) => {
                    let _ = thread.join();
                    Err(error.to_string())
                }
            }
        }
    }

    impl Drop for NativeTray {
        fn drop(&mut self) {
            unsafe {
                PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0);
            }
            if let Some(thread) = self.thread.take() {
                let _ = thread.join();
            }
        }
    }

    fn build(sender: Sender<Command>) -> Result<tray_icon::TrayIcon, String> {
        use tray_icon::{
            menu::{Menu, MenuEvent, MenuItem},
            Icon, TrayIconBuilder,
        };
        let menu = Menu::new();
        let open = MenuItem::new("Open", true, None);
        let quit = MenuItem::new("Quit", true, None);
        menu.append_items(&[&open, &quit])
            .map_err(|error| error.to_string())?;
        let icon = Icon::from_rgba(icon_rgba(), ICON_SIZE, ICON_SIZE)
            .map_err(|error| error.to_string())?;
        let icon = TrayIconBuilder::new()
            .with_icon(icon)
            .with_tooltip("student-mcp — running")
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(true)
            .build()
            .map_err(|error| error.to_string())?;
        let open_id = open.id().clone();
        let quit_id = quit.id().clone();
        let events = Events(sender);
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            if event.id == open_id {
                events.send(Command::Open);
            }
            if event.id == quit_id {
                events.send(Command::Quit);
            }
        }));
        Ok(icon)
    }

    /// `tray-icon` on Windows only dispatches clicks through a Win32 message loop.
    fn pump_messages() {
        let mut message = MSG::default();
        loop {
            let result = unsafe { GetMessageW(&mut message, ptr::null_mut(), 0, 0) };
            if result <= 0 {
                break;
            }
            unsafe {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }
}

#[cfg(target_os = "macos")]
pub(crate) use desktop::run;
#[cfg(target_os = "macos")]
use desktop::NativeTray;

#[cfg(target_os = "macos")]
mod desktop {
    use super::*;
    use dispatch2::DispatchQueue;
    use objc2::{
        define_class, msg_send,
        rc::{autoreleasepool, Retained},
        runtime::{NSObject, NSObjectProtocol, ProtocolObject},
        DefinedClass, MainThreadMarker, MainThreadOnly,
    };
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate, NSEvent,
        NSEventModifierFlags, NSEventType,
    };
    use objc2_core_graphics::CGSessionCopyCurrentDictionary;
    use objc2_foundation::{NSNotification, NSPoint};
    use std::cell::Cell;
    use tray_icon::{
        menu::{Menu, MenuEvent, MenuItem},
        Icon, TrayIcon, TrayIconBuilder,
    };

    pub(crate) fn run(
        serve: impl FnOnce(Receiver<Command>) -> Result<(), String> + Send + 'static,
    ) -> Result<(), String> {
        let (sender, receiver) = channel();
        let Some(main_thread) =
            MainThreadMarker::new().filter(|_| CGSessionCopyCurrentDictionary().is_some())
        else {
            eprintln!(
                "System tray unavailable: AppKit requires the main thread and a graphical session"
            );
            return serve(receiver);
        };

        autoreleasepool(|_| {
            let app = NSApplication::sharedApplication(main_thread);
            app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
            let (started, ready) = channel();
            let delegate = TrayDelegate::alloc(main_thread).set_ivars(TrayDelegateState {
                sender,
                started,
                tray: Cell::new(None),
            });
            // SAFETY: NSObject's init is called on the allocated delegate on the main thread.
            let delegate: Retained<TrayDelegate> = unsafe { msg_send![super(delegate), init] };
            app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));

            // The web server may block on I/O; AppKit must run on the main thread.
            let worker = std::thread::spawn(move || {
                ready
                    .recv()
                    .map_err(|_| "AppKit exited before finishing launch")?;
                let result = serve(receiver);
                DispatchQueue::main().exec_async(stop_app);
                result
            });
            app.run();

            app.setDelegate(None);
            let _ = delegate.ivars().sender.send(Command::Quit);
            drop(delegate);
            worker.join().map_err(|_| "Settings server panicked")?
        })
    }

    struct TrayDelegateState {
        sender: Sender<Command>,
        started: Sender<()>,
        tray: Cell<Option<NativeTray>>,
    }

    define_class!(
        // SAFETY: NSObject has no subclassing requirements; the delegate is main-thread-only.
        #[unsafe(super = NSObject)]
        #[thread_kind = MainThreadOnly]
        #[name = "StudentMCPTrayDelegate"]
        #[ivars = TrayDelegateState]
        struct TrayDelegate;

        // SAFETY: Both protocols have no additional safety requirements.
        unsafe impl NSObjectProtocol for TrayDelegate {}
        unsafe impl NSApplicationDelegate for TrayDelegate {
            #[unsafe(method(applicationDidFinishLaunching:))]
            fn did_finish_launching(&self, _notification: &NSNotification) {
                let state = self.ivars();
                // NSStatusItem needs an initialized AppKit event loop.
                state.tray.set(start_native(state.sender.clone()));
                let _ = state.started.send(());
            }

            #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
            fn should_handle_reopen(&self, _app: &NSApplication, _has_windows: bool) -> bool {
                let _ = self.ivars().sender.send(Command::Open);
                false
            }
        }
    );

    fn stop_app() {
        let main_thread = MainThreadMarker::new().expect("AppKit runs on the main queue");
        let app = NSApplication::sharedApplication(main_thread);
        app.stop(None);
        // Wake AppKit if run() is waiting for its next event.
        if let Some(event) = NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
            NSEventType::ApplicationDefined, NSPoint::new(0.0, 0.0),
            NSEventModifierFlags::empty(), 0.0, 0, None, 0, 0, 0,
        ) {
            app.postEvent_atStart(&event, true);
        }
    }

    pub(super) struct NativeTray {
        _icon: TrayIcon,
    }

    impl NativeTray {
        pub(super) fn new(sender: Sender<Command>) -> Result<Self, String> {
            let menu = Menu::new();
            let open = MenuItem::new("Open", true, None);
            let quit = MenuItem::new("Quit", true, None);
            menu.append_items(&[&open, &quit])
                .map_err(|error| error.to_string())?;
            let icon = Icon::from_rgba(icon_rgba(), ICON_SIZE, ICON_SIZE)
                .map_err(|error| error.to_string())?;
            let builder = TrayIconBuilder::new()
                .with_icon_templated(icon)
                .with_tooltip("student-mcp — running")
                .with_menu(Box::new(menu))
                .with_menu_on_left_click(true);
            let icon = builder.build().map_err(|error| error.to_string())?;
            let open_id = open.id().clone();
            let quit_id = quit.id().clone();
            let menu_events = Events(sender);
            MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
                if event.id == open_id {
                    menu_events.send(Command::Open);
                }
                if event.id == quit_id {
                    menu_events.send(Command::Quit);
                }
            }));
            Ok(Self { _icon: icon })
        }
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
struct NativeTray;

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
impl NativeTray {
    fn new(_: Sender<Command>) -> Result<Self, String> {
        Err("System tray is not supported on this platform".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_icon_is_nonempty_rgba_with_transparent_background() {
        let pixels = icon_rgba();
        assert_eq!(pixels.len(), (ICON_SIZE * ICON_SIZE * 4) as usize);
        assert!(pixels.as_chunks::<4>().0.iter().any(|p| p[3] == 255));
        assert!(pixels.as_chunks::<4>().0.iter().any(|p| p[3] == 0));
        // Yellow face present (graduation smiley).
        #[cfg(not(target_os = "macos"))]
        assert!(pixels
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[0] > 200 && p[1] > 150 && p[2] < 40 && p[3] == 255));
    }

    #[test]
    fn macos_template_keeps_the_expression_when_tinted() {
        // Test on every platform: macOS discards RGB and only uses alpha.
        let pixels = include_bytes!("resources/assets/app-icon-template-64.rgba");
        assert_eq!(pixels.len(), (ICON_SIZE * ICON_SIZE * 4) as usize);
        let alpha = |x: usize, y: usize| pixels[(y * ICON_SIZE as usize + x) * 4 + 3];
        for (x, y) in [(32, 38), (46, 36), (40, 46)] {
            // Eyes and smile are cut out, allowing minor antialiasing residue.
            assert!(alpha(x, y) < 8);
        }
        assert_eq!(alpha(32, 50), 255); // Face stays opaque.
        assert_eq!(alpha(32, 16), 255); // Cap stays opaque.
        assert_eq!(alpha(0, 0), 0); // Background stays transparent.
    }
}
