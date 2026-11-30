use std::{collections::HashMap, future::Future};

use crate::ui::{Prompt, UiSender};
use zbus_polkit_agent::{
    Identity, UnixUser,
    agent_session::{Message, PolkitAgentSession, Response},
    server::Error,
};

pub struct BlackHillAgent {
    pub ui: Option<UiSender>,
}

trait AuthenticationSession {
    fn user_name(&self) -> &str;
    fn is_complete(&self) -> bool;
    fn succeeded(&self) -> bool;
    fn dispatch(&mut self) -> impl Future<Output = Result<Message, Error>> + Send;
    fn respond(&mut self, password: &str) -> Result<(), Error>;
    fn restart(&mut self) -> Result<(), Error>;
}

impl AuthenticationSession for PolkitAgentSession {
    fn user_name(&self) -> &str {
        PolkitAgentSession::user_name(self)
    }

    fn is_complete(&self) -> bool {
        PolkitAgentSession::is_complete(self)
    }

    fn succeeded(&self) -> bool {
        PolkitAgentSession::succeeded(self)
    }

    async fn dispatch(&mut self) -> Result<Message, Error> {
        Ok(self.async_dispatch().await?)
    }

    fn respond(&mut self, password: &str) -> Result<(), Error> {
        Ok(self.response(Response { password })?)
    }

    fn restart(&mut self) -> Result<(), Error> {
        Ok(PolkitAgentSession::restart(self)?)
    }
}

pub async fn authenticate(
    agent: &mut BlackHillAgent,
    action_id: &str,
    message: &str,
    _icon_name: &str,
    _details: HashMap<&str, &str>,
    cookie: &str,
    mut identities: Vec<Identity<'_>>,
) -> Result<(), Error> {
    println!();
    println!("=== BlackHill Auth ===");
    println!("Action: {action_id}");
    println!("Request: {message}");

    if identities.is_empty() {
        eprintln!("No authentication identity available.");
        return Err(Error::Failed);
    }

    let identity: UnixUser = identities.remove(0).try_into()?;

    let mut session = PolkitAgentSession::new(identity, cookie)?;
    let ui = agent.ui.clone();
    run_session(&mut session, action_id, message, move |prompt| {
        request_response(ui.clone(), prompt)
    })
    .await
}

async fn run_session<S, F, Fut>(
    session: &mut S,
    action_id: &str,
    message: &str,
    mut request_response: F,
) -> Result<(), Error>
where
    S: AuthenticationSession + Send,
    F: FnMut(Prompt) -> Fut + Send,
    Fut: Future<Output = Result<String, Error>> + Send,
{
    let mut attempts = 3;
    let mut notice = String::new();

    while attempts > 0 {
        while !session.is_complete() {
            let event = session.dispatch().await?;

            match event {
                Message::Request { prompt, echo_on } => {
                    let password = request_response(Prompt {
                        action: action_id.to_owned(),
                        message: message.to_owned(),
                        user: session.user_name().to_owned(),
                        prompt,
                        echo_on,
                        notice: std::mem::take(&mut notice),
                    })
                    .await?;
                    session.respond(&password)?;
                }
                Message::Error(text) | Message::Info(text) => {
                    if !notice.is_empty() {
                        notice.push('\n');
                    }
                    notice.push_str(text.trim_end());
                }
                Message::Complete(_) => {}
            }
        }

        if session.succeeded() {
            println!("Authentication successful.");
            return Ok(());
        }

        attempts -= 1;

        if attempts > 0 {
            eprintln!("Authentication failed. Try again.");
            if !notice.is_empty() {
                notice.push('\n');
            }
            notice.push_str("Authentication failed. Try again.");
            session.restart()?;
        }
    }

    Err(Error::Failed)
}

