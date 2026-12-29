use std::{cell::RefCell, collections::VecDeque, rc::Rc};

use blackhill_authenticator_agent::native_polkit::{AuthenticationRequest, Listener};
use gio::prelude::*;
use tokio::sync::{mpsc, oneshot};

use crate::ui::Prompt;

const OBJECT_PATH: &str = "/org/blackhill/PolicyKit1/AuthenticationAgent";
const MAX_ATTEMPTS: u8 = 3;
const MAX_PENDING_REQUESTS: usize = 8;

enum Event {
    Cancelled,
    Request(u8, String, bool),
    Notice(u8, String),
    Completed(u8, bool),
    Response(u8, Result<Option<String>, String>),
}

struct PromptTask {
    abort: tokio::task::AbortHandle,
    cancellation: Option<oneshot::Sender<()>>,
    finished: Option<oneshot::Receiver<Result<(), String>>>,
}

impl From<tokio::task::AbortHandle> for PromptTask {
    fn from(abort: tokio::task::AbortHandle) -> Self {
        Self {
            abort,
            cancellation: None,
            finished: None,
        }
    }
}

trait AuthenticationSession {
    fn initiate(&self);
    fn respond(&self, answer: &str);
    fn cancel(&self);
}

impl AuthenticationSession for polkit_agent::Session {
    fn initiate(&self) {
        polkit_agent::Session::initiate(self);
    }

    fn respond(&self, answer: &str) {
        self.response(answer);
    }

    fn cancel(&self) {
        polkit_agent::Session::cancel(self);
    }
}

struct RuntimeState {
    active: Option<(u64, gio::Cancellable)>,
    pending: VecDeque<(u64, gio::Cancellable, oneshot::Sender<()>)>,
    next_id: u64,
    shutting_down: bool,
}

impl RuntimeState {
    fn new() -> Self {
        Self {
            active: None,
            pending: VecDeque::new(),
            next_id: 0,
            shutting_down: false,
        }
    }

    fn admit(
        &mut self,
        cancellable: gio::Cancellable,
    ) -> Result<(u64, Option<oneshot::Receiver<()>>), glib::Error> {
        if self.shutting_down {
            return Err(failed("Authentication agent is shutting down"));
        }
        if cancellable.is_cancelled() {
            return Err(cancelled());
        }
        if self.active.is_some() && self.pending.len() >= MAX_PENDING_REQUESTS {
            return Err(failed("Authentication request queue is full"));
        }
        let id = self.next_id;
        self.next_id = self
            .next_id
            .checked_add(1)
            .ok_or_else(|| failed("Authentication request identifier exhausted"))?;
        if self.active.is_none() {
            self.active = Some((id, cancellable));
            Ok((id, None))
        } else {
            let (sender, receiver) = oneshot::channel();
            self.pending.push_back((id, cancellable, sender));
            Ok((id, Some(receiver)))
        }
    }

    fn finish(&mut self, id: u64) {
        if self
            .active
            .as_ref()
            .is_some_and(|(active, _)| *active == id)
        {
            self.active = None;
            if !self.shutting_down {
                while let Some((id, cancellable, sender)) = self.pending.pop_front() {
                    if sender.send(()).is_ok() {
                        self.active = Some((id, cancellable));
                        break;
                    }
                }
            }
        } else if let Some(position) = self
            .pending
            .iter()
            .position(|(pending, _, _)| *pending == id)
        {
            self.pending.remove(position);
        }
    }
}

async fn wait_for_turn(
    receiver: oneshot::Receiver<()>,
    cancellable: &gio::Cancellable,
) -> Result<(), glib::Error> {
    let (sender, mut cancelled_receiver) = mpsc::unbounded_channel();
    let handler = cancellable.connect_cancelled(move |_| {
        let _ = sender.send(());
    });
    let result = if cancellable.is_cancelled() {
        Err(cancelled())
    } else {
        tokio::select! {
            _ = cancelled_receiver.recv() => Err(cancelled()),
            result = receiver => {
                if cancellable.is_cancelled() {
                    Err(cancelled())
                } else {
                    result.map_err(|_| failed("Authentication queue stopped unexpectedly"))
                }
            }
        }
    };
    if let Some(handler) = handler {
        cancellable.disconnect_cancelled(handler);
    }
    result
}

