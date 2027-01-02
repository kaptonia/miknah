pub use super::unix::{alert, console, downloads_dir, system_home};

pub fn reveal(path: &str) -> Result<(), String> {
    super::unix::launch("open", &["-R", path])
}

pub fn open_url(url: &str) -> Result<(), String> {
    super::unix::launch("open", &[url])
}

pub(super) fn panel_in(panel: *mut std::ffi::c_void, dir: &str) {
    use objc2::runtime::{AnyClass, AnyObject};
    use objc2::msg_send;
    let Some(cls) = AnyClass::get(c"NSURL") else { return };
    if panel.is_null() {
        return;
    }
    let path = objc2_foundation::NSString::from_str(dir);
    unsafe {
        let url: *mut AnyObject = msg_send![cls, fileURLWithPath: &*path, isDirectory: true];
        if url.is_null() {
            return;
        }
        let p = &*(panel as *const AnyObject);
        let _: () = msg_send![p, setDirectoryURL: url];
    }
}

pub const LINK_DELIVERY: &str = "openURLs";

pub fn arm_links() -> Result<(), String> {
    links::arm();
    Ok(())
}

pub(super) mod links {
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, NSObject};
    use objc2::{AllocAnyThread, define_class, msg_send, sel};
    use objc2_foundation::{NSAppleEventDescriptor, NSAppleEventManager, NSObjectProtocol, NSString, NSURL};

    const INTERNET_EVENT_CLASS: u32 = u32::from_be_bytes(*b"GURL");
    const AE_GET_URL: u32 = u32::from_be_bytes(*b"GURL");
    const CORE_EVENT_CLASS: u32 = u32::from_be_bytes(*b"aevt");
    const AE_OPEN_DOCUMENTS: u32 = u32::from_be_bytes(*b"odoc");
    const KEY_DIRECT_OBJECT: u32 = u32::from_be_bytes(*b"----");

    define_class!(
        // SAFETY: the superclass NSObject places no requirements on subclasses; this class does not implement Drop.
        #[unsafe(super(NSObject))]
        #[name = "MiknahOpenUrlCatcher"]
        struct Catcher;

        impl Catcher {
            #[unsafe(method(handleGetURLEvent:withReplyEvent:))]
            fn handle_get_url(
                &self,
                event: &NSAppleEventDescriptor,
                _reply: &NSAppleEventDescriptor,
            ) {
                let desc: Option<Retained<NSAppleEventDescriptor>> = unsafe {
                    msg_send![event, paramDescriptorForKeyword: KEY_DIRECT_OBJECT]
                };
                let Some(d) = desc else { return };
                let s: Option<Retained<NSString>> = d.stringValue();
                if let Some(s) = s {
                    crate::house::openurl::push(s.to_string());
                }
            }

            #[unsafe(method(handleOpenDocuments:withReplyEvent:))]
            fn handle_open_documents(&self, event: &NSAppleEventDescriptor, _reply: &NSAppleEventDescriptor) {
                for path in files_of(event) {
                    crate::house::openurl::arrive(crate::house::openurl::Arrived::File(path));
                }
            }

            #[unsafe(method(willFinishLaunching:))]
            fn will_finish_launching(&self, _note: &AnyObject) {
                self.listen();
            }
        }

        unsafe impl NSObjectProtocol for Catcher {}
    );

    fn files_of(event: &NSAppleEventDescriptor) -> Vec<String> {
        // SAFETY: `event` is a live Apple event descriptor; the keyword is the four-byte code of its direct object, and the answer is null or an object retained here.
        let list: Option<Retained<NSAppleEventDescriptor>> = unsafe { msg_send![event, paramDescriptorForKeyword: KEY_DIRECT_OBJECT] };
        let Some(list) = list else { return Vec::new() };
        // SAFETY: a list descriptor counts its items from one, and an item outside the list answers null; `fileURLValue` answers null where the item names no file, and a path is an autoreleased string retained here.
        let path_at = |i: isize| -> Option<String> {
            unsafe {
                let item: Option<Retained<NSAppleEventDescriptor>> = msg_send![&*list, descriptorAtIndex: i];
                let url: Option<Retained<NSURL>> = msg_send![&*item?, fileURLValue];
                let path: Option<Retained<NSString>> = msg_send![&*url?, path];
                path.map(|p| p.to_string())
            }
        };
        // SAFETY: `numberOfItems` takes nothing and answers a count, zero where the descriptor is no list.
        let n: isize = unsafe { msg_send![&*list, numberOfItems] };
        (1..=n).filter_map(path_at).collect()
    }

    impl Catcher {
        fn listen(&self) {
            let mgr = NSAppleEventManager::sharedAppleEventManager();
            let target: &AnyObject = self;
            for (what, class, id) in [(sel!(handleGetURLEvent:withReplyEvent:), INTERNET_EVENT_CLASS, AE_GET_URL), (sel!(handleOpenDocuments:withReplyEvent:), CORE_EVENT_CLASS, AE_OPEN_DOCUMENTS)] {
                // SAFETY: the target implements both selectors above with the two descriptors the manager hands over, and `arm` never releases it.
                unsafe {
                    let _: () = msg_send![&*mgr, setEventHandler: target, andSelector: what, forEventClass: class, andEventID: id];
                }
            }
        }
    }

    pub fn arm() {
        // SAFETY: `init` of NSObject answers the object just allocated.
        let catcher: Retained<Catcher> = unsafe { msg_send![Catcher::alloc(), init] };
        catcher.listen();
        if let Some(cls) = objc2::runtime::AnyClass::get(c"NSNotificationCenter") {
            let name = NSString::from_str("NSApplicationWillFinishLaunchingNotification");
            let none: *const AnyObject = std::ptr::null();
            // SAFETY: the default centre outlives the process, the observer implements the selector with one argument, and it is never released.
            unsafe {
                let centre: *mut AnyObject = msg_send![cls, defaultCenter];
                if !centre.is_null() {
                    let _: () = msg_send![&*centre, addObserver: &*catcher, selector: sel!(willFinishLaunching:), name: &*name, object: none];
                }
            }
        }
        std::mem::forget(catcher);
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn the_three_four_byte_codes_are_the_ones_apple_names() {
            assert_eq!(INTERNET_EVENT_CLASS, 0x4755_524c);
            assert_eq!(AE_GET_URL, 0x4755_524c);
            assert_eq!(KEY_DIRECT_OBJECT, 0x2d2d_2d2d);
            assert_eq!((CORE_EVENT_CLASS, AE_OPEN_DOCUMENTS), (0x6165_7674, 0x6f64_6f63));
        }

        #[test]
        fn files_opened_from_the_finder_reach_the_inbox_in_order() {
            const ALONE: &str = "ODOC_TEST_ALONE";
            if std::env::var_os(ALONE).is_none() {
                let me = std::env::current_exe().expect("this test");
                let name = "platform::house::macos::links::tests::files_opened_from_the_finder_reach_the_inbox_in_order";
                let o = std::process::Command::new(me).args([name, "--exact", "--test-threads", "1"]).env(ALONE, "1").output().expect("started");
                let said = String::from_utf8_lossy(&o.stdout).into_owned();
                assert!(o.status.success() && said.contains("1 passed"), "in a process where nothing else forks: {said}{}", String::from_utf8_lossy(&o.stderr));
                return;
            }
            arm();
            let paths = ["/srv/\u{8981}\u{7ea6} one.miknah", "/srv/two.miknah", "/srv/three%20.miknah"];
            let target = NSAppleEventDescriptor::nullDescriptor();
            // SAFETY: each class method answers a new descriptor, the list counts from one, and the event stays alive across the dispatch, which reads it and calls the handler armed above.
            unsafe {
                let list: Retained<NSAppleEventDescriptor> = msg_send![objc2::class!(NSAppleEventDescriptor), listDescriptor];
                for (i, p) in paths.iter().enumerate() {
                    let url: Retained<NSURL> = msg_send![objc2::class!(NSURL), fileURLWithPath: &*NSString::from_str(p)];
                    let one: Retained<NSAppleEventDescriptor> = msg_send![objc2::class!(NSAppleEventDescriptor), descriptorWithFileURL: &*url];
                    let _: () = msg_send![&*list, insertDescriptor: &*one, atIndex: i as isize + 1];
                }
                let event: Retained<NSAppleEventDescriptor> = msg_send![objc2::class!(NSAppleEventDescriptor), appleEventWithEventClass: CORE_EVENT_CLASS, eventID: AE_OPEN_DOCUMENTS, targetDescriptor: &*target, returnID: -1i16, transactionID: 0i32];
                let _: () = msg_send![&*event, setParamDescriptor: &*list, forKeyword: KEY_DIRECT_OBJECT];
                let mgr = NSAppleEventManager::sharedAppleEventManager();
                let raw: *const std::ffi::c_void = msg_send![&*event, aeDesc];
                let mut reply = [0u8; 16];
                let _: i16 = msg_send![&*mgr, dispatchRawAppleEvent: raw, withRawReply: reply.as_mut_ptr().cast::<std::ffi::c_void>(), handlerRefCon: std::ptr::null_mut::<std::ffi::c_void>()];
            }
            let got: Vec<String> = crate::house::openurl::drain().iter().map(|a| a.what().to_string()).collect();
            assert_eq!(got, paths, "victim: one who opens three papers at once and gets one of them, or none");
        }
    }
}
