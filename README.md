# BlueZ Web

Web management for `bluetoothctl`: Rust (axum), PostgreSQL, live console, dashboard, dark and light themes.

<p align="center">
  <a href="https://raw.githubusercontent.com/licface15/images/refs/heads/main/bluez-web/001.png" target="_blank">
    <img src="https://raw.githubusercontent.com/licface15/images/refs/heads/main/bluez-web/001.png" width="500" alt="Screenshot 1">
  </a>
  <a href="https://raw.githubusercontent.com/licface15/images/refs/heads/main/bluez-web/002.png" target="_blank">
    <img src="https://raw.githubusercontent.com/licface15/images/refs/heads/main/bluez-web/002.png" width="500" alt="Screenshot 2">
  </a>
  <a href="https://raw.githubusercontent.com/licface15/images/refs/heads/main/bluez-web/003.png" target="_blank">
    <img src="https://raw.githubusercontent.com/licface15/images/refs/heads/main/bluez-web/003.png" width="500" alt="Screenshot 3">
  </a>
  <a href="https://raw.githubusercontent.com/licface15/images/refs/heads/main/bluez-web/004.png" target="_blank">
    <img src="https://raw.githubusercontent.com/licface15/images/refs/heads/main/bluez-web/004.png" width="500" alt="Screenshot 4">
  </a>
  <a href="https://raw.githubusercontent.com/licface15/images/refs/heads/main/bluez-web/005.png" target="_blank">
    <img src="https://raw.githubusercontent.com/licface15/images/refs/heads/main/bluez-web/005.png" width="500" alt="Screenshot 5">
  </a>
</p>

## Run
Nothing is built on your machine. You need Linux with `bluetoothd` running and Docker with Compose.

1. Copy `.env.example` to `.env`, then set `IMAGE` (lowercase owner/repo) and `ADMIN_PASSWORD`.
2. `docker compose up -d`
3. Open http://127.0.0.1:8080 and sign in as `admin`.

A private GHCR package requires `docker login ghcr.io` first.

## Single binary
Download `bluez-web-linux-amd64` or `bluez-web-linux-arm64` from the latest release. It is statically linked and includes the web UI and database schema. It needs `bluetoothctl`, `stdbuf` and a reachable PostgreSQL.

```bash
chmod +x bluez-web-linux-amd64
./bluez-web-linux-amd64   # reads .env from the current directory
```

`ADMIN_PASSWORD` only creates the first account. Change it later under **Settings**.

## Release
Every push to `main` publishes release `v0.1.<run number>`.
For a chosen version: **Actions > CI and Release > Run workflow**, enter a version such as `v0.1.0`. The workflow builds amd64 and arm64, pushes the image to GHCR and creates a GitHub release with archives and checksums. Pushing a `v*` tag does the same.

## Configuration
| Variable | Purpose |
|---|---|
| `DATABASE_URL` | PostgreSQL connection string (set by Compose) |
| `ADMIN_PASSWORD` | First-run admin password, 12+ characters |
| `BIND` | Listen address, default `127.0.0.1:8080` |
| `COOKIE_SECURE` | Set `true` behind HTTPS |

## Commands
The catalog in `src/catalog.txt` covers the main, advertise, monitor, scan, gatt, admin, player, endpoint, transport, mgmt and assistant menus. Availability depends on your BlueZ version and build: run `help` to compare. Edit the file and push to let the workflow rebuild.

## Security
Every signed-in user has full control of the Bluetooth stack, including commands that read or write files. Keep the server on localhost or behind a TLS reverse proxy or VPN. Run it as a dedicated user. `mgmt` commands usually need extra privileges (`CAP_NET_ADMIN`).

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md). License: MIT.

## 👤 Author
        
[Hadi Cahyadi](mailto:cumulus13@gmail.com)
    

[![Buy Me a Coffee](https://www.buymeacoffee.com/assets/img/custom_images/orange_img.png)](https://www.buymeacoffee.com/cumulus13)

[![Donate via Ko-fi](https://ko-fi.com/img/githubbutton_sm.svg)](https://ko-fi.com/cumulus13)
 
[Support me on Patreon](https://www.patreon.com/cumulus13)
