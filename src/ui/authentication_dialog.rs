use std::{cell::RefCell, rc::Rc};

use gtk4::prelude::*;
use gtk4::{Align, Dialog, Entry, Image, InputPurpose, Label, Orientation, ResponseType};
use tokio::sync::oneshot;

use super::Prompt;

const STYLE: &str = include_str!("style.css");
const LOGO: &[u8] = include_bytes!("../../blackhill_auth/assets/BlackHill.png");

pub fn install_style() {
    let provider = gtk4::CssProvider::new();
    provider.connect_parsing_error(|_, _, error| eprintln!("BlackHill CSS error: {error}"));
    provider.load_from_data(STYLE);
    if let Some(display) = gtk4::gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    } else {
        eprintln!("Cannot apply BlackHill styling: no GTK display.");
    }
}

pub fn show(
    prompt: Prompt,
    response: oneshot::Sender<Option<String>>,
    cancellation: oneshot::Receiver<()>,
) {
    let (dialog, entry) = create_dialog(&prompt);
    connect_response(&dialog, entry.clone(), response);
    let weak_dialog = dialog.downgrade();
    glib::MainContext::default().spawn_local(async move {
        let _ = cancellation.await;
        if let Some(dialog) = weak_dialog.upgrade() {
            dialog.close();
        }
    });
    dialog.present();
    entry.grab_focus();
}

fn connect_response(dialog: &Dialog, entry: Entry, response: oneshot::Sender<Option<String>>) {
    let response = Rc::new(RefCell::new(Some(response)));
    let close_response = response.clone();
    let close_entry = entry.clone();
    dialog.connect_close_request(move |_| {
        close_entry.set_text("");
        if let Some(sender) = close_response.borrow_mut().take() {
            let _ = sender.send(None);
        }
        glib::Propagation::Proceed
    });
    dialog.connect_response(move |dialog, result| {
        let answer = (result == ResponseType::Ok).then(|| entry.text().to_string());
        entry.set_text("");
        if let Some(sender) = response.borrow_mut().take() {
            let _ = sender.send(answer);
        }
        dialog.close();
    });
}

