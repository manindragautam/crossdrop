"""Pluggable discovery & link-layer transport abstractions.

Windows 11 does not expose public third-party APIs for Wi-Fi Aware (NAN), even on
Wi-Fi 7 hardware like the Intel BE200. Separating the transport layer lets the same
AirDrop-compatible HTTPS/plist/cpio engine run over:
  - LAN (works today on Windows 11, macOS, Linux)
  - BLE discovery triggers (future adapter using WinRT / bleak)
  - Wi-Fi Aware / NAN (future companion adapter for Android WifiAwareManager or Linux opennan)
"""

from __future__ import annotations

import ipaddress
import socket
from abc import ABC, abstractmethod
from dataclasses import dataclass
from typing import Dict, List, Optional


@dataclass(frozen=True)
class TransportStatus:
    name: str
    available: bool
    detail: str


class TransportAdapter(ABC):
    """Contract for link-layer discovery and network binding."""

    @property
    @abstractmethod
    def name(self) -> str:
        """Short identifier (e.g., 'lan', 'nan', 'ble')."""

    @abstractmethod
    def probe(self) -> TransportStatus:
        """Report whether this transport is usable on the current OS/hardware."""

    @abstractmethod
    def bind_address(self) -> str:
        """Return the local IP address the HTTPS server should bind to."""

    def mdns_addresses(self) -> List[bytes]:
        """Return packed IP addresses to advertise in mDNS records."""
        ip = ipaddress.ip_address(self.bind_address())
        return [ip.packed]

    def txt_properties(self, flags: int) -> Dict[bytes, bytes]:
        """Return mDNS TXT record properties for _airdrop._tcp.local."""
        return {b"flags": str(flags).encode("utf-8")}


class LANTransport(TransportAdapter):
    """Standard local network (IPv4/IPv6) transport for development and testing."""

    def __init__(self, host: Optional[str] = None) -> None:
        self._host = host

    @property
    def name(self) -> str:
        return "lan"

    def probe(self) -> TransportStatus:
        return TransportStatus(
            name=self.name,
            available=True,
            detail=f"Ready on {self.bind_address()} (standard local network)",
        )

    def bind_address(self) -> str:
        if self._host:
            return self._host
        try:
            with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
                s.connect(("8.8.8.8", 80))
                return s.getsockname()[0]
        except OSError:
            return "127.0.0.1"


class WiFiAwareNANTransport(TransportAdapter):
    """Placeholder contract for Wi-Fi Aware (Neighbor Awareness Networking / NAN).

    Targets Android (`android.net.wifi.aware.WifiAwareManager`) and Linux (`opennan`).
    On Windows 11, no public Win32/WinRT API exposes NAN publish/subscribe or NDP.
    """

    @property
    def name(self) -> str:
        return "nan"

    def probe(self) -> TransportStatus:
        import sys

        if sys.platform == "win32":
            return TransportStatus(
                name=self.name,
                available=False,
                detail=(
                    "Windows 11 does not expose public Wi-Fi Aware / NAN APIs to "
                    "third-party apps (OS limitation, not hardware). Use --transport lan "
                    "on Windows, or run the NAN companion on Android/Linux."
                ),
            )
        return TransportStatus(
            name=self.name,
            available=False,
            detail="NAN backend not yet implemented for this platform.",
        )

    def bind_address(self) -> str:
        raise NotImplementedError("Wi-Fi Aware / NAN data path is not available on this host.")
