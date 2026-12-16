import type { AuthSummary, DetectedLimit, Profile } from "./types";
import { messages, type I18n } from "./i18n";

export function formatUsage(used?: number, limit?: number, t: I18n = messages["zh-CN"]) {
  const shownUsed = used ?? 0;
  const shownLimit = limit && limit > 0 ? String(limit) : t.unlimited;
  return `${shownUsed}/${shownLimit}`;
}

export function formatLimitChip(item: DetectedLimit, t: I18n) {
  const label = localizedLimitLabel(item.label || item.window, t);
  if (item.remainingPercent !== undefined) {
    return `${label}: ${t.remaining} ${item.remainingPercent}%${item.resetAt ? ` ${formatReset(item.resetAt)}` : ""}`;
  }
  if (item.usedPercent !== undefined) {
    return `${label}: ${t.used} ${item.usedPercent}%${item.resetAt ? ` ${formatReset(item.resetAt)}` : ""}`;
  }
  return `${label}: ${formatUsage(item.used, item.limit, t)}`;
}

export function limitRemainingPercent(item: DetectedLimit) {
  if (item.remainingPercent != null) return Math.max(0, Math.min(100, item.remainingPercent));
  if (item.usedPercent != null) return Math.max(0, Math.min(100, 100 - item.usedPercent));
  if (item.remaining != null && item.limit && item.limit > 0) {
    return Math.max(0, Math.min(100, Math.round((item.remaining / item.limit) * 100)));
  }
  if (item.used != null && item.limit && item.limit > 0) {
    return Math.max(0, Math.min(100, Math.round(((item.limit - item.used) / item.limit) * 100)));
  }
  return undefined;
}

export function planBadge(profile: Profile, t: I18n) {
  const plan = profile.summary.plan?.trim();
  return plan ? plan.toUpperCase().replace(/_/g, " ") : t.pendingPlan;
}

export function subscriptionExpiryState(profile: Profile) {
  const expiresAt = profile.summary.subscriptionActiveUntil
    ? Math.floor(new Date(profile.summary.subscriptionActiveUntil).getTime() / 1000)
    : undefined;
  const validExpiresAt = expiresAt != null && Number.isFinite(expiresAt) ? expiresAt : undefined;
  const remainingSeconds = validExpiresAt == null ? undefined : validExpiresAt - Math.floor(Date.now() / 1000);
  return { expiresAt: validExpiresAt, remainingSeconds, expired: remainingSeconds != null && remainingSeconds <= 0 };
}

export function formatSubscriptionValidity(profile: Profile, t: I18n) {
  const { remainingSeconds, expired } = subscriptionExpiryState(profile);
  if (remainingSeconds == null) return "-";
  if (expired) return t.validityExpired;
  const days = Math.floor(remainingSeconds / 86400);
  const hours = Math.floor((remainingSeconds % 86400) / 3600);
  if (days > 0) return `${days}d ${hours}h`;
  const minutes = Math.max(0, Math.floor((remainingSeconds % 3600) / 60));
  return `${hours}h ${minutes}m`;
}

export function formatResetExpiry(profile: Profile, t: I18n) {
  const expiresAt = profile.usage.availableResetExpiresAt;
  if (!expiresAt) return t.resetExpiryUnknown;
  return `${t.resetExpiresAt}: ${formatReset(expiresAt)}`;
}

export function resetExpiryState(profile: Profile): "expired" | "soon" | "" {
  const expiry = profile.usage.availableResetExpiresAt;
  if (!expiry || (profile.usage.availableResetCount ?? 0) <= 0) return "";
  const timestamp = new Date(expiry).getTime();
  if (!Number.isFinite(timestamp)) return "";
  const remaining = timestamp - Date.now();
  if (remaining <= 0) return "expired";
  if (remaining <= 7 * 24 * 60 * 60 * 1000) return "soon";
  return "";
}

export function resetExpiryText(profile: Profile, t: I18n) {
  const expiresAt = profile.usage.availableResetExpiresAt;
  if (!expiresAt) return t.resetExpiryUnknown;
  return `${t.resetExpiresAt}: ${formatReset(expiresAt)}`;
}

