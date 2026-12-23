"""End-to-end tests for crossdrop (cpio, plist, HTTPS /Discover /Ask /Upload)."""

from __future__ import annotations

import http.client
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

from crossdrop.config import CrossDropConfig, build_client_ssl_context
from crossdrop.cpio import build_cpio_bytes, extract_cpio_bytes
from crossdrop.protocol import (
    build_ask_request,
    build_discover_request,
    decode_plist,
)
from crossdrop.server import CrossDropServer
from crossdrop.transport import LANTransport, WiFiAwareNANTransport


class TestCpio(unittest.TestCase):
    def test_roundtrip_gzip(self) -> None:
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            src = root / "hello.txt"
            src.write_bytes(b"hello crossdrop\n")
            archive = build_cpio_bytes([src], compress=True)
            out_dir = root / "out"
            extracted = extract_cpio_bytes(archive, out_dir)
            self.assertEqual(len(extracted), 1)
            self.assertEqual(extracted[0].name, "hello.txt")
            self.assertEqual(extracted[0].read_bytes(), b"hello crossdrop\n")

    def test_rejects_path_traversal(self) -> None:
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            # Construct a minimal newc entry named '../evil.txt'
            name = b"../evil.txt\x00"
            data = b"boom"
            header = (
                f"070701"
                f"{1:08x}{0o100644:08x}{0:08x}{0:08x}{1:08x}{0:08x}{len(data):08x}"
                f"{0:08x}{0:08x}{0:08x}{0:08x}{len(name):08x}{0:08x}"
            ).encode("ascii")
            pad = (4 - ((110 + len(name)) % 4)) % 4
            evil = header + name + (b"\x00" * pad) + data
            with self.assertRaises(ValueError):
                extract_cpio_bytes(evil, root / "safe")


class TestTransportProbe(unittest.TestCase):
    def test_lan_available(self) -> None:
        status = LANTransport("127.0.0.1").probe()
        self.assertTrue(status.available)

    def test_nan_reports_status(self) -> None:
        status = WiFiAwareNANTransport().probe()
        self.assertIsInstance(status.detail, str)
        self.assertTrue(len(status.detail) > 0)


class TestHttpsProtocol(unittest.TestCase):
    def test_discover_ask_upload_tls(self) -> None:
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            src = root / "sample.txt"
            src.write_bytes(b"AirDrop payload over TLS!")

            config = CrossDropConfig(
                computer_name="TestPC",
                computer_model="CrossDrop-Test",
                port=0,
                data_dir=root / "data",
                output_dir=root / "received",
                use_tls=True,
                auto_accept=True,
            )
            server = CrossDropServer(
                config=config,
                transport=LANTransport("127.0.0.1"),
                enable_mdns=False,
            )
            server.start_in_thread()
            try:
                conn = http.client.HTTPSConnection(
                    "127.0.0.1",
                    config.port,
                    timeout=10,
                    context=build_client_ssl_context(),
                )
                try:
                    # /Discover
                    conn.request("POST", "/Discover", body=build_discover_request())
                    r1 = conn.getresponse()
                    self.assertEqual(r1.status, 200)
                    disc = decode_plist(r1.read())
                    self.assertEqual(disc["ReceiverComputerName"], "TestPC")
                    self.assertIn("ReceiverMediaCapabilities", disc)

                    # /Ask
                    ask_body = build_ask_request("MacBook", "Mac15,3", "abc123", [src])
                    conn.request("POST", "/Ask", body=ask_body)
                    r2 = conn.getresponse()
                    self.assertEqual(r2.status, 200)
                    ask_resp = decode_plist(r2.read())
                    self.assertEqual(ask_resp["ReceiverComputerName"], "TestPC")

                    # /Upload (chunked transfer encoding, matching Apple clients)
                    archive = build_cpio_bytes([src], compress=True)
                    chunked = f"{len(archive):x}\r\n".encode("ascii") + archive + b"\r\n0\r\n\r\n"
                    conn.request(
                        "POST",
                        "/Upload",
                        body=chunked,
                        headers={
                            "Content-Type": "application/x-cpio",
                            "Transfer-Encoding": "chunked",
                        },
                    )
                    r3 = conn.getresponse()
                    r3.read()
                    self.assertEqual(r3.status, 200)
                finally:
                    conn.close()

                saved = config.output_dir / "sample.txt"
                self.assertTrue(saved.exists())
                self.assertEqual(saved.read_bytes(), b"AirDrop payload over TLS!")
            finally:
                server.stop()


if __name__ == "__main__":
    unittest.main()
