//! Rust adapter for the native Polkit listener.

use std::{cell::RefCell, ffi::CStr};

use glib::{object::Cast, subclass::prelude::*, translate::*};
use polkit_agent::ffi;

glib::wrapper! {
    pub struct ListenerBase(Object<ffi::PolkitAgentListener, ffi::PolkitAgentListenerClass>);

    match fn {
        type_ => || ffi::polkit_agent_listener_get_type(),
    }
}

pub struct AuthenticationRequest {
    pub action_id: String,
    pub message: String,
    pub icon_name: Option<String>,
    pub details: polkit::Details,
    pub cookie: String,
    pub identities: Vec<polkit::Identity>,
    pub cancellable: Option<gio::Cancellable>,
}

pub struct Completion(Option<gio::LocalTask<bool>>);

impl Completion {
    pub fn finish(mut self, result: Result<(), glib::Error>) {
        let task = self.0.take().expect("completion already consumed");
        // Polkit's finish vfunc expects a GTask boolean, not a GValue.
        unsafe {
            match result {
                Ok(()) => gio::ffi::g_task_return_boolean(task.to_glib_none().0, 1),
                Err(error) => {
                    gio::ffi::g_task_return_error(task.to_glib_none().0, error.into_glib_ptr())
                }
            }
        }
    }
}

impl Drop for Completion {
    fn drop(&mut self) {
        if let Some(task) = self.0.take() {
            eprintln!("Polkit authentication handler dropped without completing the request.");
            let error = glib::Error::new(gio::IOErrorEnum::Failed, "Authentication interrupted");
            unsafe {
                gio::ffi::g_task_return_error(task.to_glib_none().0, error.into_glib_ptr());
            }
        }
    }
}

type Handler = Box<dyn Fn(AuthenticationRequest, Completion)>;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Listener {
        pub handler: RefCell<Option<Handler>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Listener {
        const NAME: &'static str = "BlackHillNativePolkitListener";
        type Type = super::Listener;
        type ParentType = ListenerBase;
    }

    impl ObjectImpl for Listener {}
}

glib::wrapper! {
    pub struct Listener(ObjectSubclass<imp::Listener>) @extends ListenerBase;
}

pub struct Registration(std::ptr::NonNull<std::ffi::c_void>);

impl Drop for Registration {
    fn drop(&mut self) {
        unsafe {
            ffi::polkit_agent_listener_unregister(self.0.as_ptr());
        }
    }
}

impl Listener {
    pub fn new(handler: impl Fn(AuthenticationRequest, Completion) + 'static) -> Self {
        let listener: Self = glib::Object::new();
        *listener.imp().handler.borrow_mut() = Some(Box::new(handler));
        listener
    }

    pub fn register(
        &self,
        subject: &polkit::Subject,
        object_path: &str,
    ) -> Result<Registration, glib::Error> {
        if object_path.contains('\0') || !glib::Variant::is_object_path(object_path) {
            return Err(glib::Error::new(
                gio::IOErrorEnum::InvalidArgument,
                "Invalid object path",
            ));
        }
        let object_path = std::ffi::CString::new(object_path).map_err(|_| {
            glib::Error::new(gio::IOErrorEnum::InvalidArgument, "Invalid object path")
        })?;
        unsafe {
            let mut error = std::ptr::null_mut();
            let handle = ffi::polkit_agent_listener_register(
                self.upcast_ref::<ListenerBase>().to_glib_none().0,
                ffi::POLKIT_AGENT_REGISTER_FLAGS_NONE,
                subject.to_glib_none().0,
                object_path.as_ptr(),
                std::ptr::null_mut(),
                &mut error,
            );
            if !error.is_null() {
                return Err(from_glib_full(error));
            }
            std::ptr::NonNull::new(handle)
                .map(Registration)
                .ok_or_else(|| glib::Error::new(gio::IOErrorEnum::Failed, "Registration failed"))
        }
    }
}

// The vfunc signatures and object layout come from polkit-agent-sys.
unsafe impl IsSubclassable<imp::Listener> for ListenerBase {
    fn class_init(class: &mut glib::Class<Self>) {
        Self::parent_class_init::<imp::Listener>(class);
        let class = class.as_mut();
        class.initiate_authentication = Some(initiate_authentication);
        class.initiate_authentication_finish = Some(initiate_authentication_finish);
    }
}

unsafe extern "C" fn initiate_authentication(
    listener: *mut ffi::PolkitAgentListener,
    action_id: *const std::ffi::c_char,
    message: *const std::ffi::c_char,
    icon_name: *const std::ffi::c_char,
    details: *mut polkit::ffi::PolkitDetails,
    cookie: *const std::ffi::c_char,
    identities: *mut glib::ffi::GList,
    cancellable: *mut gio::ffi::GCancellable,
    callback: gio::ffi::GAsyncReadyCallback,
    user_data: glib::ffi::gpointer,
) {
    unsafe {
        // The native API owns the arguments; retain the objects used by the handler.
        let task = gio::ffi::g_task_new(listener.cast(), cancellable, callback, user_data);
        let task = Completion(Some(from_glib_full(task)));
        let listener: glib::translate::Borrowed<Listener> = from_glib_borrow(listener.cast());
        let mut identity_list = Vec::new();
        let mut current = identities;
        while !current.is_null() {
            identity_list.push(from_glib_none(
                (*current).data.cast::<polkit::ffi::PolkitIdentity>(),
            ));
            current = (*current).next;
        }
        let text = |value| CStr::from_ptr(value).to_string_lossy().into_owned();
        let request = AuthenticationRequest {
            action_id: text(action_id),
            message: text(message),
            icon_name: (!icon_name.is_null()).then(|| text(icon_name)),
            details: from_glib_none(details),
            cookie: text(cookie),
            identities: identity_list,
            cancellable: from_glib_none(cancellable),
        };
        if let Some(handler) = listener.imp().handler.borrow().as_ref() {
            handler(request, task);
        } else {
            task.finish(Err(glib::Error::new(
                gio::IOErrorEnum::Failed,
                "Polkit listener has no authentication handler",
            )));
        }
    }
}