async fn request_response(ui: Option<UiSender>, prompt: Prompt) -> Result<String, Error> {
    if let Some(ui) = ui {
        return ui
            .prompt(prompt)
            .await
            .map_err(Error::FailedReason)?
            .ok_or(Error::Cancelled);
    }

    let label = format!("{} {} ", prompt.user, prompt.prompt);
    if !prompt.notice.is_empty() {
        eprintln!("{}", prompt.notice);
    }
    tokio::task::spawn_blocking(move || {
        if prompt.echo_on {
            use std::io::{self, Write};
            eprint!("{label}");
            io::stderr().flush()?;
            let mut input = String::new();
            if io::stdin().read_line(&mut input)? == 0 {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "terminal closed",
                ));
            }
            Ok(input.trim_end_matches(['\r', '\n']).to_owned())
        } else {
            rpassword::prompt_password(label)
        }
    })
    .await
    .map_err(|error| Error::FailedReason(error.to_string()))?
    .map_err(|error| Error::FailedReason(error.to_string()))
}

pub async fn cancel_authentication(
    _agent: &mut BlackHillAgent,
    _cookie: &str,
) -> Result<(), Error> {
    println!("Authentication cancelled.");

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    struct FakeSession {
        outcomes: Vec<bool>,
        attempt: usize,
        responses: usize,
        complete: bool,
        succeeded: bool,
    }

    impl FakeSession {
        fn new(outcomes: Vec<bool>) -> Self {
            Self {
                outcomes,
                attempt: 0,
                responses: 0,
                complete: false,
                succeeded: false,
            }
        }
    }

    impl AuthenticationSession for FakeSession {
        fn user_name(&self) -> &str {
            "test-user"
        }

        fn is_complete(&self) -> bool {
            self.complete
        }

        fn succeeded(&self) -> bool {
            self.succeeded
        }

        async fn dispatch(&mut self) -> Result<Message, Error> {
            if self.responses == self.attempt {
                Ok(Message::Request {
                    prompt: "Password:".into(),
                    echo_on: false,
                })
            } else {
                self.complete = true;
                self.succeeded = self.outcomes[self.attempt];
                Ok(Message::Complete(self.succeeded))
            }
        }

        fn respond(&mut self, _password: &str) -> Result<(), Error> {
            self.responses += 1;
            Ok(())
        }

        fn restart(&mut self) -> Result<(), Error> {
            self.attempt += 1;
            self.complete = false;
            Ok(())
        }
    }

    #[tokio::test]
    async fn fails_after_three_attempts_without_starting_a_fourth() {
        let mut session = FakeSession::new(vec![false, false, false, true]);
        let notices = Arc::new(Mutex::new(Vec::new()));
        let received = notices.clone();
        let result = run_session(&mut session, "test.action", "Test", move |prompt| {
            received.lock().unwrap().push(prompt.notice);
            async { Ok("test response".to_owned()) }
        })
        .await;

        assert!(matches!(result, Err(Error::Failed)));
        assert_eq!(session.responses, 3);
        assert_eq!(session.attempt, 2);
        let notices = notices.lock().unwrap();
        assert!(notices[0].is_empty());
        assert!(notices[1].contains("Authentication failed"));
        assert!(notices[2].contains("Authentication failed"));
    }

    #[tokio::test]
    async fn accepts_success_on_the_last_attempt() {
        let mut session = FakeSession::new(vec![false, false, true]);
        let result = run_session(&mut session, "test.action", "Test", |_| async {
            Ok("test response".to_owned())
        })
        .await;

        assert!(result.is_ok());
        assert_eq!(session.responses, 3);
        assert_eq!(session.attempt, 2);
    }

    #[tokio::test]
    async fn cancellation_does_not_retry() {
        let mut session = FakeSession::new(vec![false]);
        let result = run_session(&mut session, "test.action", "Test", |_| async {
            Err(Error::Cancelled)
        })
        .await;

        assert!(matches!(result, Err(Error::Cancelled)));
        assert_eq!(session.responses, 0);
        assert_eq!(session.attempt, 0);
    }
}
