export type Platform = "windows" | "linux" | "android";
export type FolderCategory = "movies" | "series" | "anime" | "personal";

export interface NodeStatus {
  app: string;
  version: string;
  protocolVersion: number;
  deviceId: string;
  deviceName: string;
  platform: Platform;
  listenPort: number;
  downloadDir: string;
  tmdbConfigured: boolean;
}

export interface SharedDevice {
  id: string;
  name: string;
  platform: Platform;
  online: boolean;
  lastSeenLabel: string;
  address: string;
}

export interface MediaCardItem {
  id: string;
  title: string;
  category: FolderCategory;
  year: number;
  rating?: number;
  overview: string;
  genres: string[];
  deviceName: string;
  online: boolean;
  lastSeenLabel?: string;
}
