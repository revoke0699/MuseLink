// 管理后台与 muselink-server `/admin/api` 的通信层。
import { useCallback, useEffect, useRef, useState } from "react";

export interface Scopes { search: boolean; read: boolean; write: boolean; exec: boolean }
export interface Host {
  id: string; name: string; address: string; port: number; user: string; key_path: string | null;
  host_key: string; fingerprint: string; roots: string[]; enabled: boolean; read_only: boolean; exec_enabled: boolean;
}
export type HostDraft = Omit<Host, "fingerprint">;
export interface Token {
  id: string; muse_name: string | null; note: string; token_hint: string; enabled: boolean;
  scopes: Scopes; hosts: string[] | null; created_at: string; last_used_at: string | null;
}
export interface TokenDraft { note: string; scopes: Scopes; hosts: string[] | null; enabled: boolean }
export type JobStatus = "pending_approval" | "running" | "completed" | "failed" | "denied" | "expired" | "cancelled" | "timed_out";
export interface Job {
  id: string; host: string; host_name: string; token_id: string; token_label: string; command: string;
  cwd: string | null; reason: string | null; tier: "read_only" | "normal" | "high"; risk_tags: string[];
  status: JobStatus; timeout_sec: number; created_at: string; finished_at: string | null;
  exit_code: number | null; stdout: string; stderr: string; truncated: boolean; error: string | null;
  approved_via: "auto" | "grant" | "admin" | null;
}
export interface Grant { id: string; token_id: string; token_label: string; host: string; expires_at: string }
export interface Approvals { pending: Job[]; grants: Grant[]; recent: Job[] }
export interface Overview {
  version: string; listen: string; public_key: string; key_path: string;
  hosts: number; hosts_enabled: number; tokens: number; tokens_enabled: number; pending: number; grants: number;
}
export type EntryKind = "tailscale" | "tailscale_serve" | "cloudflare_named";
export interface EntryView {
  config: { enabled: boolean; kind: EntryKind; https_port: number; hostname: string };
  status: {
    state: "off" | "starting" | "online" | "waiting" | "login_required" | "error" | "unavailable";
    url: string | null; note: string; auth_url: string | null; diagnostic: string | null;
  };
  has_cloudflare_token: boolean; tailscale_available: boolean; cloudflared_available: boolean; port: number;
}
export interface Session { configured: boolean; authenticated: boolean; csrf: string | null; version: string }
export interface Probe { host_key: string; fingerprint: string; algorithm: string }
export interface HostTest { ok: boolean; identity?: string; error?: string; roots?: { path: string; ok: boolean }[] }
export interface LogEntry { seq: number; text: string }

export class ApiError extends Error {
  constructor(public status: number, message: string) { super(message); }
}

let csrf = "";
let onUnauthorized: (() => void) | null = null;
export function setCsrf(value: string | null) { csrf = value ?? ""; }
export function setUnauthorizedHandler(handler: (() => void) | null) { onUnauthorized = handler; }

export async function api<T>(method: string, path: string, body?: unknown): Promise<T> {
  const response = await fetch(`/admin/api${path}`, {
    method,
    credentials: "same-origin",
    headers: {
      ...(method === "GET" ? {} : { "x-muselink-csrf": csrf || "1" }),
      ...(body === undefined ? {} : { "content-type": "application/json" }),
    },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  let data: unknown = null;
  try { data = await response.json(); } catch { /* 非 JSON 响应按状态码处理 */ }
  if (!response.ok) {
    if (response.status === 401 && path !== "/login") onUnauthorized?.();
    const message = (data as { error?: string } | null)?.error;
    throw new ApiError(response.status, message || `HTTP ${response.status}`);
  }
  return data as T;
}

export function errorText(error: unknown) {
  return error instanceof Error ? error.message : String(error);
}

/** 轮询一个 GET 接口；页面不可见时暂停。 */
export function usePoll<T>(path: string, intervalMs: number, active = true) {
  const [data, setData] = useState<T | null>(null);
  const [error, setError] = useState<string | null>(null);
  const alive = useRef(true);
  const reload = useCallback(async () => {
    try {
      const next = await api<T>("GET", path);
      if (alive.current) { setData(next); setError(null); }
    } catch (e) {
      if (alive.current) setError(errorText(e));
    }
  }, [path]);
  useEffect(() => {
    alive.current = true;
    if (!active) return;
    void reload();
    const timer = setInterval(() => { if (!document.hidden) void reload(); }, intervalMs);
    return () => { alive.current = false; clearInterval(timer); };
  }, [active, intervalMs, reload]);
  return { data, error, reload };
}

export async function copyText(text: string) {
  try { await navigator.clipboard.writeText(text); return true; } catch { return false; }
}
