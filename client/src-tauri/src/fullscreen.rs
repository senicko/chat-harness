use tauri::WebviewWindow;

/// Makes the title bar revealed in full screen transparent on macOS, leaving the
/// window controls on a rounded backdrop.
///
/// Leaves the title bar unchanged when AppKit does not lay it out as expected.
pub fn apply(window: &WebviewWindow) -> tauri::Result<()> {
    #[cfg(target_os = "macos")]
    {
        let ns_window = window.ns_window()? as usize;

        window.run_on_main_thread(move || {
            let ns_window = unsafe { &*(ns_window as *const objc2_app_kit::NSWindow) };

            macos::observe(ns_window);
        })?;
    }

    #[cfg(not(target_os = "macos"))]
    let _ = window;

    Ok(())
}

#[cfg(target_os = "macos")]
mod macos {
    use std::{cell::RefCell, ptr::NonNull};

    use block2::RcBlock;
    use objc2::{
        MainThreadMarker, MainThreadOnly, Message, msg_send,
        rc::Retained,
        runtime::{AnyClass, AnyObject, NSObjectProtocol, ProtocolObject},
    };
    use objc2_app_kit::{
        NSButton, NSColor, NSUserInterfaceItemIdentification, NSView,
        NSViewFrameDidChangeNotification, NSVisualEffectBlendingMode, NSVisualEffectMaterial,
        NSVisualEffectState, NSVisualEffectView, NSWindow, NSWindowButton,
        NSWindowDidEnterFullScreenNotification, NSWindowOrderingMode,
        NSWindowWillExitFullScreenNotification,
    };
    use objc2_foundation::{
        NSNotification, NSNotificationCenter, NSPoint, NSRect, NSSize, NSString,
    };

    const BACKDROP: &str = "fullscreen-window-controls";
    const BACKGROUNDS: [&str; 2] = ["NSTitlebarBackgroundView", "_NSTitlebarDecorationView"];
    const BUTTON_GAP: f64 = 9.0;
    const MARGIN: f64 = 4.0;
    const PADDING: NSSize = NSSize::new(8.0, 6.0);

    pub fn observe(window: &NSWindow) {
        let center = NSNotificationCenter::defaultCenter();

        let enter = RcBlock::new(|notification: NonNull<NSNotification>| {
            if let Some(window) = notified_window(notification) {
                decorate(&window);
            }
        });

        let exit = RcBlock::new(|notification: NonNull<NSNotification>| {
            if let Some(window) = notified_window(notification) {
                restore(&window);
            }
        });

        unsafe {
            let enter = center.addObserverForName_object_queue_usingBlock(
                Some(NSWindowDidEnterFullScreenNotification),
                Some(window),
                None,
                &enter,
            );
            let exit = center.addObserverForName_object_queue_usingBlock(
                Some(NSWindowWillExitFullScreenNotification),
                Some(window),
                None,
                &exit,
            );

            std::mem::forget(enter);
            std::mem::forget(exit);
        }
    }

    fn notified_window(notification: NonNull<NSNotification>) -> Option<Retained<NSWindow>> {
        let notification = unsafe { notification.as_ref() };

        notification.object()?.downcast::<NSWindow>().ok()
    }

    fn decorate(window: &NSWindow) {
        let Some(controls) = controls(window) else {
            return;
        };

        let Some(bar_window) = controls.buttons[0].window() else {
            return;
        };

        if &*bar_window == window {
            return;
        }

        bar_window.setOpaque(false);
        bar_window.setBackgroundColor(Some(&NSColor::clearColor()));
        set_backgrounds_hidden(&root(&controls.container), true);

        if find_backdrop(&controls.container).is_none() {
            add_backdrop(&controls);
        }

        layout(&controls);
        follow_layout(window, &controls.buttons);
    }

    fn restore(window: &NSWindow) {
        stop_following_layout(window);

        let Some(controls) = controls(window) else {
            return;
        };

        if let Some(backdrop) = find_backdrop(&controls.container) {
            backdrop.removeFromSuperview();
        }

        set_backgrounds_hidden(&root(&controls.container), false);
    }

    struct Controls {
        buttons: [Retained<NSButton>; 3],
        container: Retained<NSView>,
    }

    fn controls(window: &NSWindow) -> Option<Controls> {
        let buttons = [
            window.standardWindowButton(NSWindowButton::CloseButton)?,
            window.standardWindowButton(NSWindowButton::MiniaturizeButton)?,
            window.standardWindowButton(NSWindowButton::ZoomButton)?,
        ];
        let container = unsafe { buttons[0].superview() }?;

        Some(Controls { buttons, container })
    }

    type Observers = Vec<(usize, Retained<ProtocolObject<dyn NSObjectProtocol>>)>;

