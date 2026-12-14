# S7: WebSocket hub and Connect sessions

## Owns

`crates/mukke-server/src/realtime/**`, `crates/mukke-server/tests/it/realtime.rs`, migrations 0700 to 0799.

## Depends on

WP0.

## Tasks

1. `GET /ws`: authenticate with the WP0 extractors, then run one task per socket with a bounded outgoing channel of 256 frames. A client that cannot keep up gets disconnected instead of blocking others.
2. Hub: a map from user ID to their connected devices, and one actor task per user that owns the session. All session changes go through that actor, so there are no locks around session state.
3. Protocol from [api.md](../api.md): `hello`, `welcome`, `ping` and `pong` with server time, presence updates, `state`, `command` relay, queue ops with `baseVersion` and `conflict`, `transfer`, `setMode`.
4. Queue semantics: `playQueue` replaces the queue and sets the index, `enqueue next` inserts after the current item, `jump` sets the index, `moveQueueItem` keeps the current item current. Shuffle stores a shuffled order and keeps the original order to restore when shuffle turns off. The queue is capped at 10,000 items.
5. Active device rules: the first `canPlay` device that sends a queue op or `play` with no active device becomes active. `transfer` sends `deactivate` to the old device and `activate` with the extrapolated position to the new one. When the active device disconnects, set `playing = false` and keep the position.
6. Persist the session to `playback_sessions` at most every 2 s, at once on queue changes, and on shutdown. Load it on the user's first connection.
7. Forward bus events: `Changed` to everyone it concerns (library changes to all sockets, user changes to that user's sockets), `Job` to the job's user and to admins, `Scan` to admins. `DeviceRevoked` and `GuestPinRevoked` send `logout` and close the socket.
8. Heartbeat: close sockets that sent nothing for 45 s. Clients ping every 20 s.

## Acceptance

- Tests with two or three simulated clients: presence, command relay, transfer, conflicts on stale queue ops, persistence across a server restart, the guest restrictions, and revocation closing the socket.
- A `state` frame reaches the other devices of the user in under 5 ms on loopback.
- 200 idle sockets use under 20 MB of memory.

## Verify

`scripts/wp-check S7` passes.
