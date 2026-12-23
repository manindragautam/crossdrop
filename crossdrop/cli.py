"""Command-line interface for crossdrop."""

from __future__ import annotations

import argparse
import http.client
import logging
import sys
from pathlib import Path
from typing import List, Optional

from .config import CrossDropConfig, build_client_ssl_context
from .cpio import build_cpio_bytes
from .protocol import (
    AskSummary,
    build_ask_request,
    build_discover_request,
    decode_plist,
)
from .server import CrossDropServer
from .transport import LANTransport, WiFiAwareNANTransport


def _prompt_accept(summary: AskSummary) -> bool:
    files = ", ".join(summary.file_names) if summary.file_names else "(unknown files)"
    try:
        answer = input(
            f"Accept {files} from {summary.sender_name} ({summary.sender_model})? [y/N]: "
        ).strip().lower()
    except EOFError:
        return False
    return answer in ("y", "yes")


def _cmd_info(_args: argparse.Namespace) -> int:
    print("crossdrop transport probe:")
    for adapter in (LANTransport(), WiFiAwareNANTransport()):
        status = adapter.probe()
        state = "OK" if status.available else "UNAVAILABLE"
        print(f"  [{state}] {status.name}: {status.detail}")
    return 0


def _cmd_receive(args: argparse.Namespace) -> int:
    if args.transport == "nan":
        status = WiFiAwareNANTransport().probe()
        print(f"Error: {status.detail}", file=sys.stderr)
        return 1

    transport = LANTransport(host=args.host)
    config = CrossDropConfig(
        port=args.port,
        computer_name=args.name or CrossDropConfig().computer_name,
        output_dir=Path(args.output),
        use_tls=not args.no_tls,
        auto_accept=args.auto_accept,
    )
    server = CrossDropServer(
        config=config,
        transport=transport,
        ask_callback=_prompt_accept,
        enable_mdns=not args.no_mdns,
    )
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        print("\nStopping crossdrop receiver...")
    finally:
        server.stop()
    return 0


def _cmd_send(args: argparse.Namespace) -> int:
    files = [Path(f) for f in args.files]
    missing = [str(f) for f in files if not f.exists() or not f.is_file()]
    if missing:
        print(f"File(s) not found: {', '.join(missing)}", file=sys.stderr)
        return 1

    host, port = args.target, args.port
    if ":" in host and not host.startswith("["):
        host, port_str = host.rsplit(":", 1)
        port = int(port_str)

    if args.no_tls:
        conn: http.client.HTTPConnection = http.client.HTTPConnection(host, port, timeout=15)
    else:
        conn = http.client.HTTPSConnection(
            host, port, timeout=15, context=build_client_ssl_context()
        )

    try:
        # 1. /Discover
        conn.request("POST", "/Discover", body=build_discover_request())
        resp = conn.getresponse()
        disc_data = decode_plist(resp.read())
        print(
            f"Discovered: {disc_data.get('ReceiverComputerName', host)} "
            f"({disc_data.get('ReceiverModelName', 'unknown')}) [HTTP {resp.status}]"
        )
        if resp.status != 200:
            return 1

        # 2. /Ask
        cfg = CrossDropConfig()
        ask_body = build_ask_request(
            sender_computer_name=cfg.computer_name,
            sender_model_name=cfg.computer_model,
            sender_id=cfg.service_id,
            files=files,
        )
        conn.request("POST", "/Ask", body=ask_body)
        resp = conn.getresponse()
        resp.read()
        if resp.status != 200:
            print(f"Receiver declined /Ask [HTTP {resp.status}]", file=sys.stderr)
            return 1

        # 3. /Upload
        archive = build_cpio_bytes(files, compress=True)
        conn.request(
            "POST",
            "/Upload",
            body=archive,
            headers={"Content-Type": "application/x-cpio"},
        )
        resp = conn.getresponse()
        resp.read()
        if resp.status != 200:
            print(f"Upload failed [HTTP {resp.status}]", file=sys.stderr)
            return 1
        print(f"Sent {len(files)} file(s) ({len(archive)} bytes compressed).")
        return 0
    finally:
        conn.close()


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="crossdrop",
        description="AirDrop-compatible protocol engine with pluggable transports.",
    )
    parser.add_argument("-v", "--verbose", action="store_true", help="Enable debug logging")
    sub = parser.add_subparsers(dest="command", required=True)

    p_info = sub.add_parser("info", help="Probe available link-layer transports")
    p_info.set_defaults(func=_cmd_info)

    p_recv = sub.add_parser("receive", help="Start AirDrop-compatible receiver server")
    p_recv.add_argument("--transport", choices=["lan", "nan"], default="lan")
    p_recv.add_argument("--host", default=None, help="Bind IP address (default: auto)")
    p_recv.add_argument("--port", type=int, default=8770, help="Listen port (default: 8770)")
    p_recv.add_argument("--name", default=None, help="Display name advertised to senders")
    p_recv.add_argument(
        "--output",
        default=str(Path.home() / "Downloads" / "CrossDrop"),
        help="Directory to save received files",
    )
    p_recv.add_argument("--auto-accept", action="store_true", help="Accept incoming files without prompting")
    p_recv.add_argument("--no-tls", action="store_true", help="Disable TLS (debug only)")
    p_recv.add_argument("--no-mdns", action="store_true", help="Disable mDNS advertisement")
    p_recv.set_defaults(func=_cmd_receive)

    p_send = sub.add_parser("send", help="Send file(s) to a crossdrop/AirDrop receiver")
    p_send.add_argument("target", help="Target host or host:port")
    p_send.add_argument("--port", type=int, default=8770, help="Target port (default: 8770)")
    p_send.add_argument("--no-tls", action="store_true", help="Disable TLS (debug only)")
    p_send.add_argument("files", nargs="+", help="File path(s) to send")
    p_send.set_defaults(func=_cmd_send)

    return parser


def main(argv: Optional[List[str]] = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    logging.basicConfig(
        level=logging.DEBUG if args.verbose else logging.INFO,
        format="%(levelname)s: %(message)s",
    )
    return int(args.func(args))