pub fn run(
    runtime: &tokio::runtime::Runtime,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let script = crate::ui::prompt_path();
    let script = std::path::Path::new(&script);
    if !script.is_absolute() || !script.is_file() {
        return Err("BLACKHILL_GTK_PROMPT must name an existing absolute file".into());
    }
    let (mut interrupt, mut terminate) = {
        let _guard = runtime.enter();
        (
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::interrupt())?,
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?,
        )
    };
    let subject = polkit::UnixSession::new_for_process_sync(
        i32::try_from(std::process::id())?,
        gio::Cancellable::NONE,
    )?
    .ok_or("Could not determine the current Polkit session")?;
    let main_loop = glib::MainLoop::new(None, false);
    let state = Rc::new(RefCell::new(RuntimeState::new()));
    let handler_state = state.clone();
    let handler_loop = main_loop.clone();
    let handle = runtime.handle().clone();
    let listener = Listener::new(move |request, completion| {
        let Some(cancellable) = request.cancellable.clone() else {
            completion.finish(Err(failed("Polkit did not supply a cancellable")));
            return;
        };
        let (id, turn) = match handler_state.borrow_mut().admit(cancellable.clone()) {
            Ok(admission) => admission,
            Err(error) => {
                completion.finish(Err(error));
                return;
            }
        };
        let state = handler_state.clone();
        let main_loop = handler_loop.clone();
        let handle = handle.clone();
        glib::MainContext::default().spawn_local(async move {
            let result = match turn {
                Some(receiver) => wait_for_turn(receiver, &cancellable).await,
                None if cancellable.is_cancelled() => Err(cancelled()),
                None => Ok(()),
            };
            let result = match result {
                Ok(()) => authenticate(request, handle).await,
                Err(error) => Err(error),
            };
            completion.finish(result);
            let mut state = state.borrow_mut();
            state.finish(id);
            if state.shutting_down && state.active.is_none() && state.pending.is_empty() {
                main_loop.quit();
            }
        });
    });
    let _registration = listener.register(&subject, OBJECT_PATH)?;
    println!("BlackHill Auth registered using the native Polkit backend.");

    let (shutdown_sender, shutdown_receiver) = tokio::sync::oneshot::channel();
    runtime.spawn(async move {
        let result = tokio::select! {
            signal = interrupt.recv() => signal,
            signal = terminate.recv() => signal,
        }
        .ok_or_else(|| "Signal handler stopped unexpectedly".to_owned());
        let _ = shutdown_sender.send(result);
    });
    let shutdown_state = state.clone();
    let shutdown_loop = main_loop.clone();
    let shutdown_error = Rc::new(RefCell::new(None));
    let stored_error = shutdown_error.clone();
    glib::MainContext::default().spawn_local(async move {
        match shutdown_receiver.await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => *stored_error.borrow_mut() = Some(error),
            Err(error) => *stored_error.borrow_mut() = Some(error.to_string()),
        }
        let mut state = shutdown_state.borrow_mut();
        state.shutting_down = true;
        if let Some((_, cancellable)) = &state.active {
            cancellable.cancel();
        }
        for (_, cancellable, _) in &state.pending {
            cancellable.cancel();
        }
        if state.active.is_none() && state.pending.is_empty() {
            shutdown_loop.quit();
        }
    });
    main_loop.run();
    let error = shutdown_error.borrow_mut().take();
    if let Some(error) = error {
        return Err(error.into());
    }
    Ok(())
}

fn failed(message: &str) -> glib::Error {
    glib::Error::new(gio::IOErrorEnum::Failed, message)
}

fn cancelled() -> glib::Error {
    glib::Error::new(gio::IOErrorEnum::Cancelled, "Authentication cancelled")
}

async fn abort_prompt(prompt_task: &mut Option<PromptTask>) {
    if let Some(task) = prompt_task.take() {
        if let (Some(cancellation), Some(finished)) = (task.cancellation, task.finished) {
            let _ = cancellation.send(());
            match finished.await {
                Ok(Ok(())) => {}
                Ok(Err(error)) => eprintln!("Python GTK prompt failed while closing: {error}"),
                Err(_) => eprintln!("Python GTK prompt monitor stopped unexpectedly."),
            }
        } else {
            task.abort.abort();
            while !task.abort.is_finished() {
                glib::timeout_future(std::time::Duration::from_millis(5)).await;
            }
        }
    }
}