unsafe extern "C" fn initiate_authentication_finish(
    _listener: *mut ffi::PolkitAgentListener,
    result: *mut gio::ffi::GAsyncResult,
    error: *mut *mut glib::ffi::GError,
) -> glib::ffi::gboolean {
    unsafe { gio::ffi::g_task_propagate_boolean(result.cast(), error) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gio::prelude::*;
    use std::{ffi::CString, rc::Rc};

    type TestResult = Rc<RefCell<Option<Result<bool, glib::Error>>>>;

    unsafe extern "C" fn completed(
        source: *mut glib::gobject_ffi::GObject,
        result: *mut gio::ffi::GAsyncResult,
        user_data: glib::ffi::gpointer,
    ) {
        unsafe {
            let result_slot: Box<TestResult> = Box::from_raw(user_data.cast());
            let mut error = std::ptr::null_mut();
            let success = ffi::polkit_agent_listener_initiate_authentication_finish(
                source.cast(),
                result,
                &mut error,
            );
            let result = if error.is_null() {
                Ok(from_glib(success))
            } else {
                Err(from_glib_full(error))
            };
            *result_slot.borrow_mut() = Some(result);
        }
    }

    fn start_request(listener: &Listener, cancellable: &gio::Cancellable) -> TestResult {
        let details = polkit::Details::new();
        let identity = polkit::UnixUser::new(0);
        let action = CString::new("test.action").unwrap();
        let message = CString::new("Test").unwrap();
        let cookie = CString::new("test-cookie").unwrap();
        let result: TestResult = Rc::new(RefCell::new(None));
        unsafe {
            let identity_ptr: *mut polkit::ffi::PolkitIdentity = identity.to_glib_none().0;
            let identities = glib::ffi::g_list_append(std::ptr::null_mut(), identity_ptr.cast());
            ffi::polkit_agent_listener_initiate_authentication(
                listener.upcast_ref::<ListenerBase>().to_glib_none().0,
                action.as_ptr(),
                message.as_ptr(),
                std::ptr::null(),
                details.to_glib_none().0,
                cookie.as_ptr(),
                identities,
                cancellable.to_glib_none().0,
                Some(completed),
                Box::into_raw(Box::new(result.clone())).cast(),
            );
            glib::ffi::g_list_free(identities);
        }
        result
    }

    fn get_result(context: &glib::MainContext, result: TestResult) -> Result<bool, glib::Error> {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while result.borrow().is_none() {
            assert!(std::time::Instant::now() < deadline, "listener timed out");
            context.iteration(false);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        result.borrow_mut().take().unwrap()
    }

    #[test]
    fn listener_handles_null_icon_and_discards_late_success_after_cancellation() {
        let context = glib::MainContext::new();
        context
            .with_thread_default(|| {
                let pending = Rc::new(RefCell::new(None));
                let stored = pending.clone();
                let observed = Rc::new(RefCell::new(None));
                let observed_request = observed.clone();
                let listener = Listener::new(move |request, completion| {
                    *observed_request.borrow_mut() = Some(request);
                    *stored.borrow_mut() = Some(completion);
                });
                let cancellable = gio::Cancellable::new();
                let result = start_request(&listener, &cancellable);
                let request = observed.borrow_mut().take().unwrap();
                assert_eq!(request.action_id, "test.action");
                assert_eq!(request.icon_name, None);
                assert_eq!(request.identities.len(), 1);
                assert!(request.cancellable.is_some());
                cancellable.cancel();
                pending.borrow_mut().take().unwrap().finish(Ok(()));
                let error = get_result(&context, result).unwrap_err();
                assert!(error.matches(gio::IOErrorEnum::Cancelled));
            })
            .unwrap();
    }

    #[test]
    fn listener_propagates_errors_and_fails_if_handler_abandons_request() {
        let context = glib::MainContext::new();
        context
            .with_thread_default(|| {
                let failed = Listener::new(|_, completion| {
                    completion.finish(Err(glib::Error::new(
                        gio::IOErrorEnum::Failed,
                        "Test failure",
                    )));
                });
                let result = start_request(&failed, &gio::Cancellable::new());
                let error = get_result(&context, result).unwrap_err();
                assert!(error.matches(gio::IOErrorEnum::Failed));
                assert_eq!(error.message(), "Test failure");

                let abandoned = Listener::new(|_, _completion| {});
                let result = start_request(&abandoned, &gio::Cancellable::new());
                let error = get_result(&context, result).unwrap_err();
                assert!(error.matches(gio::IOErrorEnum::Failed));
            })
            .unwrap();
    }

    #[test]
    fn registration_rejects_invalid_object_paths_without_connecting() {
        let listener = Listener::new(|_, _| {});
        let subject = polkit::UnixSession::new("test-session");
        for path in ["not/a/path", "/bad-path", "/with\0nul"] {
            let error = match listener.register(&subject, path) {
                Ok(_) => panic!("invalid path was accepted"),
                Err(error) => error,
            };
            assert!(error.matches(gio::IOErrorEnum::InvalidArgument));
        }
    }
}
