import type { components } from "./schema";

export type { components };

type Schemas = components["schemas"];

export type Id = Schemas["Id"];
export type Artist = Schemas["Artist"];
export type Album = Schemas["Album"];
export type Track = Schemas["Track"];
export type Playlist = Schemas["Playlist"];
export type PlaylistItem = Schemas["PlaylistItem"];
export type Like = Schemas["Like"];
export type LikeKind = Schemas["LikeKind"];
export type User = Schemas["User"];
export type Device = Schemas["Device"];
export type MeResponse = Schemas["MeResponse"];
export type Change = Schemas["Change"];
export type SyncResponse = Schemas["SyncResponse"];
export type RepeatMode = Schemas["RepeatMode"];
export type QueueItem = Schemas["QueueItem"];
export type Queue = Schemas["Queue"];
export type Session = Schemas["Session"];
export type OnlineDevice = Schemas["OnlineDevice"];
export type TransportCommand = Schemas["TransportCommand"];
export type QueueOp = Schemas["QueueOp"];
export type ClientMessage = Schemas["ClientMessage"];
export type ServerMessage = Schemas["ServerMessage"];