export function quotaSummary(profile: Profile, t: I18n) {
  const items = profile.usage.detectedLimits || [];
  if (items.length > 0) {
    const limits = items
      .slice(0, 2)
      .map((item) => {
        const label = localizedLimitLabel(item.label || item.window, t);
        if (item.remainingPercent !== undefined) return `${label} ${item.remainingPercent}%`;
        if (item.usedPercent !== undefined) return `${label} ${t.used}${item.usedPercent}%`;
        return `${label} ${formatUsage(item.used, item.limit, t)}`;
      })
      .join(" / ");
    if (profile.usage.availableResetCount == null) return limits;
    const resets = `${t.usageResets} ${profile.usage.availableResetCount}`;
    return profile.usage.availableResetCount > 0
      ? `${limits} · ${resets} · ${formatResetExpiry(profile, t)}`
      : `${limits} · ${resets}`;
  }
  if (profile.usage.detectedSummary) return localizeDetectedText(profile.usage.detectedSummary.replace(/^unparsed:\s*/, ""), t).slice(0, 36);
  return `${formatUsage(profile.usage.hourlyUsed, profile.quotaRule.hourlyLimit, t)} / ${formatUsage(profile.usage.dailyUsed, profile.quotaRule.dailyLimit, t)}`;
}

export function isConversationFile(path: string) {
  const first = path.split("/")[0];
  return [
    "sessions",
    "session_index.jsonl",
    "logs_2.sqlite",
    "logs_2.sqlite-shm",
    "logs_2.sqlite-wal",
    "state_5.sqlite",
    "state_5.sqlite-shm",
    "state_5.sqlite-wal"
  ].includes(first);
}

export function parseOptionalNumber(value: string) {
  if (value === "") return undefined;
  const parsed = Number(value);
  return Number.isFinite(parsed) && parsed > 0 ? parsed : undefined;
}

export function normalizeNumber(value?: number) {
  return value && value > 0 ? value : undefined;
}

export function isCooling(profile: Profile) {
  if (!profile.cooldownUntil) return false;
  return new Date(profile.cooldownUntil).getTime() > Date.now();
}

export function accountState(profile: Profile, t: I18n) {
  if (!profile.enabled) return t.disabled;
  if (isCooling(profile)) return t.cooling;
  if (profileNeedsReauthorization(profile)) return t.reloginRequired;
  if (profile.usage.lastError) return t.probeFailed;
  return t.available;
}

function refreshErrorRequiresRelogin(error: string) {
  const normalized = error.toLowerCase();
  return normalized.includes("refresh_token_invalidated")
    || normalized.includes("token_invalidated")
    || normalized.includes("refresh_token_reused")
    || normalized.includes("invalid_grant")
    || normalized.includes("invalid_refresh_token")
    || normalized.includes("invalid refresh token");
}

export function tokenState(profile: Profile, t: I18n) {
  const error = profile.usage.lastTokenRefreshError || profile.usage.lastError || "";
  const accessTokenExpired = !!profile.summary.accessTokenExp && profile.summary.accessTokenExp * 1000 <= Date.now();
  const accessTokenValid = !!profile.summary.accessTokenExp && !accessTokenExpired;
  if (
    profile.usage.lastTokenRefreshStatus === "relogin_required" ||
    refreshErrorRequiresRelogin(error)
  ) return t.reloginRequired;
  if (error.includes("token_invalidated")) return t.authInvalid;
  if (profile.usage.lastTokenRefreshStatus === "ok") return t.keptAlive;
  if (accessTokenExpired) return t.expired;
  if (profile.usage.lastTokenRefreshStatus === "error" && !accessTokenValid) return t.keepaliveFailed;
  return t.normal;
}

export function profileNeedsReauthorization(profile: Profile) {
  if (profile.apiConfig) return false;
  const error = profile.usage.lastTokenRefreshError || profile.usage.lastError || "";
  const normalizedError = error.toLowerCase();
  const accessTokenExpired = !!profile.summary.accessTokenExp && profile.summary.accessTokenExp * 1000 <= Date.now();
  return (
    profile.usage.lastTokenRefreshStatus === "relogin_required" ||
    (profile.usage.lastTokenRefreshStatus === "error" && accessTokenExpired) ||
    refreshErrorRequiresRelogin(error) ||
    profile.usage.lastProbeStatus === "401" ||
    /\b401\b|unauthorized|authentication required/.test(normalizedError)
  );
}