fn spawn_prompt<F, Fut>(
    runtime: &tokio::runtime::Handle,
    id: u8,
    events: &mpsc::UnboundedSender<Event>,
    start: F,
) -> PromptTask
where
    F: FnOnce(oneshot::Receiver<()>) -> Fut,
    Fut: std::future::Future<Output = Result<Option<String>, String>> + Send + 'static,
{
    let (cancellation, cancelled) = oneshot::channel();
    let (finished, finished_receiver) = oneshot::channel();
    let task = runtime.spawn(start(cancelled));
    let abort = task.abort_handle();
    let sender = events.clone();
    runtime.spawn(async move {
        let result = task
            .await
            .map_err(|error| error.to_string())
            .and_then(|value| value);
        let outcome = result.as_ref().map(|_| ()).map_err(Clone::clone);
        let _ = sender.send(Event::Response(id, result));
        let _ = finished.send(outcome);
    });
    PromptTask {
        abort,
        cancellation: Some(cancellation),
        finished: Some(finished_receiver),
    }
}

async fn stop_session<S: AuthenticationSession>(session: &S, prompt_task: &mut Option<PromptTask>) {
    abort_prompt(prompt_task).await;
    session.cancel();
}

fn start_session(
    identity: &polkit::Identity,
    cookie: &str,
    attempt: u8,
    events: &mpsc::UnboundedSender<Event>,
) -> polkit_agent::Session {
    let session = polkit_agent::Session::new(identity, cookie);
    let sender = events.clone();
    session.connect_request(move |_, prompt, echo_on| {
        let _ = sender.send(Event::Request(attempt, prompt.to_owned(), echo_on));
    });
    let sender = events.clone();
    session.connect_show_info(move |_, text| {
        let _ = sender.send(Event::Notice(attempt, text.to_owned()));
    });
    let sender = events.clone();
    session.connect_show_error(move |_, text| {
        let _ = sender.send(Event::Notice(attempt, text.to_owned()));
    });
    let sender = events.clone();
    session.connect_completed(move |_, success| {
        let _ = sender.send(Event::Completed(attempt, success));
    });
    session
}

async fn authenticate(
    request: AuthenticationRequest,
    runtime: tokio::runtime::Handle,
) -> Result<(), glib::Error> {
    let cancellable = request
        .cancellable
        .as_ref()
        .ok_or_else(|| failed("Missing cancellable"))?;
    let identity = request
        .identities
        .iter()
        .find(|identity| identity.is::<polkit::UnixUser>())
        .ok_or_else(|| failed("No supported Polkit identity"))?;
    let user = identity
        .clone()
        .downcast::<polkit::UnixUser>()
        .map_err(|_| failed("Invalid Polkit identity"))?
        .name()
        .ok_or_else(|| failed("Polkit identity has no user name"))?
        .to_string();
    conversation(
        &request,
        &user,
        cancellable,
        |attempt, events| start_session(identity, &request.cookie, attempt, events),
        |id, prompt, events| {
            spawn_prompt(&runtime, id, events, |cancelled| async move {
                crate::ui::python_prompt_cancellable(prompt, Some(cancelled)).await
            })
        },
    )
    .await
}

