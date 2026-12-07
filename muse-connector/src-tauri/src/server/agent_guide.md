# MuseLink SSH gateway

This gateway reaches several internal servers over SSH. Every request carries
`Authorization: Bearer <token>` and names the target with `host` (an id from `GET /agent/v1/hosts`).
All paths are absolute POSIX paths on the target host and must be inside that host's `roots`.

## Endpoints

- `GET /agent/v1/health` – token check, granted scopes.
- `GET /agent/v1/hosts` – hosts this token may use: `id`, `name`, `roots`, `read_only`, `exec`.
- `GET /agent/v1/list?host=&path=&limit=` – directory listing.
- `GET /agent/v1/read?host=&path=&offset=&max_bytes=` – read a file slice. `encoding` is `utf-8` or `base64`; continue from `offset + bytes` until `eof` is true.
- `GET /agent/v1/search?host=&path=&q=&limit=&max_depth=` – case-insensitive file name search below `path`.
- `POST /agent/v1/write` `{host, path, content, encoding?, overwrite?}` – atomic write; an existing file is replaced only when `overwrite` is true.
- `POST /agent/v1/mkdir` `{host, path, parents?}`.
- `POST /agent/v1/exec` `{host, command, cwd?, reason?, timeout_sec?, wait_ms?}` – run a shell command on the host.
- `GET /agent/v1/exec/{job_id}?wait_ms=` – poll a job. `POST /agent/v1/exec/{job_id}/cancel` – cancel it.

## Command approval

`exec` returns a job with `status` and `risk`:

- `read_only` commands (for example `ls`, `df -h`, `systemctl status`, `docker ps`) run immediately.
- `normal` commands wait for the administrator unless a timed grant is active for this token and host.
- `high` risk commands (for example `rm -rf`, `sudo`, `systemctl stop`, `curl … | sh`) always need a separate approval.

When `status` is `pending_approval`, tell the user that the command is waiting in the MuseLink admin console,
then poll `GET /agent/v1/exec/{job_id}?wait_ms=30000`. Final states: `completed` (check `exit_code`), `failed`,
`denied`, `expired`, `cancelled`, `timed_out`. Always give a short `reason`; the administrator sees it.

Commands run with the privileges of the SSH account configured for the host. The `roots` restriction applies
to the file endpoints only.
