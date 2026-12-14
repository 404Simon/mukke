# W7: Connect client and device picker

## Owns

`apps/web/src/features/connect/**`.

## Depends on

W1, W2, S7.

## Tasks

1. `SessionController` implements W2's `PlayerController` for users.
   - Queue edits send `queue` frames with `baseVersion`. They apply optimistically and roll back to the server's session on `conflict`.
   - When this browser is the active device, it drives the local `Engine` and publishes `state` on every transport change and every 10 s while playing.
   - When another device is active, transport calls send `command` frames, and the controller's position is extrapolated from the session and the clock offset.
   - `activate` starts the engine at the given position. `deactivate` stops it.
2. Choose the controller at login: `SessionController` for users, `LocalController` for guests. The rest of the UI keeps using the interface.
3. Device picker in the player bar slot: online devices with their client icon, the active one marked, and a click to transfer. The picker shows "Playing on <device>" in the player bar when another device is active.
4. Resume: on start with an inactive session, the player bar shows the last track and position, and `play` makes this browser active there.
5. Reconnect: after a reconnect, the controller takes the server's session from `welcome`. If this browser was active and still playing, it sends its `state` first.
6. Eternal mode during transfer: the new device gets `eternal.enabled` and starts its own analysis. The UI shows that eternal mode restarts on the new device.

## Acceptance

- Two browsers as the same user: start in A, transfer to B at the same position within 300 ms of audio, pause from A while B plays, reorder the queue from B and see it in A.
- Closing the active tab leaves a resumable session in the other one.
- Vitest covers the position extrapolation and conflict rollback.

## Verify

`scripts/wp-check W7` passes.