async fn conversation<S, MakeSession, ShowPrompt>(
    request: &AuthenticationRequest,
    user: &str,
    cancellable: &gio::Cancellable,
    mut make_session: MakeSession,
    mut show_prompt: ShowPrompt,
) -> Result<(), glib::Error>
where
    S: AuthenticationSession,
    MakeSession: FnMut(u8, &mpsc::UnboundedSender<Event>) -> S,
    ShowPrompt: FnMut(u8, Prompt, &mpsc::UnboundedSender<Event>) -> PromptTask,
{
    let (events, mut receiver) = mpsc::unbounded_channel();
    let cancellation_events = events.clone();
    let cancellation_handler = cancellable.connect_cancelled(move |_| {
        let _ = cancellation_events.send(Event::Cancelled);
    });
    if cancellable.is_cancelled() {
        if let Some(handler) = cancellation_handler {
            cancellable.disconnect_cancelled(handler);
        }
        return Err(cancelled());
    }
    let mut attempt = 1;
    let mut session = make_session(attempt, &events);
    let mut prompt_task: Option<PromptTask> = None;
    let mut answered = false;
    let mut notice = String::new();
    if cancellable.is_cancelled() {
        if let Some(handler) = cancellation_handler {
            cancellable.disconnect_cancelled(handler);
        }
        return Err(cancelled());
    }
    session.initiate();

    let result = loop {
        let Some(event) = receiver.recv().await else {
            stop_session(&session, &mut prompt_task).await;
            break Err(failed("Authentication event channel closed"));
        };
        if cancellable.is_cancelled() || matches!(event, Event::Cancelled) {
            stop_session(&session, &mut prompt_task).await;
            break Err(cancelled());
        }
        match event {
            Event::Request(id, prompt, echo_on) if id == attempt => {
                if prompt_task.is_some() {
                    stop_session(&session, &mut prompt_task).await;
                    break Err(failed("Overlapping authentication prompts"));
                }
                let prompt = Prompt {
                    action: request.action_id.clone(),
                    message: request.message.clone(),
                    user: user.to_owned(),
                    prompt,
                    echo_on,
                    notice: std::mem::take(&mut notice),
                };
                prompt_task = Some(show_prompt(id, prompt, &events));
            }
            Event::Notice(id, text) if id == attempt => {
                if !notice.is_empty() {
                    notice.push('\n');
                }
                notice.push_str(text.trim_end());
            }
            Event::Response(id, response) if id == attempt => {
                prompt_task = None;
                match response {
                    Ok(Some(answer)) => {
                        answered = true;
                        session.respond(&answer);
                    }
                    Ok(None) => {
                        stop_session(&session, &mut prompt_task).await;
                        break Err(cancelled());
                    }
                    Err(error) => {
                        stop_session(&session, &mut prompt_task).await;
                        break Err(failed(&format!("Authentication UI failed: {error}")));
                    }
                }
            }
            Event::Completed(id, success) if id == attempt => {
                if success {
                    break Ok(());
                }
                if !answered || attempt == MAX_ATTEMPTS {
                    break Err(failed("Authentication failed"));
                }
                abort_prompt(&mut prompt_task).await;
                attempt += 1;
                answered = false;
                if !notice.is_empty() {
                    notice.push('\n');
                }
                notice.push_str("Authentication failed. Try again.");
                session = make_session(attempt, &events);
                if cancellable.is_cancelled() {
                    break Err(cancelled());
                }
                session.initiate();
            }
            _ => {}
        }
    };
    abort_prompt(&mut prompt_task).await;
    if let Some(handler) = cancellation_handler {
        cancellable.disconnect_cancelled(handler);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use glib::translate::*;
    use polkit_agent::ffi;
    use std::{cell::Cell, ffi::CString, rc::Rc};

    #[derive(Default)]
    struct Observed {
        started: Cell<u8>,
        cancelled: Cell<u8>,
        responses: Cell<u8>,
    }

    struct FakeSession {
        attempt: u8,
        events: mpsc::UnboundedSender<Event>,
        observed: Rc<Observed>,
        success: bool,
    }

    impl AuthenticationSession for FakeSession {
        fn initiate(&self) {
            self.observed.started.set(self.observed.started.get() + 1);
            self.events
                .send(Event::Request(self.attempt, "Password:".into(), false))
                .unwrap();
        }

        fn respond(&self, _answer: &str) {
            self.observed
                .responses
                .set(self.observed.responses.get() + 1);
            self.events
                .send(Event::Completed(self.attempt, self.success))
                .unwrap();
        }

        fn cancel(&self) {
            self.observed
                .cancelled
                .set(self.observed.cancelled.get() + 1);
        }
    }

    fn request(cancellable: &gio::Cancellable) -> AuthenticationRequest {
        AuthenticationRequest {
            action_id: "test.action".into(),
            message: "Test".into(),
            icon_name: None,
            details: polkit::Details::new(),
            cookie: "test-cookie".into(),
            identities: vec![],
            cancellable: Some(cancellable.clone()),
        }
    }

    #[test]
    fn queued_requests_are_served_in_order_and_cancel_independently() {
        let context = glib::MainContext::new();
        let mut state = RuntimeState::new();
        let (first, turn) = state.admit(gio::Cancellable::new()).unwrap();
        assert!(turn.is_none());
        let cancelled_request = gio::Cancellable::new();
        let (second, turn) = state.admit(cancelled_request.clone()).unwrap();
        let cancelled_turn = turn.unwrap();
        let (third, turn) = state.admit(gio::Cancellable::new()).unwrap();
        let mut third_turn = turn.unwrap();
        let (fourth, turn) = state.admit(gio::Cancellable::new()).unwrap();
        let mut fourth_turn = turn.unwrap();

        cancelled_request.cancel();
        let error = context
            .block_on(wait_for_turn(cancelled_turn, &cancelled_request))
            .unwrap_err();
        assert!(error.matches(gio::IOErrorEnum::Cancelled));
        state.finish(second);
        assert!(matches!(
            third_turn.try_recv(),
            Err(oneshot::error::TryRecvError::Empty)
        ));
        state.finish(first);
        assert_eq!(third_turn.try_recv(), Ok(()));
        assert!(matches!(
            fourth_turn.try_recv(),
            Err(oneshot::error::TryRecvError::Empty)
        ));
        state.finish(third);
        assert_eq!(fourth_turn.try_recv(), Ok(()));
        state.finish(fourth);
        assert!(state.active.is_none());
        assert!(state.pending.is_empty());
    }

    #[test]
    fn queue_rejects_overflow_and_accepts_after_cancellation() {
        let mut state = RuntimeState::new();
        state.admit(gio::Cancellable::new()).unwrap();
        let mut pending = Vec::new();
        for _ in 0..MAX_PENDING_REQUESTS {
            let cancellable = gio::Cancellable::new();
            let (id, turn) = state.admit(cancellable.clone()).unwrap();
            pending.push((id, cancellable, turn.unwrap()));
        }
        let error = state.admit(gio::Cancellable::new()).unwrap_err();
        assert!(error.matches(gio::IOErrorEnum::Failed));
        assert_eq!(error.message(), "Authentication request queue is full");
        pending[0].1.cancel();
        state.finish(pending[0].0);
        assert!(state.admit(gio::Cancellable::new()).is_ok());
    }

    #[test]
    fn cancelled_request_is_not_started_after_receiving_its_turn() {
        let context = glib::MainContext::new();
        let mut state = RuntimeState::new();
        let (first, _) = state.admit(gio::Cancellable::new()).unwrap();
        let cancellable = gio::Cancellable::new();
        let (second, turn) = state.admit(cancellable.clone()).unwrap();
        state.finish(first);
        cancellable.cancel();
        let error = context
            .block_on(wait_for_turn(turn.unwrap(), &cancellable))
            .unwrap_err();
        assert!(error.matches(gio::IOErrorEnum::Cancelled));
        state.finish(second);
        assert!(state.active.is_none());
    }

    #[test]
    fn cancellation_wakes_a_request_waiting_for_its_turn() {
        let context = glib::MainContext::new();
        let cancellable = gio::Cancellable::new();
        let (_sender, receiver) = oneshot::channel();
        context.block_on(async {
            let waiting = wait_for_turn(receiver, &cancellable);
            tokio::pin!(waiting);
            tokio::select! {
                result = &mut waiting => panic!("request completed before cancellation: {result:?}"),
                _ = glib::timeout_future(std::time::Duration::from_millis(10)) => {}
            }
            cancellable.cancel();
            let error = waiting.await.unwrap_err();
            assert!(error.matches(gio::IOErrorEnum::Cancelled));
        });
    }

    #[test]
    fn shutdown_does_not_start_pending_requests() {
        let mut state = RuntimeState::new();
        let (first, _) = state.admit(gio::Cancellable::new()).unwrap();
        let (second, turn) = state.admit(gio::Cancellable::new()).unwrap();
        let mut turn = turn.unwrap();
        state.shutting_down = true;
        state.finish(first);
        assert!(matches!(
            turn.try_recv(),
            Err(oneshot::error::TryRecvError::Empty)
        ));
        assert!(state.admit(gio::Cancellable::new()).is_err());
        state.finish(second);
        assert!(state.active.is_none());
        assert!(state.pending.is_empty());
    }

    #[test]
    fn polkit_cancellation_aborts_prompt_and_never_responds() {
        let context = glib::MainContext::new();
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let cancellable = gio::Cancellable::new();
        let request = request(&cancellable);
        let observed = Rc::new(Observed::default());
        let session_state = observed.clone();
        let saw_prompt = Rc::new(Cell::new(false));
        let prompt_seen = saw_prompt.clone();
        let task_handle = Rc::new(RefCell::new(None));
        let stored_handle = task_handle.clone();
        let result = context.block_on(conversation(
            &request,
            "test-user",
            &cancellable,
            move |attempt, events| FakeSession {
                attempt,
                events: events.clone(),
                observed: session_state.clone(),
                success: false,
            },
            |id, _prompt, events| {
                prompt_seen.set(true);
                events
                    .send(Event::Response(id, Ok(Some("late response".into()))))
                    .unwrap();
                cancellable.cancel();
                let handle = runtime.spawn(std::future::pending::<()>()).abort_handle();
                *stored_handle.borrow_mut() = Some(handle.clone());
                handle.into()
            },
        ));
        assert!(result.unwrap_err().matches(gio::IOErrorEnum::Cancelled));
        assert!(saw_prompt.get());
        assert_eq!(observed.started.get(), 1);
        assert_eq!(observed.cancelled.get(), 1);
        assert_eq!(observed.responses.get(), 0);
        let handle = task_handle.borrow_mut().take().unwrap();
        runtime.block_on(async {
            tokio::time::timeout(std::time::Duration::from_secs(2), async {
                while !handle.is_finished() {
                    tokio::task::yield_now().await;
                }
            })
            .await
            .expect("prompt task was not aborted");
        });
    }

    #[test]
    fn failed_authentication_stops_after_three_attempts() {
        let context = glib::MainContext::new();
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let cancellable = gio::Cancellable::new();
        let request = request(&cancellable);
        let observed = Rc::new(Observed::default());
        let session_state = observed.clone();
        let result = context.block_on(conversation(
            &request,
            "test-user",
            &cancellable,
            move |attempt, events| FakeSession {
                attempt,
                events: events.clone(),
                observed: session_state.clone(),
                success: false,
            },
            |id, _prompt, events| {
                events
                    .send(Event::Response(id, Ok(Some("test response".into()))))
                    .unwrap();
                runtime.spawn(async {}).abort_handle().into()
            },
        ));
        assert!(result.unwrap_err().matches(gio::IOErrorEnum::Failed));
        assert_eq!(observed.started.get(), 3);
        assert_eq!(observed.responses.get(), 3);
        assert_eq!(observed.cancelled.get(), 0);
    }

    #[test]
    fn user_cancellation_closes_session_without_retry() {
        let context = glib::MainContext::new();
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let cancellable = gio::Cancellable::new();
        let request = request(&cancellable);
        let observed = Rc::new(Observed::default());
        let session_state = observed.clone();
        let result = context.block_on(conversation(
            &request,
            "test-user",
            &cancellable,
            move |attempt, events| FakeSession {
                attempt,
                events: events.clone(),
                observed: session_state.clone(),
                success: false,
            },
            |id, _prompt, events| {
                events.send(Event::Response(id, Ok(None))).unwrap();
                runtime.spawn(async {}).abort_handle().into()
            },
        ));
        assert!(result.unwrap_err().matches(gio::IOErrorEnum::Cancelled));
        assert_eq!(observed.started.get(), 1);
        assert_eq!(observed.cancelled.get(), 1);
        assert_eq!(observed.responses.get(), 0);
    }

    #[test]
    fn cancellation_at_retry_prompt_does_not_send_another_response() {
        let context = glib::MainContext::new();
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let cancellable = gio::Cancellable::new();
        let request = request(&cancellable);
        let observed = Rc::new(Observed::default());
        let session_state = observed.clone();
        let result = context.block_on(conversation(
            &request,
            "test-user",
            &cancellable,
            move |attempt, events| FakeSession {
                attempt,
                events: events.clone(),
                observed: session_state.clone(),
                success: false,
            },
            |id, _prompt, events| {
                let answer = (id == 1).then(|| "incorrect response".to_owned());
                events.send(Event::Response(id, Ok(answer))).unwrap();
                runtime.spawn(async {}).abort_handle().into()
            },
        ));
        assert!(result.unwrap_err().matches(gio::IOErrorEnum::Cancelled));
        assert_eq!(observed.started.get(), 2);
        assert_eq!(observed.responses.get(), 1);
        assert_eq!(observed.cancelled.get(), 1);
    }

    #[test]
    fn cancellation_at_second_prompt_stops_multi_step_session() {
        struct TwoPromptSession {
            events: mpsc::UnboundedSender<Event>,
            observed: Rc<Observed>,
        }

        impl AuthenticationSession for TwoPromptSession {
            fn initiate(&self) {
                self.observed.started.set(self.observed.started.get() + 1);
                self.events
                    .send(Event::Request(1, "First prompt".into(), false))
                    .unwrap();
            }

            fn respond(&self, _answer: &str) {
                self.observed
                    .responses
                    .set(self.observed.responses.get() + 1);
                self.events
                    .send(Event::Request(1, "Second prompt".into(), false))
                    .unwrap();
            }

            fn cancel(&self) {
                self.observed
                    .cancelled
                    .set(self.observed.cancelled.get() + 1);
            }
        }

        let context = glib::MainContext::new();
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let cancellable = gio::Cancellable::new();
        let request = request(&cancellable);
        let observed = Rc::new(Observed::default());
        let session_state = observed.clone();
        let prompts = Cell::new(0);
        let result = context.block_on(conversation(
            &request,
            "test-user",
            &cancellable,
            move |_attempt, events| TwoPromptSession {
                events: events.clone(),
                observed: session_state.clone(),
            },
            |id, _prompt, events| {
                prompts.set(prompts.get() + 1);
                let answer = (prompts.get() == 1).then(|| "first response".to_owned());
                events.send(Event::Response(id, Ok(answer))).unwrap();
                runtime.spawn(async {}).abort_handle().into()
            },
        ));
        assert!(result.unwrap_err().matches(gio::IOErrorEnum::Cancelled));
        assert_eq!(prompts.get(), 2);
        assert_eq!(observed.started.get(), 1);
        assert_eq!(observed.responses.get(), 1);
        assert_eq!(observed.cancelled.get(), 1);
    }

    #[test]
    fn successful_authentication_completes_without_retry() {
        let context = glib::MainContext::new();
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let cancellable = gio::Cancellable::new();
        let request = request(&cancellable);
        let observed = Rc::new(Observed::default());
        let session_state = observed.clone();
        let result = context.block_on(conversation(
            &request,
            "test-user",
            &cancellable,
            move |attempt, events| FakeSession {
                attempt,
                events: events.clone(),
                observed: session_state.clone(),
                success: true,
            },
            |id, _prompt, events| {
                events
                    .send(Event::Response(id, Ok(Some("test response".into()))))
                    .unwrap();
                runtime.spawn(async {}).abort_handle().into()
            },
        ));
        assert!(result.is_ok());
        assert_eq!(observed.started.get(), 1);
        assert_eq!(observed.responses.get(), 1);
        assert_eq!(observed.cancelled.get(), 0);
    }

    #[test]
    fn already_cancelled_request_never_starts_session() {
        let context = glib::MainContext::new();
        let cancellable = gio::Cancellable::new();
        cancellable.cancel();
        let request = request(&cancellable);
        let result = context.block_on(conversation(
            &request,
            "test-user",
            &cancellable,
            |_, _| -> FakeSession { panic!("session must not start") },
            |_, _, _| panic!("prompt must not appear"),
        ));
        assert!(result.unwrap_err().matches(gio::IOErrorEnum::Cancelled));
    }

    #[test]
    fn cancellation_during_session_creation_does_not_start_helper() {
        let context = glib::MainContext::new();
        let cancellable = gio::Cancellable::new();
        let request = request(&cancellable);
        let observed = Rc::new(Observed::default());
        let session_state = observed.clone();
        let result = context.block_on(conversation(
            &request,
            "test-user",
            &cancellable,
            |attempt, events| {
                cancellable.cancel();
                FakeSession {
                    attempt,
                    events: events.clone(),
                    observed: session_state.clone(),
                    success: false,
                }
            },
            |_, _, _| panic!("prompt must not appear"),
        ));
        assert!(result.unwrap_err().matches(gio::IOErrorEnum::Cancelled));
        assert_eq!(observed.started.get(), 0);
    }

    #[test]
    fn cancellation_during_retry_does_not_start_another_helper() {
        let context = glib::MainContext::new();
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let cancellable = gio::Cancellable::new();
        let request = request(&cancellable);
        let observed = Rc::new(Observed::default());
        let session_state = observed.clone();
        let result = context.block_on(conversation(
            &request,
            "test-user",
            &cancellable,
            |attempt, events| {
                if attempt == 2 {
                    cancellable.cancel();
                }
                FakeSession {
                    attempt,
                    events: events.clone(),
                    observed: session_state.clone(),
                    success: false,
                }
            },
            |id, _prompt, events| {
                events
                    .send(Event::Response(id, Ok(Some("test response".into()))))
                    .unwrap();
                runtime.spawn(async {}).abort_handle().into()
            },
        ));
        assert!(result.unwrap_err().matches(gio::IOErrorEnum::Cancelled));
        assert_eq!(observed.started.get(), 1);
        assert_eq!(observed.responses.get(), 1);
    }

    #[test]
    fn native_listener_cancellation_reaches_conversation() {
        unsafe extern "C" fn completed(
            source: *mut glib::gobject_ffi::GObject,
            result: *mut gio::ffi::GAsyncResult,
            user_data: glib::ffi::gpointer,
        ) {
            unsafe {
                let sender: Box<tokio::sync::oneshot::Sender<Result<bool, glib::Error>>> =
                    Box::from_raw(user_data.cast());
                let mut error = std::ptr::null_mut();
                let value = ffi::polkit_agent_listener_initiate_authentication_finish(
                    source.cast(),
                    result,
                    &mut error,
                );
                let result = if error.is_null() {
                    Ok(from_glib(value))
                } else {
                    Err(from_glib_full(error))
                };
                let _ = sender.send(result);
            }
        }

        let context = glib::MainContext::new();
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let observed = Rc::new(Observed::default());
        let handler_state = observed.clone();
        let handler_context = context.clone();
        let handle = runtime.handle().clone();
        context
            .with_thread_default(|| {
                let listener = Listener::new(move |request, completion| {
                    let state = handler_state.clone();
                    let handle = handle.clone();
                    handler_context.spawn_local(async move {
                        let cancellable = request.cancellable.as_ref().unwrap();
                        let result = conversation(
                            &request,
                            "test-user",
                            cancellable,
                            move |attempt, events| FakeSession {
                                attempt,
                                events: events.clone(),
                                observed: state.clone(),
                                success: false,
                            },
                            |id, _prompt, events| {
                                cancellable.cancel();
                                events
                                    .send(Event::Response(id, Ok(Some("late response".into()))))
                                    .unwrap();
                                handle.spawn(std::future::pending::<()>()).abort_handle().into()
                            },
                        )
                        .await;
                        completion.finish(result);
                    });
                });
                let cancellable = gio::Cancellable::new();
                let identity = polkit::UnixUser::new(0);
                let details = polkit::Details::new();
                let action = CString::new("test.action").unwrap();
                let message = CString::new("Test").unwrap();
                let cookie = CString::new("test-cookie").unwrap();
                let (sender, receiver) =
                    tokio::sync::oneshot::channel::<Result<bool, glib::Error>>();
                unsafe {
                    let identity_ptr: *mut polkit::ffi::PolkitIdentity = identity.to_glib_none().0;
                    let identities =
                        glib::ffi::g_list_append(std::ptr::null_mut(), identity_ptr.cast());
                    ffi::polkit_agent_listener_initiate_authentication(
                        listener.upcast_ref::<blackhill_authenticator_agent::native_polkit::ListenerBase>().to_glib_none().0,
                        action.as_ptr(),
                        message.as_ptr(),
                        std::ptr::null(),
                        details.to_glib_none().0,
                        cookie.as_ptr(),
                        identities,
                        cancellable.to_glib_none().0,
                        Some(completed),
                        Box::into_raw(Box::new(sender)).cast(),
                    );
                    glib::ffi::g_list_free(identities);
                }
                let result = context.block_on(receiver).unwrap();
                assert!(result.unwrap_err().matches(gio::IOErrorEnum::Cancelled));
                assert_eq!(observed.started.get(), 1);
                assert_eq!(observed.cancelled.get(), 1);
                assert_eq!(observed.responses.get(), 0);
            })
            .unwrap();
    }

    #[test]
    #[ignore = "requires an X11 display, xwininfo and Python GTK4"]
    fn polkit_cancellation_closes_python_dialog() {
        let context = glib::MainContext::new();
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let cancellable = gio::Cancellable::new();
        let controller_cancellable = cancellable.clone();
        let controller = std::thread::spawn(move || {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while std::time::Instant::now() < deadline {
                let output = std::process::Command::new("xwininfo")
                    .args(["-root", "-tree"])
                    .output()
                    .expect("xwininfo failed");
                assert!(output.status.success());
                let windows = String::from_utf8_lossy(&output.stdout);
                if windows.contains("\"BlackHill Authentication\"")
                    || windows.contains("\"Autenticación de BlackHill\"")
                {
                    controller_cancellable.cancel();
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            controller_cancellable.cancel();
            panic!("Python dialog did not appear");
        });
        let request = request(&cancellable);
        let observed = Rc::new(Observed::default());
        let session_state = observed.clone();
        let script =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("blackhill_auth/gtk_prompt.py");
        let result = context.block_on(conversation(
            &request,
            "test-user",
            &cancellable,
            move |attempt, events| FakeSession {
                attempt,
                events: events.clone(),
                observed: session_state.clone(),
                success: false,
            },
            |id, prompt, events| {
                let script = script.clone();
                spawn_prompt(runtime.handle(), id, events, |cancelled| async move {
                    crate::ui::python_prompt_at_with_cancellation(prompt, &script, Some(cancelled))
                        .await
                })
            },
        ));
        controller.join().unwrap();
        assert!(result.unwrap_err().matches(gio::IOErrorEnum::Cancelled));
        assert_eq!(observed.cancelled.get(), 1);
        assert_eq!(observed.responses.get(), 0);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            let output = std::process::Command::new("xwininfo")
                .args(["-root", "-tree"])
                .output()
                .expect("xwininfo failed");
            assert!(output.status.success());
            let windows = String::from_utf8_lossy(&output.stdout);
            if !windows.contains("\"BlackHill Authentication\"")
                && !windows.contains("\"Autenticación de BlackHill\"")
            {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "Python dialog remained open"
            );
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
}
