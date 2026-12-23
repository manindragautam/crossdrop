//! Local Root CA and TLS certificate manager for opt-in HTTPS mode (Windows SChannel).
//!
//! Stores files in `%APPDATA%\crossdrop\`:
//! - `ca.cer`      Public DER-encoded Root CA certificate (safe to download on iPhone)
//! - `server.pfx`  Leaf TLS cert + private key for `<hostname>.local` (signed by local CA)
//! - `pfx.pass`    Random 16-hex password protecting `server.pfx`

use std::ffi::CString;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::ptr;

use native_tls::{Identity, TlsAcceptor};

use crate::security::generate_token;
use crate::win::{
    CloseHandle, ShellExecuteExA, WaitForSingleObject, DWORD, SEE_MASK_NOCLOSEPROCESS,
    SHELLEXECUTEINFOA, SW_HIDE,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn cert_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("crossdrop")
}

pub fn ca_cer_path() -> PathBuf {
    cert_dir().join("ca.cer")
}

pub fn server_pfx_path() -> PathBuf {
    cert_dir().join("server.pfx")
}

fn pfx_pass_path() -> PathBuf {
    cert_dir().join("pfx.pass")
}

pub fn https_opt_out_path() -> PathBuf {
    cert_dir().join("https_opt_out")
}

pub fn is_https_configured() -> bool {
    ca_cer_path().is_file() && server_pfx_path().is_file() && pfx_pass_path().is_file()
}

pub fn load_tls_acceptor() -> Option<TlsAcceptor> {
    let pfx_bytes = fs::read(server_pfx_path()).ok()?;
    let pass = fs::read_to_string(pfx_pass_path()).ok()?;
    let identity = Identity::from_pkcs12(&pfx_bytes, pass.trim()).ok()?;
    TlsAcceptor::new(identity).ok()
}

pub fn read_ca_cer() -> Option<Vec<u8>> {
    fs::read(ca_cer_path()).ok()
}

/// Generates a local Root CA + SAN leaf cert for `<hostname>.local`, exports `ca.cer` and `server.pfx`,
/// and trusts `ca.cer` in Windows LocalMachine\Root (triggers one UAC prompt).
pub fn generate_and_trust_local_ca(hostname: &str) -> Result<(), String> {
    let dir = cert_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Cannot create cert dir: {e}"))?;

    let ca_path = ca_cer_path();
    let pfx_path = server_pfx_path();
    let pass = generate_token();
    fs::write(pfx_pass_path(), &pass).map_err(|e| format!("Cannot save cert key: {e}"))?;

    let host_local = format!("{hostname}.local");
    let ca_str = ca_path.to_string_lossy().replace('\'', "''");
    let pfx_str = pfx_path.to_string_lossy().replace('\'', "''");

    let ps_script = format!(
        r#"
$ErrorActionPreference = 'Stop'
$ca = New-SelfSignedCertificate -Type Custom `
    -Subject 'CN=crossdrop Local CA' `
    -KeyUsage CertSign,CRLSign,DigitalSignature `
    -KeyUsageProperty Sign `
    -KeyExportPolicy Exportable `
    -HashAlgorithm SHA256 `
    -KeyLength 2048 `
    -CertStoreLocation 'Cert:\CurrentUser\My' `
    -NotAfter (Get-Date).AddYears(5) `
    -TextExtension @('2.5.29.19={{critical}}{{text}}CA=true')
Export-Certificate -Cert $ca -FilePath '{ca_str}' -Type CERT | Out-Null

$leaf = New-SelfSignedCertificate -Type Custom `
    -Subject 'CN={host_local}' `
    -Signer $ca `
    -KeyAlgorithm RSA `
    -KeyLength 2048 `
    -HashAlgorithm SHA256 `
    -KeyExportPolicy Exportable `
    -CertStoreLocation 'Cert:\CurrentUser\My' `
    -NotAfter (Get-Date).AddYears(2) `
    -TextExtension @(
        '2.5.29.37={{text}}1.3.6.1.5.5.7.3.1',
        '2.5.29.17={{text}}DNS={host_local}&DNS=localhost&IPAddress=127.0.0.1'
    )
$sec = ConvertTo-SecureString -String '{pass}' -Force -AsPlainText
Export-PfxCertificate -Cert $leaf -FilePath '{pfx_str}' -Password $sec | Out-Null
"#
    );

    let out = Command::new("powershell")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["-NoProfile", "-NonInteractive", "-Command", &ps_script])
        .output()
        .map_err(|e| format!("Failed to invoke PowerShell: {e}"))?;

    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("Certificate generation failed: {}", err.trim()));
    }

    // Trust the public Root CA on Windows (one-time UAC approval)
    let params = format!("/c certutil -addstore -f Root \"{}\"", ca_path.to_string_lossy());
    if let Ok(cparams) = CString::new(params) {
        let mut sei = SHELLEXECUTEINFOA {
            cbSize: core::mem::size_of::<SHELLEXECUTEINFOA>() as DWORD,
            fMask: SEE_MASK_NOCLOSEPROCESS,
            hwnd: ptr::null_mut(),
            lpVerb: c"runas".as_ptr(),
            lpFile: c"cmd.exe".as_ptr(),
            lpParameters: cparams.as_ptr(),
            lpDirectory: ptr::null(),
            nShow: SW_HIDE,
            hInstApp: ptr::null_mut(),
            lpIDList: ptr::null_mut(),
            lpClass: ptr::null(),
            hkeyClass: ptr::null_mut(),
            dwHotKey: 0,
            hIconOrMonitor: ptr::null_mut(),
            hProcess: ptr::null_mut(),
        };
        unsafe {
            if ShellExecuteExA(&mut sei) != 0 && !sei.hProcess.is_null() {
                WaitForSingleObject(sei.hProcess, 20_000);
                CloseHandle(sei.hProcess);
            }
        }
    }

    let _ = fs::remove_file(https_opt_out_path());
    Ok(())
}

/// Removes local HTTPS cert files so crossdrop reverts to plain HTTP on next launch.
pub fn disable_https() {
    let _ = fs::remove_file(server_pfx_path());
    let _ = fs::remove_file(ca_cer_path());
    let _ = fs::remove_file(pfx_pass_path());
    let _ = fs::write(https_opt_out_path(), "1");
}
