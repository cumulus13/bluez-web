# Architecture

```mermaid
flowchart LR
  B[Browser] -->|REST| A[axum server]
  A -->|SSE output| B
  A --> P[(PostgreSQL)]
  A -->|stdin/stdout| C[bluetoothctl]
  C -->|D-Bus| D[bluetoothd]
  D --> H[Bluetooth adapter]
```

## Command flow
```mermaid
sequenceDiagram
  participant U as Browser
  participant S as Server
  participant C as bluetoothctl
  U->>S: POST /api/run
  S->>S: Check session, catalog, arguments
  S->>S: Write audit log
  S->>C: menu navigation and command
  C-->>S: output or prompt
  S-->>U: SSE event
  U->>S: POST /api/reply (yes, no, PIN)
  S->>C: reply line
```

## Data model
```mermaid
erDiagram
  users ||--o{ sessions : has
  users ||--o{ audit_log : writes
```

## Design notes
- One shared `bluetoothctl` process keeps agent, scan and GATT selection state. All users see the same console.
- The process is restarted on the next command if it exits.
- The dashboard uses separate one-shot calls with a 5 second timeout.

## API
| Method and path | Purpose |
|---|---|
| `POST /api/login`, `/api/logout` | Session cookie |
| `POST /api/password` | Change password |
| `GET /api/catalog` | Command list |
| `GET /api/dashboard` | Controller, devices, history |
| `POST /api/run` | `{menu, cmd, args}` |
| `POST /api/reply` | `{text}` |
| `GET /api/events` | Console stream |
| `GET /healthz` | Liveness |

## 👤 Author
        
[Hadi Cahyadi](mailto:cumulus13@gmail.com)
    

[![Buy Me a Coffee](https://www.buymeacoffee.com/assets/img/custom_images/orange_img.png)](https://www.buymeacoffee.com/cumulus13)

[![Donate via Ko-fi](https://ko-fi.com/img/githubbutton_sm.svg)](https://ko-fi.com/cumulus13)
 
[Support me on Patreon](https://www.patreon.com/cumulus13)