    thread_local! {
        static LAYOUT_OBSERVERS: RefCell<Observers> = const { RefCell::new(Vec::new()) };
    }

    fn follow_layout(window: &NSWindow, buttons: &[Retained<NSButton>; 3]) {
        stop_following_layout(window);

        let window_id = window as *const NSWindow as usize;
        let block = RcBlock::new(move |_: NonNull<NSNotification>| {
            let window = unsafe { &*(window_id as *const NSWindow) };

            if let Some(controls) = controls(window) {
                layout(&controls);
            }
        });

        for button in buttons {
            button.setPostsFrameChangedNotifications(true);

            let observer = unsafe {
                NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
                    Some(NSViewFrameDidChangeNotification),
                    Some(button),
                    None,
                    &block,
                )
            };

            LAYOUT_OBSERVERS.with_borrow_mut(|observers| observers.push((window_id, observer)));
        }
    }

    fn stop_following_layout(window: &NSWindow) {
        let window_id = window as *const NSWindow as usize;
        let center = NSNotificationCenter::defaultCenter();

        LAYOUT_OBSERVERS.with_borrow_mut(|observers| {
            observers.retain(|(id, observer)| {
                if *id == window_id {
                    unsafe { center.removeObserver(observer.as_ref()) };
                }

                *id != window_id
            });
        });
    }

    /// Places the window controls at a fixed inset and fits the backdrop around them.
    fn layout(controls: &Controls) {
        let Some(backdrop) = find_backdrop(&controls.container) else {
            return;
        };

        let mut x = MARGIN + PADDING.width;

        for button in &controls.buttons {
            let frame = button.frame();

            if (frame.origin.x - x).abs() > 0.5 {
                button.setFrameOrigin(NSPoint::new(x, frame.origin.y));
            }

            x += frame.size.width + BUTTON_GAP;
        }

        let close = controls.buttons[0].frame();
        let height = close.size.height + PADDING.height * 2.0;
        let width = x - BUTTON_GAP + PADDING.width - MARGIN;
        let center = close.origin.y + close.size.height / 2.0;

        backdrop.setFrame(NSRect::new(
            NSPoint::new(MARGIN, center - height / 2.0),
            NSSize::new(width, height),
        ));
    }

    fn root(view: &NSView) -> Retained<NSView> {
        let mut root = view.retain();

        while let Some(parent) = unsafe { root.superview() } {
            root = parent;
        }

        root
    }

    fn set_backgrounds_hidden(view: &NSView, hidden: bool) {
        for subview in view.subviews() {
            let class = subview.class().name().to_str().unwrap_or_default();

            if BACKGROUNDS.contains(&class) {
                subview.setHidden(hidden);
            } else {
                set_backgrounds_hidden(&subview, hidden);
            }
        }
    }

    fn find_backdrop(container: &NSView) -> Option<Retained<NSView>> {
        let identifier = NSString::from_str(BACKDROP);

        container
            .subviews()
            .into_iter()
            .find(|view| view.identifier().is_some_and(|id| *id == *identifier))
    }

    fn add_backdrop(controls: &Controls) {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };

        let frame = NSRect::ZERO;
        let radius = controls.buttons[0].frame().size.height / 2.0 + PADDING.height;
        let backdrop = glass(frame, radius).unwrap_or_else(|| blur(mtm, frame, radius));

        backdrop.setIdentifier(Some(&NSString::from_str(BACKDROP)));
        controls.container.addSubview_positioned_relativeTo(
            &backdrop,
            NSWindowOrderingMode::Below,
            Some(&controls.buttons[0]),
        );
    }

    fn glass(frame: NSRect, radius: f64) -> Option<Retained<NSView>> {
        let class = AnyClass::get(c"NSGlassEffectView")?;

        unsafe {
            let view: *mut AnyObject = msg_send![class, alloc];
            let view: *mut NSView = msg_send![view, initWithFrame: frame];
            let view = Retained::from_raw(view)?;
            let _: () = msg_send![&*view, setCornerRadius: radius];

            Some(view)
        }
    }

    fn blur(mtm: MainThreadMarker, frame: NSRect, radius: f64) -> Retained<NSView> {
        let view = NSVisualEffectView::initWithFrame(NSVisualEffectView::alloc(mtm), frame);

        view.setMaterial(NSVisualEffectMaterial::HUDWindow);
        view.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
        view.setState(NSVisualEffectState::Active);
        view.setWantsLayer(true);

        unsafe {
            let layer: Option<Retained<AnyObject>> = msg_send![&*view, layer];

            if let Some(layer) = layer {
                let _: () = msg_send![&*layer, setCornerRadius: radius];
                let _: () = msg_send![&*layer, setMasksToBounds: true];
            }
        }

        Retained::into_super(view)
    }
}
