import { invoke } from "@tauri-apps/api/core";
import type { PendingDeepLinkView, StoreView } from "../types";

export async function peekPendingDeeplink(): Promise<PendingDeepLinkView | null> {
  return invoke("peek_pending_deeplink");
}

export async function ackPendingDeeplink(id: number): Promise<void> {
  return invoke("ack_pending_deeplink", { id });
}

export async function importPendingDeeplink(
  id: number,
  switchAfterImport: boolean
): Promise<StoreView> {
  return invoke("import_pending_deeplink", { id, switchAfterImport });
}