fn create_dialog(prompt: &Prompt) -> (Dialog, Entry) {
    let dialog = Dialog::builder()
        .title("BlackHill Authentication")
        .modal(true)
        .default_width(480)
        .build();
    dialog.add_css_class("blackhill-auth");
    let content = dialog.content_area();
    content.set_orientation(Orientation::Vertical);
    content.set_spacing(12);
    content.set_margin_top(24);
    content.set_margin_bottom(24);
    content.set_margin_start(24);
    content.set_margin_end(24);

    match gtk4::gdk_pixbuf::Pixbuf::from_read(std::io::Cursor::new(LOGO)).and_then(|pixbuf| {
        pixbuf
            .scale_simple(100, 100, gtk4::gdk_pixbuf::InterpType::Hyper)
            .ok_or_else(|| {
                glib::Error::new(
                    gtk4::gdk_pixbuf::PixbufError::Failed,
                    "Failed to scale logo",
                )
            })
    }) {
        Ok(logo) => {
            let brand = gtk4::Box::new(Orientation::Horizontal, 0);
            brand.add_css_class("blackhill-brand");
            let image = Image::from_pixbuf(Some(&logo));
            image.set_halign(Align::Center);
            image.set_hexpand(true);
            brand.append(&image);
            content.append(&brand);
        }
        Err(error) => eprintln!("Could not load BlackHill logo: {error}"),
    }

    for (text, class) in [
        ("Authentication Required", "blackhill-title"),
        (prompt.message.as_str(), "blackhill-message"),
        (&format!("Action: {}", prompt.action), "blackhill-action"),
        (&format!("User: {}", prompt.user), "blackhill-user"),
        (&prompt.notice, "blackhill-notice"),
    ] {
        if !text.is_empty() {
            let label = Label::new(Some(text));
            label.add_css_class(class);
            label.set_wrap(true);
            label.set_xalign(0.0);
            label.set_selectable(true);
            content.append(&label);
        }
    }

    let label = Label::new(Some(&prompt.prompt));
    label.add_css_class("blackhill-prompt");
    label.set_halign(Align::Start);
    content.append(&label);
    let entry = Entry::new();
    entry.set_visibility(prompt.echo_on);
    if !prompt.echo_on {
        entry.set_input_purpose(InputPurpose::Password);
    }
    entry.set_activates_default(true);
    label.set_mnemonic_widget(Some(&entry));
    content.append(&entry);

    dialog
        .add_button("_Cancel", ResponseType::Cancel)
        .add_css_class("blackhill-cancel");
    dialog
        .add_button("_Authenticate", ResponseType::Ok)
        .add_css_class("blackhill-authenticate");
    dialog.set_default_response(ResponseType::Ok);
    (dialog, entry)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires a graphical display"]
    fn prompt_visibility_and_response() {
        gtk4::init().expect("GTK display required for this test");
        let errors = Rc::new(RefCell::new(Vec::new()));
        let css_errors = errors.clone();
        let provider = gtk4::CssProvider::new();
        provider.connect_parsing_error(move |_, _, error| {
            css_errors.borrow_mut().push(error.to_string());
        });
        provider.load_from_data(STYLE);
        assert!(
            errors.borrow().is_empty(),
            "Invalid CSS: {:?}",
            errors.borrow()
        );
        assert!(gtk4::gdk_pixbuf::Pixbuf::from_read(std::io::Cursor::new(LOGO)).is_ok());
        let mut prompt = Prompt {
            action: "example".into(),
            message: "Authenticate".into(),
            user: "user".into(),
            prompt: "Password:".into(),
            echo_on: false,
            notice: String::new(),
        };
        let (dialog, entry) = create_dialog(&prompt);
        assert!(dialog.has_css_class("blackhill-auth"));
        let brand = dialog.content_area().first_child().unwrap();
        assert!(brand.has_css_class("blackhill-brand"));
        assert!(brand.first_child().unwrap().is::<Image>());
        assert!(
            dialog
                .widget_for_response(ResponseType::Ok)
                .unwrap()
                .has_css_class("blackhill-authenticate")
        );
        assert!(!gtk4::prelude::EntryExt::is_visible(&entry));
        let (sender, receiver) = oneshot::channel();
        connect_response(&dialog, entry.clone(), sender);
        entry.set_text("test");
        dialog.response(ResponseType::Ok);
        assert_eq!(receiver.blocking_recv().unwrap().as_deref(), Some("test"));
        assert!(entry.text().is_empty());

        prompt.echo_on = true;
        let (dialog, entry) = create_dialog(&prompt);
        assert!(gtk4::prelude::EntryExt::is_visible(&entry));
        let (sender, receiver) = oneshot::channel();
        connect_response(&dialog, entry.clone(), sender);
        entry.set_text("discarded");
        dialog.response(ResponseType::Cancel);
        assert_eq!(receiver.blocking_recv().unwrap(), None);
        assert!(entry.text().is_empty());

        let (dialog, entry) = create_dialog(&prompt);
        let (sender, mut receiver) = oneshot::channel();
        connect_response(&dialog, entry, sender);
        dialog.present();
        dialog.close();
        assert_eq!(receiver.try_recv().unwrap(), None);

        let (sender, receiver) = crate::ui::channel();
        let shutdown = sender.clone();
        let worker = std::thread::spawn(move || {
            let runtime = tokio::runtime::Runtime::new().unwrap();
            let result = runtime.block_on(sender.prompt(prompt));
            shutdown.shutdown();
            result
        });
        glib::timeout_add_local(std::time::Duration::from_millis(50), || {
            for window in gtk4::Window::list_toplevels() {
                if window.is_visible()
                    && let Ok(dialog) = window.downcast::<Dialog>()
                {
                    dialog.response(ResponseType::Cancel);
                    return glib::ControlFlow::Break;
                }
            }
            glib::ControlFlow::Continue
        });
        receiver.run();
        assert_eq!(worker.join().unwrap().unwrap(), None);

        let (sender, receiver) = crate::ui::channel();
        let shutdown = sender.clone();
        let (cancel, cancelled) = oneshot::channel::<()>();
        let worker = std::thread::spawn(move || {
            let runtime = tokio::runtime::Runtime::new().unwrap();
            runtime.block_on(async move {
                let task = tokio::spawn(async move {
                    sender
                        .prompt(Prompt {
                            action: "example".into(),
                            message: "Authenticate".into(),
                            user: "user".into(),
                            prompt: "Password:".into(),
                            echo_on: false,
                            notice: String::new(),
                        })
                        .await
                });
                cancelled.await.unwrap();
                task.abort();
                assert!(task.await.unwrap_err().is_cancelled());
            });
        });
        let mut cancel = Some(cancel);
        let mut shown = false;
        glib::timeout_add_local(std::time::Duration::from_millis(50), move || {
            let visible = gtk4::Window::list_toplevels()
                .iter()
                .any(|window| window.is_visible());
            if visible && !shown {
                shown = true;
                cancel.take().unwrap().send(()).unwrap();
            } else if shown && !visible {
                shutdown.shutdown();
                return glib::ControlFlow::Break;
            }
            glib::ControlFlow::Continue
        });
        receiver.run();
        worker.join().unwrap();
    }
}
