# Build & Windows Installer Guide

## Prerequisites

- **Windows 10/11 x64**
- **Node.js** + `npm`
- **Rust toolchain** (`cargo`, `rustc` targeting `x86_64-pc-windows-msvc`)
- **WebView2 Runtime** (preinstalled on Windows 11)

Install frontend dependencies once (or after `package.json` changes):

```powershell
npm install
```

---

## 1. Pre-Build Verification

Run these from the repository root (`D:\Development\SeeSeeTV`) after updating source code:

```powershell
npm run check
cargo test --manifest-path src-tauri/Cargo.toml
```

---

## 2. Development Build (Hot Reload)

Runs Vite (`http://localhost:1420`) and launches the debug Tauri desktop window:

```powershell
npm run tauri dev
```

---

## 3. Release Build & NSIS Installer

Compiles the production frontend (`npm run build`), builds the optimized Rust binary (`opt-level = "s"`, `lto = true`, `strip = true`), and packages the Windows x64 NSIS installer:

```powershell
npm run tauri build
```

### Outputs

- **Executable:** `src-tauri\target\release\seeseetv.exe`
- **NSIS Installer:** `src-tauri\target\release\bundle\nsis\SeeSeeTV_<version>_x64-setup.exe`

*(Version is read from `src-tauri/tauri.conf.json`, currently `0.1.0` -> `SeeSeeTV_0.1.0_x64-setup.exe`.)*

---

## 4. Version Bump Before a New Release

Update the `"version"` field in both:

1. `package.json`
2. `src-tauri/tauri.conf.json`
3. `src-tauri/Cargo.toml`

Then run `npm run tauri build`.

---

## 5. Optional: Authenticode Code Signing

`src-tauri/tauri.conf.json` invokes `scripts/sign-windows.ps1` automatically during `npm run tauri build`.

- If no signing environment variables are set, signing is skipped cleanly.
- To sign binaries and the installer with a `.pfx` certificate:

```powershell
$env:WINDOWS_SIGN_CERT_PATH = "C:\path\to\cert.pfx"
$env:WINDOWS_SIGN_CERT_PASSWORD = "<password>"
npm run tauri build
```

Or using a Windows certificate store thumbprint:

```powershell
$env:WINDOWS_SIGN_THUMBPRINT = "<sha1-thumbprint>"
npm run tauri build
```

---

## 6. Optional: Signed Auto-Updater Release Build

1. Generate an Ed25519 keypair once (keep the private key secret):

```powershell
npx tauri signer generate -w "$env:USERPROFILE\.tauri\seeseetv.key"
```

2. Build with the public key, private signing key, and `src-tauri/tauri.release.conf.json` (`createUpdaterArtifacts: true`):

```powershell
$env:SEESEETV_UPDATER_PUBKEY = "<your-ed25519-public-key>"
$env:TAURI_SIGNING_PRIVATE_KEY = Get-Content -Raw "$env:USERPROFILE\.tauri\seeseetv.key"
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = "<key-password-if-set>"
npm run tauri build -- --config src-tauri/tauri.release.conf.json
```

This generates the `.sig` signature file alongside `SeeSeeTV_<version>_x64-setup.exe` for GitHub Releases (`latest.json`).
