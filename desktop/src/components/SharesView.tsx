import { useState } from "react";
import {
  Check,
  Copy,
  Globe,
  Link2,
  Lock,
  Power,
  RefreshCw,
  ShieldOff,
  Trash2,
} from "lucide-react";
import { formatBytes } from "../lib/api";
import type { ShareLink, ShareProvider, ShareProviderInfo } from "../types/muxy";

interface Props {
  links: ShareLink[];
  providers: ShareProviderInfo[];
  onRefresh: () => void;
  onRevoke: (token: string) => void;
  onDelete: (token: string) => void;
  onStopTunnel: (provider: ShareProvider) => void;
}

export function SharesView({
  links,
  providers,
  onRefresh,
  onRevoke,
  onDelete,
  onStopTunnel,
}: Props) {
  const [copiedToken, setCopiedToken] = useState<string | null>(null);
  const now = Date.now();

  const copy = async (link: ShareLink) => {
    if (!link.publicUrl) return;
    try {
      await navigator.clipboard.writeText(link.publicUrl);
      setCopiedToken(link.token);
      window.setTimeout(() => setCopiedToken(null), 1600);
    } catch {
      // ignore
    }
  };

  return (
    <div className="space-y-6 muxy-enter">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-2xl font-bold">Share Links</h1>
          <p className="text-sm text-mutedMeta">
            Temporary single-item watch links via Tailscale Funnel (default),
            optional zrok, or direct LAN / Tailnet. Cloudflare Quick Tunnels are
            intentionally excluded.
          </p>
        </div>
        <button
          onClick={onRefresh}
          className="inline-flex items-center gap-2 rounded-full border border-white/15 bg-slateSurface px-4 py-2 text-xs text-ice hover:bg-white/10"
        >
          <RefreshCw className="h-3.5 w-3.5" />
          Refresh
        </button>
      </div>

      {/* Tunnel status cards */}
      <div className="grid gap-3 md:grid-cols-3">
        {providers.map((p) => (
          <div
            key={p.id}
            className="flex flex-col justify-between gap-3 rounded-mx border border-white/10 bg-slateSurface p-4"
          >
            <div>
              <div className="flex items-center justify-between gap-2">
                <span className="inline-flex items-center gap-1.5 text-sm font-semibold text-ice">
                  <Globe className="h-4 w-4 text-accent" />
                  {p.name}
                </span>
                <span
                  className={`rounded-full px-2 py-0.5 text-[10px] font-medium ${
                    p.active
                      ? "bg-online/15 text-online"
                      : p.available
                        ? "bg-white/10 text-ice/80"
                        : "bg-white/5 text-mutedMeta"
                  }`}
                >
                  {p.active ? "Active" : p.available ? "Ready" : "Unavailable"}
                </span>
              </div>
              <p className="mt-1.5 text-[11px] text-mutedMeta">{p.hint}</p>
            </div>
            {p.active && p.id !== "local_lan" && (
              <button
                onClick={() => onStopTunnel(p.id)}
                className="inline-flex w-fit items-center gap-1.5 rounded-full border border-red-400/25 px-3 py-1 text-[11px] text-red-300 hover:bg-red-950/40"
              >
                <Power className="h-3 w-3" />
                Stop Tunnel
              </button>
            )}
          </div>
        ))}
      </div>

      {/* Links list */}
      {links.length === 0 ? (
        <div className="rounded-mxLg border border-dashed border-white/15 p-12 text-center">
          <Link2 className="mx-auto mb-3 h-8 w-8 text-mutedMeta" />
          <p className="text-sm text-mutedMeta">
            No share links created yet. Click the share icon on any local item
            in the Hero banner or poster card to generate a temporary link.
          </p>
        </div>
      ) : (
        <div className="space-y-3">
          {links.map((link) => {
            const expired = now >= link.expiresAtMs;
            const live = !link.revoked && !expired;
            const statusText = link.revoked
              ? "Revoked"
              : expired
                ? "Expired"
                : "Active";
            return (
              <div
                key={link.token}
                className="flex flex-wrap items-center justify-between gap-4 rounded-mx border border-white/10 bg-slateSurface p-4"
              >
                <div className="min-w-0 flex-1 space-y-1.5">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="truncate text-sm font-semibold text-ice">
                      {link.title}
                    </span>
                    <span
                      className={`rounded-full px-2 py-0.5 text-[10px] font-medium ${
                        live
                          ? "bg-online/15 text-online"
                          : "bg-white/10 text-mutedMeta"
                      }`}
                    >
                      {statusText}
                    </span>
                    <span className="rounded-full bg-white/10 px-2 py-0.5 text-[10px] text-ice/80">
                      {link.allowDownload ? "Watch & Download" : "Watch only"}
                    </span>
                    {link.hasPin && (
                      <span className="inline-flex items-center gap-1 rounded-full bg-white/10 px-2 py-0.5 text-[10px] text-ice/80">
                        <Lock className="h-2.5 w-2.5" /> PIN
                      </span>
                    )}
                  </div>
                  <div className="truncate font-mono text-[11px] text-mutedMeta">
                    {link.publicUrl}
                  </div>
                  <div className="text-[11px] text-mutedMeta">
                    {formatBytes(link.sizeBytes)} · {link.viewCount} view(s) ·{" "}
                    {link.provider.replace("_", " ")} · Expires{" "}
                    {new Date(link.expiresAtMs).toLocaleString()}
                  </div>
                </div>
                <div className="flex items-center gap-2">
                  {live && link.publicUrl && (
                    <button
                      onClick={() => void copy(link)}
                      className="inline-flex items-center gap-1.5 rounded-full bg-accent px-3.5 py-1.5 text-xs font-semibold text-accentInk hover:opacity-90"
                    >
                      {copiedToken === link.token ? (
                        <>
                          <Check className="h-3.5 w-3.5" /> Copied
                        </>
                      ) : (
                        <>
                          <Copy className="h-3.5 w-3.5" /> Copy
                        </>
                      )}
                    </button>
                  )}
                  {live && (
                    <button
                      onClick={() => onRevoke(link.token)}
                      className="inline-flex items-center gap-1 rounded-full border border-red-400/25 px-3 py-1.5 text-xs text-red-300 hover:bg-red-950/40"
                    >
                      <ShieldOff className="h-3.5 w-3.5" />
                      Revoke
                    </button>
                  )}
                  <button
                    onClick={() => onDelete(link.token)}
                    className="flex h-8 w-8 items-center justify-center rounded-full border border-white/10 text-mutedMeta hover:border-red-400/30 hover:text-red-300"
                    title="Delete entry"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
