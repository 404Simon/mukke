import type { components } from "../../api/client";

type Schemas = components["schemas"];

export type HistoryItem = Schemas["HistoryItem"];
export type HistoryPage = Schemas["HistoryPage"];
export type TopStat = Schemas["TopStat"];
export type StatsRange = Schemas["StatsRange"];
export type TopKind = Schemas["TopKind"];
