"""GTK4 prompt launched by the Rust authentication agent."""

import json
import sys
from pathlib import Path

import gi

gi.require_version("Gtk", "4.0")
gi.require_version("Gdk", "4.0")
from gi.repository import Gdk, GdkPixbuf, GLib, Gtk


TEXT = {
    "en": {
        "title": "BlackHill Authentication",
        "heading": "Authentication Required",
        "action": "Action: {action}",
        "user": "User: {user}",
        "cancel": "_Cancel",
        "authenticate": "_Authenticate",
    },
    "es": {
        "title": "Autenticación de BlackHill",
        "heading": "Autenticación requerida",
        "action": "Acción: {action}",
        "user": "Usuario: {user}",
        "cancel": "_Cancelar",
        "authenticate": "_Autenticar",
    },
}


def interface_text(languages):
    for language in languages:
        code = language.split(".", 1)[0].split("@", 1)[0].replace("-", "_").split("_", 1)[0]
        if code.lower() in TEXT:
            return TEXT[code.lower()]
        if code in ("C", "POSIX"):
            break
    return TEXT["en"]


def create_dialog(prompt, complete):
    strings = interface_text(GLib.get_language_names())
    dialog = Gtk.Dialog(title=strings["title"], modal=True, default_width=480)
    dialog.add_css_class("blackhill-auth")
    content = dialog.get_content_area()
    content.set_orientation(Gtk.Orientation.VERTICAL)
    content.set_spacing(12)
    for setter in (
        content.set_margin_top,
        content.set_margin_bottom,
        content.set_margin_start,
        content.set_margin_end,
    ):
        setter(24)

    logo = Path(__file__).resolve().parent / "assets" / "BlackHill.png"
    if logo.is_file():
        brand = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL)
        brand.add_css_class("blackhill-brand")
        pixbuf = GdkPixbuf.Pixbuf.new_from_file_at_scale(str(logo), 100, 100, True)
        image = Gtk.Image.new_from_pixbuf(pixbuf)
        image.set_hexpand(True)
        brand.append(image)
        content.append(brand)
    else:
        print(f"BlackHill logo not found: {logo}", file=sys.stderr)

    for text, css_class in (
        (strings["heading"], "blackhill-title"),
        (prompt["message"], "blackhill-message"),
        (strings["action"].format(action=prompt["action"]), "blackhill-action"),
        (strings["user"].format(user=prompt["user"]), "blackhill-user"),
        (prompt["notice"], "blackhill-notice"),
    ):
        if text:
            label = Gtk.Label(label=text, xalign=0, wrap=True, selectable=True)
            label.add_css_class(css_class)
            content.append(label)

    label = Gtk.Label(label=prompt["prompt"], xalign=0, wrap=True)
    label.add_css_class("blackhill-prompt")
    content.append(label)
    entry = Gtk.Entry()
    entry.set_visibility(prompt["echo_on"])
    entry.update_property([Gtk.AccessibleProperty.LABEL], [prompt["prompt"]])
    if not prompt["echo_on"]:
        entry.set_input_purpose(Gtk.InputPurpose.PASSWORD)
    entry.set_activates_default(True)
    label.set_mnemonic_widget(entry)
    content.append(entry)
    dialog.add_button(strings["cancel"], Gtk.ResponseType.CANCEL).add_css_class("blackhill-cancel")
    dialog.add_button(strings["authenticate"], Gtk.ResponseType.OK).add_css_class(
        "blackhill-authenticate"
    )
    dialog.set_default_response(Gtk.ResponseType.OK)

    finished = False

    def finish(response):
        nonlocal finished
        if finished:
            return
        finished = True
        answer = entry.get_text() if response == Gtk.ResponseType.OK else None
        entry.set_text("")
        dialog.destroy()
        complete(answer)

    dialog.connect("response", lambda _dialog, response: finish(response))
    dialog.connect("close-request", lambda _dialog: (finish(Gtk.ResponseType.CANCEL), True)[1])
    return dialog, entry


def main():
    prompt = json.load(sys.stdin)
    if not Gtk.init_check():
        raise RuntimeError("GTK4 could not initialize a display")
    provider = Gtk.CssProvider()
    provider.connect("parsing-error", lambda _provider, _section, error: print(error, file=sys.stderr))
    css = Path(__file__).resolve().parent / "assets" / "style.css"
    provider.load_from_data(css.read_bytes())
    display = Gdk.Display.get_default()
    if display is None:
        raise RuntimeError("GTK4 display is unavailable")
    Gtk.StyleContext.add_provider_for_display(display, provider, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)
    loop = GLib.MainLoop()

    def complete(answer):
        print(json.dumps(answer), flush=True)
        loop.quit()

    dialog, entry = create_dialog(prompt, complete)
    dialog.present()
    entry.grab_focus()
    loop.run()
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (OSError, ValueError, KeyError, TypeError, RuntimeError) as error:
        print(f"Python GTK4 prompt failed: {error}", file=sys.stderr)
        raise SystemExit(1)
