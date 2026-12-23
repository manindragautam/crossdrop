"""AirDrop-compatible HTTPS server and mDNS service advertiser."""

from __future__ import annotations

import logging
import socket
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from typing import Callable, Optional

from .config import CrossDropConfig
from .cpio import extract_cpio_bytes
from .protocol import (
    AskSummary,
    build_ask_response,
    build_discover_response,
    parse_ask_request,
)
from .transport import LANTransport, TransportAdapter

logger = logging.getLogger(__name__)

AIRDROP_SERVICE_TYPE = "_airdrop._tcp.local."


def _read_chunked_body(rfile) -> bytes:
    """Read an HTTP/1.1 Transfer-Encoding: chunked request body."""
    chunks: list[bytes] = []
    while True:
        size_line = rfile.readline().strip()
        if not size_line:
            continue
        # Ignore optional chunk extensions after ';'
        chunk_size = int(size_line.split(b";", 1)[0], 16)
        if chunk_size == 0:
            # Consume trailing headers/blank line
            while rfile.readline().strip():
                pass
            break
        chunks.append(rfile.read(chunk_size))
        rfile.readline()  # trailing CRLF
    return b"".join(chunks)


def _make_handler(
    config: CrossDropConfig,
    ask_callback: Optional[Callable[[AskSummary], bool]] = None,
) -> type[BaseHTTPRequestHandler]:
    class CrossDropRequestHandler(BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"

        def _send_bytes(self, status: int, body: bytes = b"", content_type: Optional[str] = None) -> None:
            self.send_response(status)
            if content_type:
                self.send_header("Content-Type", content_type)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            if body:
                self.wfile.write(body)

        def _read_body(self) -> bytes:
            te = self.headers.get("Transfer-Encoding", "").lower()
            if te == "chunked":
                return _read_chunked_body(self.rfile)
            length_str = self.headers.get("Content-Length", "0")
            length = int(length_str) if length_str.isdigit() else 0
            return self.rfile.read(length) if length > 0 else b""

        def do_HEAD(self) -> None:
            self._send_bytes(200, b"", "text/html")

        def do_GET(self) -> None:
            self._send_bytes(200, b"crossdrop\n", "text/plain; charset=utf-8")

        def do_POST(self) -> None:
            if self.path == "/Discover":
                self._handle_discover()
            elif self.path == "/Ask":
                self._handle_ask()
            elif self.path == "/Upload":
                self._handle_upload()
            else:
                self._send_bytes(404)

        def _handle_discover(self) -> None:
            _ = self._read_body()
            response = build_discover_response(
                computer_name=config.computer_name,
                model_name=config.computer_model,
                record_data=config.record_data,
            )
            self._send_bytes(200, response, "application/octet-stream")

        def _handle_ask(self) -> None:
            raw = self._read_body()
            summary = parse_ask_request(raw)
            logger.info(
                "Incoming /Ask from %s (%s): %s",
                summary.sender_name,
                summary.sender_model,
                ", ".join(summary.file_names) or "(no files listed)",
            )

            accepted = True
            if not config.auto_accept and ask_callback is not None:
                accepted = ask_callback(summary)

            if not accepted:
                logger.info("Transfer declined by user")
                self._send_bytes(401)
                return

            response = build_ask_response(
                computer_name=config.computer_name,
                model_name=config.computer_model,
            )
            self._send_bytes(200, response, "application/octet-stream")

        def _handle_upload(self) -> None:
            ctype = self.headers.get("Content-Type", "").split(";", 1)[0].strip().lower()
            if ctype != "application/x-cpio":
                logger.warning("Rejected /Upload with Content-Type=%r", ctype)
                self._send_bytes(406, b"", "application/x-cpio")
                return

            if self.headers.get("Expect", "").lower() == "100-continue":
                self.send_response_only(100)
                self.end_headers()

            start = time.monotonic()
            payload = self._read_body()
            if not payload:
                self._send_bytes(400)
                return

            try:
                extracted = extract_cpio_bytes(payload, config.output_dir)
            except Exception as exc:
                logger.exception("Failed to extract cpio payload: %s", exc)
                self._send_bytes(400)
                return

            elapsed = max(time.monotonic() - start, 1e-6)
            mb = len(payload) / (1024 * 1024)
            logger.info(
                "Received %d file(s) (%.2f MB in %.2fs, %.2f MB/s) -> %s",
                len(extracted),
                mb,
                elapsed,
                mb / elapsed,
                config.output_dir,
            )
            for p in extracted:
                logger.info("  saved: %s", p)

            self.send_response(200)
            self.send_header("Content-Length", "0")
            self.send_header("Connection", "close")
            self.end_headers()

        def log_message(self, format: str, *args) -> None:
            logger.debug("%s - %s", self.client_address[0], format % args)

    return CrossDropRequestHandler


class CrossDropServer:
    """Hosts the AirDrop-compatible HTTPS endpoints and advertises via mDNS."""

    def __init__(
        self,
        config: CrossDropConfig,
        transport: Optional[TransportAdapter] = None,
        ask_callback: Optional[Callable[[AskSummary], bool]] = None,
        enable_mdns: bool = True,
    ) -> None:
        self.config = config
        self.transport = transport or LANTransport()
        self.enable_mdns = enable_mdns
        self._ask_callback = ask_callback
        self._zeroconf = None
        self._service_info = None
        self._thread: Optional[threading.Thread] = None

        handler_cls = _make_handler(self.config, ask_callback=self._ask_callback)
        bind_ip = self.transport.bind_address()
        self.bind_ip = bind_ip
        self.httpd = self._create_httpd(bind_ip, handler_cls)

    def _create_httpd(self, bind_ip: str, handler_cls: type[BaseHTTPRequestHandler]) -> ThreadingHTTPServer:
        httpd = ThreadingHTTPServer((bind_ip, self.config.port), handler_cls)
        self.config.port = httpd.server_address[1]
        if self.config.use_tls:
            ssl_ctx = self.config.build_server_ssl_context()
            httpd.socket = ssl_ctx.wrap_socket(httpd.socket, server_side=True)
        return httpd

    def start_mdns(self) -> None:
        if not self.enable_mdns:
            return
        from zeroconf import ServiceInfo, Zeroconf

        server_fqdn = f"{self.config.host_name}.local."
        service_name = f"{self.config.service_id}.{AIRDROP_SERVICE_TYPE}"
        properties = self.transport.txt_properties(self.config.flags)
        addresses = [socket.inet_aton(self.bind_ip)] if ":" not in self.bind_ip else self.transport.mdns_addresses()

        self._zeroconf = Zeroconf(interfaces=[self.bind_ip])
        self._service_info = ServiceInfo(
            AIRDROP_SERVICE_TYPE,
            service_name,
            port=self.config.port,
            properties=properties,
            server=server_fqdn,
            addresses=addresses,
        )
        logger.info(
            "Advertising %s on %s:%d (flags=0x%x)",
            service_name,
            self.bind_ip,
            self.config.port,
            self.config.flags,
        )
        self._zeroconf.register_service(self._service_info)

    def serve_forever(self) -> None:
        self.start_mdns()
        scheme = "https" if self.config.use_tls else "http"
        logger.info(
            "crossdrop receiver listening on %s://%s:%d (output: %s)",
            scheme,
            self.bind_ip,
            self.config.port,
            self.config.output_dir,
        )
        self.httpd.serve_forever()

    def start_in_thread(self) -> threading.Thread:
        self._thread = threading.Thread(target=self.serve_forever, daemon=True)
        self._thread.start()
        return self._thread

    def stop(self) -> None:
        if self._zeroconf is not None:
            try:
                self._zeroconf.unregister_all_services()
                self._zeroconf.close()
            finally:
                self._zeroconf = None
        self.httpd.shutdown()
        self.httpd.server_close()
