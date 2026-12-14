import type { components, paths } from "./schema";

export type { components, paths };

type Schemas = components["schemas"];

// utoipa omits serde rename_all_fields, so map generated enum variant keys back to the camelCase wire format.
type CamelizeKey<K extends string> = K extends `${infer Head}_${infer Tail}`
  ? `${Head}${Capitalize<CamelizeKey<Tail>>}`
  : K;

type Camelize<T> = T extends readonly unknown[]
  ? { [K in keyof T]: Camelize<T[K]> }
  : T extends object
    ? { [K in keyof T as K extends string ? CamelizeKey<K> : K]: Camelize<T[K]> }
    : T;

export type Id = Schemas["Id"];
export type Artist = Schemas["Artist"];
export type Album = Schemas["Album"];
export type Track = Schemas["Track"];
export type ReplayGain = Schemas["ReplayGain"];
export type Playlist = Schemas["Playlist"];
export type PlaylistItem = Schemas["PlaylistItem"];
export type Like = Schemas["Like"];
export type LikeKind = Schemas["LikeKind"];
export type User = Schemas["User"];
export type UserRole = Schemas["UserRole"];
export type Device = Schemas["Device"];
export type DeviceClient = Schemas["DeviceClient"];
export type LoginRequest = Schemas["LoginRequest"];
export type GuestLoginRequest = Schemas["GuestLoginRequest"];
export type LoginResponse = Schemas["LoginResponse"];
export type MeResponse = Schemas["MeResponse"];
export type Change = Schemas["Change"];
export type ChangeData = Schemas["ChangeData"];
export type ChangeEntity = Schemas["ChangeEntity"];
export type ChangeOp = Schemas["ChangeOp"];
export type SyncResponse = Schemas["SyncResponse"];
export type IngestJob = Schemas["IngestJob"];
export type ScanStatus = Schemas["ScanStatus"];
export type EternalMode = Schemas["EternalMode"];
export type RepeatMode = Schemas["RepeatMode"];
export type QueueItem = Schemas["QueueItem"];
export type Queue = Schemas["Queue"];
export type Session = Schemas["Session"];
export type OnlineDevice = Schemas["OnlineDevice"];
export type TransportCommand = Camelize<Schemas["TransportCommand"]>;
export type QueueOp = Camelize<Schemas["QueueOp"]>;
export type ClientMessage = Camelize<Schemas["ClientMessage"]>;
export type ServerMessage = Camelize<Schemas["ServerMessage"]>;

export type ApiPath = keyof paths;