export function profileUsageError(profile: Profile) {
  const error = profile.usage.lastError || profile.usage.lastTokenRefreshError;
  if (error) return error;
  if (profile.usage.lastProbeStatus && /^[45]\d\d$/.test(profile.usage.lastProbeStatus)) {
    return `HTTP ${profile.usage.lastProbeStatus}`;
  }
  return "";
}

export function authSummariesMatch(left: AuthSummary, right: AuthSummary) {
  if (left.accountId && right.accountId && left.accountId === right.accountId) return true;
  if (left.userId && right.userId && left.userId === right.userId) return true;
  if (left.email && right.email && left.email.toLowerCase() === right.email.toLowerCase()) return true;
  return false;
}

export function friendlyProbeSummary(profile: Profile | undefined, t: I18n) {
  if (!profile) return t.noParsedQuota;
  if (profile.usage.detectedLimits?.length) {
    return profile.usage.detectedLimits.slice(0, 2).map((item) => formatLimitChip(item, t)).join("; ");
  }
  const summary = localizeDetectedText(profile.usage.detectedSummary || "", t);
  const error = profile.usage.lastError || profile.usage.lastTokenRefreshError || "";
  if (
    profile.usage.lastTokenRefreshStatus === "relogin_required" ||
    refreshErrorRequiresRelogin(summary) ||
    refreshErrorRequiresRelogin(error)
  ) {
    return t.reloginRequiredHint;
  }
  if (summary.includes("token_invalidated") || error.includes("token_invalidated")) {
    return t.tokenInvalidatedHint;
  }
  return summary || t.noParsedQuota;
}

export function localizedLimitLabel(label: string, t: I18n) {
  const normalized = label.toLowerCase().replace(/\s+/g, "");
  if (normalized.includes("gptreserve") || normalized.includes("gpt-reserve")) {
    return label;
  }
  if (
    normalized.includes("5小时") ||
    normalized.includes("5小時") ||
    normalized.includes("5hour") ||
    normalized.includes("5-hour") ||
    normalized === "5h"
  ) {
    return t.fiveHours;
  }
  if (
    normalized.includes("1周") ||
    normalized.includes("1週") ||
    normalized.includes("week") ||
    normalized.includes("7day") ||
    normalized === "1w"
  ) {
    return t.oneWeek;
  }
  return label;
}

export function localizeDetectedText(text: string, t: I18n) {
  return text
    .replace(/5小时|5小時|5h/gi, t.fiveHours)
    .replace(/1周|1週|1w/gi, t.oneWeek)
    .replace(/剩余|剩餘|remaining/gi, t.remaining)
    .replace(/已用|used/gi, t.used);
}

export function profileScore(profile: Profile) {
  const hourlyRemaining = profile.quotaRule.hourlyLimit
    ? profile.quotaRule.hourlyLimit - profile.usage.hourlyUsed
    : 10000;
  const dailyRemaining = profile.quotaRule.dailyLimit
    ? profile.quotaRule.dailyLimit - profile.usage.dailyUsed
    : 10000;
  const lastUsedPenalty = profile.usage.lastUsedAt ? new Date(profile.usage.lastUsedAt).getTime() / 1000000000 : 0;
  return Math.min(hourlyRemaining, dailyRemaining) * 10 + profile.priority - lastUsedPenalty;
}

export function formatDate(value?: string) {
  if (!value) return "-";
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return value;
  return date.toLocaleString();
}

export function formatReset(value: string) {
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return value;
  const now = new Date();
  const sameDay = date.toDateString() === now.toDateString();
  return sameDay
    ? date.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })
    : date.toLocaleDateString([], { month: "numeric", day: "numeric" });
}

export function formatResetDateTime(value: string) {
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return value;
  return date.toLocaleString([], {
    month: "numeric",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit"
  });
}
