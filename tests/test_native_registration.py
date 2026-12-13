import os
from pathlib import Path
import signal
import subprocess
import tempfile
import unittest

import gi

gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib


AUTHORITY_XML = """
<node>
  <interface name="org.freedesktop.PolicyKit1.Authority">
    <method name="RegisterAuthenticationAgent">
      <arg type="(sa{sv})" direction="in"/>
      <arg type="s" direction="in"/>
      <arg type="s" direction="in"/>
    </method>
    <method name="RegisterAuthenticationAgentWithOptions">
      <arg type="(sa{sv})" direction="in"/>
      <arg type="s" direction="in"/>
      <arg type="s" direction="in"/>
      <arg type="a{sv}" direction="in"/>
    </method>
    <method name="UnregisterAuthenticationAgent">
      <arg type="(sa{sv})" direction="in"/>
      <arg type="s" direction="in"/>
    </method>
    <property name="BackendName" type="s" access="read"/>
    <property name="BackendVersion" type="s" access="read"/>
    <property name="BackendFeatures" type="u" access="read"/>
  </interface>
</node>
"""


class NativeRegistrationTest(unittest.TestCase):
    def test_registration_and_sigint_shutdown_on_private_bus(self):
        self.check_registration_and_shutdown(signal.SIGINT)

    def test_registration_and_sigterm_shutdown_on_private_bus(self):
        self.check_registration_and_shutdown(signal.SIGTERM)

    def check_registration_and_shutdown(self, shutdown_signal):
        project = Path(__file__).resolve().parents[1]
        binary = Path(os.environ.get(
            "BLACKHILL_TEST_AGENT_BINARY",
            project / "target/debug/blackhill-authenticator-agent",
        ))
        self.assertTrue(binary.is_file(), "Build the Rust binary before running this test")
        with tempfile.TemporaryDirectory(prefix="blackhill-dbus-") as directory:
            bus = subprocess.Popen(
                ["dbus-daemon", "--session", "--nofork", "--print-address=1",
                 f"--address=unix:path={directory}/bus"],
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                text=True,
            )
            agent = None
            connection = None
            try:
                address = bus.stdout.readline().strip()
                self.assertTrue(address.startswith("unix:"), "Private D-Bus failed to start")
                connection = Gio.DBusConnection.new_for_address_sync(
                    address,
                    Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT
                    | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION,
                    None,
                    None,
                )
                reply = connection.call_sync(
                    "org.freedesktop.DBus",
                    "/org/freedesktop/DBus",
                    "org.freedesktop.DBus",
                    "RequestName",
                    GLib.Variant("(su)", ("org.freedesktop.PolicyKit1", 0)),
                    GLib.VariantType.new("(u)"),
                    Gio.DBusCallFlags.NONE,
                    -1,
                    None,
                )
                self.assertEqual(reply.unpack()[0], 1)
                methods = []
                rejection = []
                loop = GLib.MainLoop()

                def on_method(_connection, sender, _path, _interface, method, args, invocation):
                    methods.append(method)
                    invocation.return_value(GLib.Variant("()", ()))
                    if method.startswith("RegisterAuthenticationAgent"):
                        object_path = args.unpack()[2]

                        def request_without_supported_identity():
                            parameters = GLib.Variant(
                                "(sssa{ss}sa(sa{sv}))",
                                ("test.action", "Test", "", {}, "test-cookie",
                                 [("unix-group", {"gid": GLib.Variant("u", 0)})]),
                            )

                            def finished(bus_connection, result):
                                try:
                                    bus_connection.call_finish(result)
                                except GLib.Error as error:
                                    rejection.append(error.message)
                                else:
                                    rejection.append("unexpected success")

                            connection.call(
                                sender, object_path,
                                "org.freedesktop.PolicyKit1.AuthenticationAgent",
                                "BeginAuthentication", parameters, None,
                                Gio.DBusCallFlags.NONE, 5000, None, finished,
                            )
                            return GLib.SOURCE_REMOVE

                        GLib.idle_add(request_without_supported_identity)

                def on_property(_connection, _sender, _path, _interface, name):
                    values = {
                        "BackendName": GLib.Variant("s", "test"),
                        "BackendVersion": GLib.Variant("s", "1"),
                        "BackendFeatures": GLib.Variant("u", 0),
                    }
                    return values[name]

                info = Gio.DBusNodeInfo.new_for_xml(AUTHORITY_XML).interfaces[0]
                registration = connection.register_object(
                    "/org/freedesktop/PolicyKit1/Authority", info, on_method, on_property, None
                )
                self.assertTrue(registration)
                environment = os.environ.copy()
                environment.update({
                    "DBUS_SYSTEM_BUS_ADDRESS": address,
                    "BLACKHILL_GTK_PROMPT": str(project / "blackhill_auth/gtk_prompt.py"),
                })
                agent = subprocess.Popen(
                    [str(binary)], env=environment, stdout=subprocess.PIPE,
                    stderr=subprocess.PIPE, text=True,
                )
                signalled = False

                def check_agent():
                    nonlocal signalled
                    if rejection and not signalled:
                        signalled = True
                        agent.send_signal(shutdown_signal)
                    if agent.poll() is not None:
                        loop.quit()
                        return GLib.SOURCE_REMOVE
                    return GLib.SOURCE_CONTINUE

                def timeout():
                    loop.quit()
                    return GLib.SOURCE_REMOVE

                watcher = GLib.timeout_add(20, check_agent)
                timer = GLib.timeout_add_seconds(10, timeout)
                loop.run()
                if GLib.MainContext.default().find_source_by_id(watcher):
                    GLib.source_remove(watcher)
                if GLib.MainContext.default().find_source_by_id(timer):
                    GLib.source_remove(timer)
                self.assertIsNotNone(agent.poll(), "Agent did not stop in time")
                stdout, stderr = agent.communicate()
                self.assertEqual(agent.returncode, 0, stderr)
                self.assertIn("registered using the native Polkit backend", stdout)
                self.assertIn("UnregisterAuthenticationAgent", methods)
                self.assertEqual(len(rejection), 1)
                self.assertIn("No supported Polkit identity", rejection[0])
            finally:
                if agent is not None and agent.poll() is None:
                    agent.kill()
                    agent.wait()
                if agent is not None:
                    agent.stdout.close()
                    agent.stderr.close()
                if connection is not None:
                    connection.close_sync(None)
                bus.terminate()
                bus.wait(timeout=5)
                bus.stdout.close()
                bus.stderr.close()


if __name__ == "__main__":
    unittest.main()
