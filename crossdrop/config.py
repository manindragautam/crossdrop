"""Configuration, AirDrop receiver flags, and pure-Python self-signed TLS certs."""

from __future__ import annotations

import datetime
import ipaddress
import random
import socket
import ssl
from dataclasses import dataclass, field
from pathlib import Path
from typing import Optional

from cryptography import x509
from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import rsa
from cryptography.x509.oid import NameOID


class AirDropReceiverFlags:
    """Bitmask advertised in the _airdrop._tcp.local. TXT `flags` record."""

    SUPPORTS_URL = 0x01
    SUPPORTS_DVZIP = 0x02
    SUPPORTS_PIPELINING = 0x04
    SUPPORTS_MIXED_TYPES = 0x08
    SUPPORTS_UNKNOWN1 = 0x10
    SUPPORTS_UNKNOWN2 = 0x20
    SUPPORTS_IRIS = 0x40
    SUPPORTS_DISCOVER_MAYBE = 0x80
    SUPPORTS_UNKNOWN3 = 0x100
    SUPPORTS_ASSET_BUNDLE = 0x200

    DEFAULT_MINIMAL = SUPPORTS_MIXED_TYPES | SUPPORTS_DISCOVER_MAYBE


def _default_service_id() -> str:
    return f"{random.randint(0, 0xFFFFFFFFFFFF):012x}"


@dataclass
class CrossDropConfig:
    host_name: str = field(default_factory=socket.gethostname)
    computer_name: str = field(default_factory=socket.gethostname)
    computer_model: str = "CrossDrop-PC"
    port: int = 8770
    service_id: str = field(default_factory=_default_service_id)
    flags: int = AirDropReceiverFlags.DEFAULT_MINIMAL
    data_dir: Path = field(default_factory=lambda: Path.home() / ".crossdrop")
    output_dir: Path = field(default_factory=lambda: Path.home() / "Downloads" / "CrossDrop")
    use_tls: bool = True
    auto_accept: bool = False
    record_data: Optional[bytes] = None

    @property
    def key_dir(self) -> Path:
        return self.data_dir / "keys"

    @property
    def cert_file(self) -> Path:
        return self.key_dir / "cert.pem"

    @property
    def key_file(self) -> Path:
        return self.key_dir / "key.pem"

    def ensure_tls_cert(self) -> tuple[Path, Path]:
        """Generate a self-signed RSA TLS certificate in pure Python if missing."""
        if self.cert_file.exists() and self.key_file.exists():
            return self.cert_file, self.key_file

        self.key_dir.mkdir(parents=True, exist_ok=True)
        key = rsa.generate_private_key(public_exponent=65537, key_size=2048)

        now = datetime.datetime.now(datetime.timezone.utc)
        subject = issuer = x509.Name(
            [x509.NameAttribute(NameOID.COMMON_NAME, self.computer_name)]
        )
        san_entries = [
            x509.DNSName(f"{self.host_name}.local"),
            x509.DNSName("localhost"),
            x509.IPAddress(ipaddress.ip_address("127.0.0.1")),
        ]
        cert = (
            x509.CertificateBuilder()
            .subject_name(subject)
            .issuer_name(issuer)
            .public_key(key.public_key())
            .serial_number(x509.random_serial_number())
            .not_valid_before(now - datetime.timedelta(minutes=5))
            .not_valid_after(now + datetime.timedelta(days=365))
            .add_extension(x509.SubjectAlternativeName(san_entries), critical=False)
            .sign(key, hashes.SHA256())
        )

        self.key_file.write_bytes(
            key.private_bytes(
                encoding=serialization.Encoding.PEM,
                format=serialization.PrivateFormat.TraditionalOpenSSL,
                encryption_algorithm=serialization.NoEncryption(),
            )
        )
        self.cert_file.write_bytes(cert.public_bytes(serialization.Encoding.PEM))
        return self.cert_file, self.key_file

    def build_server_ssl_context(self) -> ssl.SSLContext:
        cert_file, key_file = self.ensure_tls_cert()
        ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        ctx.minimum_version = ssl.TLSVersion.TLSv1_2
        ctx.load_cert_chain(certfile=str(cert_file), keyfile=str(key_file))
        ctx.verify_mode = ssl.CERT_NONE
        return ctx


def build_client_ssl_context() -> ssl.SSLContext:
    """Create a TLS context that accepts self-signed peer certificates."""
    ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
    ctx.check_hostname = False
    ctx.verify_mode = ssl.CERT_NONE
    return ctx
