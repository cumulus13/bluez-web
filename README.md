# BlueZ Web

Web management for `bluetoothctl`: Rust (axum), PostgreSQL, live console, dashboard, dark and light themes.

## Requirements
Linux with BlueZ (`bluetoothd` running), `stdbuf` (coreutils), Rust stable, PostgreSQL 13+.

## Quick start
```bash
docker compose up -d
cp .env.example .env      # set ADMIN_PASSWORD
set -a; . ./.env; set +a
cargo run --release
```
Open http://127.0.0.1:8080 and sign in as `admin`.

## Configuration
| Variable | Purpose |
|---|---|
| `DATABASE_URL` | PostgreSQL connection string (required) |
| `ADMIN_PASSWORD` | First-run admin password, 12+ characters |
| `BIND` | Listen address, default `127.0.0.1:8080` |
| `COOKIE_SECURE` | Set `true` behind HTTPS |

## Commands
The catalog in `src/catalog.txt` covers the main, advertise, monitor, scan, gatt, admin, player, endpoint, transport, mgmt and assistant menus. Availability depends on your BlueZ version and build: run `help` to compare. Edit the file and rebuild to add commands.

## Security
Every signed-in user has full control of the Bluetooth stack, including commands that read or write files. Keep the server on localhost or behind a TLS reverse proxy or VPN. Run it as a dedicated user. `mgmt` commands usually need extra privileges (`CAP_NET_ADMIN`).

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md). License: MIT.

## 👤 Author
        
[Hadi Cahyadi](mailto:cumulus13@gmail.com)
    

[![Buy Me a Coffee](https://www.buymeacoffee.com/assets/img/custom_images/orange_img.png)](https://www.buymeacoffee.com/cumulus13)

[![Donate via Ko-fi](https://ko-fi.com/img/githubbutton_sm.svg)](https://ko-fi.com/cumulus13)
 
[Support me on Patreon](https://www.patreon.com/cumulus13)