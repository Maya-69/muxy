import { useEffect, useState } from "react";
import {
  Check,
  Copy,
  Download,
  Globe,
  Link2,
  Lock,
  ShieldOff,
  Wifi,
  X,
} from "lucide-react";
import { formatBytes, muxyApi } from "../lib/api";
import type {
  CatalogEntry,
  ShareLink,
  ShareProvider,
  ShareProviderInfo,
} from "../types/muxy";

interface Props {
  entry: CatalogEntry;
  lanIps: string[];
  tailscaleIp: string | null;
  listenPort: number;
  onClose: () => void;
  onCreated: (link: ShareLink) => void;
}

const EXPIRY_OPTIONS = [
  { label: "2 hours", hours: 2 },
  { label: "24 hours", hours: 24 },
  { label: "7 days", hours: 24 * 7 },
];

export function ShareModal({
  entry,
  lanIps,
  tailscaleIp,
  listenPort,
  onClose,
  onCreated,
}: Props) {
  const [providers, setProviders] = useState<ShareProviderInfo[]>([]);
  const [provider, setProvider] = useState<ShareProvider>("tailscale_funnel");
  const [expiryHours, setExpiryHours] = useState(24);
  const [allowDownload, setAllowDownload] = useState(false);
  const [pin, setPin] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [created, setCreated] = useState<ShareLink | null>(null);
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    muxyApi
      .getShareProviders()
      .then((list) => {
        setProviders(list);
        const ts = list.find((p) => p.id === "tailscale_funnel");
        if (ts?.available) {
          setProvider("tailscale_funnel");
        } else {
          const fallback = list.find((p) => p.available);
          if (fallback) setProvider(fallback.id);
        }
      })
      .catch((err) => setError(String(err)));
  }, []);

  const handleCreate = async () => {
    setBusy(true);
    setError(null);
    try {
      const link = await muxyApi.createShareLink(
        entry.id,
        provider,
        expiryHours,
        allowDownload,
        pin,
      );
      setCreated(link);
      onCreated(link);
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleCopy = async () => {
    if (!created?.publicUrl) return;
    try {
      await navigator.clipboard.writeText(created.publicUrl);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1800);
    } catch {
      setError("Could not copy link automatically — please select and copy it.");
    }
  };

  const handleRevoke = async () => {
    if (!created) return;
    setBusy(true);
    try {
      await muxyApi.revokeShareLink(created.token);
      setCreated({ ...created, revoked: true });
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const selectedProvider = providers.find((p) => p.id === provider);

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4 backdrop-blur-sm"
      onClick={onClose}
    >
      <div
        className="w-full max-w-lg rounded-mxLg border border-white/10 bg-slateSurface p-6 shadow-2xl muxy-enter"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="mb-5 flex items-start justify-between gap-3">
          <div>
            <div className="inline-flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-wider text-accent">
              <Link2 className="h-3.5 w-3.5" />
              Temporary Share Link
            </div>
            <h2 className="mt-1 text-lg font-bold text-ice">{entry.title}</h2>
            <p className="text-xs text-mutedMeta">
              {entry.deviceName} · {formatBytes(entry.sizeBytes)}
            </p>
          </div>
          <button
            onClick={onClose}
            className="flex h-8 w-8 items-center justify-center rounded-full border border-white/10 text-mutedMeta hover:text-ice"
            aria-label="Close share dialog"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {!entry.isLocal ? (
          <div className="rounded-mx border border-amber-400/25 bg-amber-500/10 p-4 text-sm text-amber-200">
            This file is stored on <strong>{entry.deviceName}</strong>. Only
            files on this computer can be shared publicly right now — download
            it locally first or share it from {entry.deviceName}.
          </div>
        ) : created ? (
          <div className="space-y-4">
            <div className="flex flex-wrap gap-2 text-[11px]">
              <span className="rounded-full bg-online/15 px-2.5 py-1 font-medium text-online">
                {created.revoked ? "Revoked" : "Active"}
              </span>
              <span className="rounded-full bg-white/10 px-2.5 py-1 text-ice/90">
                {created.allowDownload ? "Watch & Download" : "Watch only"}
              </span>
              {created.hasPin && (
                <span className="inline-flex items-center gap-1 rounded-full bg-white/10 px-2.5 py-1 text-ice/90">
                  <Lock className="h-3 w-3" /> PIN protected
                </span>
              )}
              <span className="rounded-full bg-white/10 px-2.5 py-1 text-mutedMeta">
                Expires {new Date(created.expiresAtMs).toLocaleString()}
              </span>
            </div>

            <div className="flex items-center gap-2 rounded-mx border border-white/10 bg-obsidian p-2.5">
              <input
                readOnly
                value={created.publicUrl ?? ""}
                className="flex-1 bg-transparent font-mono text-xs text-ice focus:outline-none"
                onFocus={(e) => e.currentTarget.select()}
              />
              <button
                onClick={() => void handleCopy()}
                className="inline-flex items-center gap-1.5 rounded-full bg-accent px-3.5 py-1.5 text-xs font-semibold text-accentInk hover:opacity-90"
              >
                {copied ? (
                  <>
                    <Check className="h-3.5 w-3.5" /> Copied
                  </>
                ) : (
                  <>
                    <Copy className="h-3.5 w-3.5" /> Copy
                  </>
                )}
              </button>
            </div>

            <p className="text-xs text-mutedMeta">
              Only the <code className="text-ice/80">/s/*</code> watch route is
              exposed — your private library, paired devices, and API tokens stay
              unreachable.
            </p>

            {created.provider === "local_lan" &&
              (lanIps.length > 0 || tailscaleIp) && (
                <div className="space-y-1.5 rounded-mx border border-white/10 bg-obsidian/50 p-3">
                  <div className="text-[11px] font-semibold text-ice/85">
                    Other local addresses (if your Wi-Fi uses a different adapter)
                  </div>
                  <div className="flex flex-wrap gap-1.5">
                    {[
                      ...lanIps.map((ip) => ({
                        label: `LAN ${ip}`,
                        url: `http://${ip}:${listenPort}/s/${created.token}`,
                      })),
                      ...(tailscaleIp
                        ? [
                            {
                              label: `Tailnet ${tailscaleIp}`,
                              url: `http://${tailscaleIp}:${listenPort}/s/${created.token}`,
                            },
                          ]
                        : []),
                    ]
                      .filter((a) => a.url !== created.publicUrl)
                      .map((a) => (
                        <button
                          key={a.url}
                          type="button"
                          onClick={() => {
                            void navigator.clipboard.writeText(a.url);
                            setCopied(true);
                            window.setTimeout(() => setCopied(false), 1500);
                          }}
                          className="inline-flex items-center gap-1 rounded-full border border-white/10 bg-slateSurface px-2.5 py-1 font-mono text-[10px] text-ice/85 hover:border-accent/50 hover:text-accent"
                        >
                          <Copy className="h-2.5 w-2.5" />
                          {a.label}
                        </button>
                      ))}
                  </div>
                </div>
              )}

            <div className="flex items-center justify-between pt-2">
              {!created.revoked ? (
                <button
                  disabled={busy}
                  onClick={() => void handleRevoke()}
                  className="inline-flex items-center gap-1.5 rounded-full border border-red-400/30 px-4 py-2 text-xs text-red-300 hover:bg-red-950/40 disabled:opacity-50"
                >
                  <ShieldOff className="h-3.5 w-3.5" />
                  Revoke Now
                </button>
              ) : (
                <span className="text-xs text-mutedMeta">
                  This link is permanently revoked.
                </span>
              )}
              <button
                onClick={onClose}
                className="rounded-full bg-ice px-5 py-2 text-xs font-semibold text-obsidian hover:opacity-90"
              >
                Done
              </button>
            </div>
          </div>
        ) : (
          <div className="space-y-5">
            {/* Provider */}
            <div className="space-y-2">
              <label className="text-xs font-semibold text-ice">
                Share Provider
              </label>
              <div className="grid gap-2">
                {providers.map((p) => {
                  const selected = p.id === provider;
                  return (
                    <button
                      key={p.id}
                      type="button"
                      onClick={() => setProvider(p.id)}
                      className={`flex items-start justify-between rounded-mx border p-3 text-left transition ${
                        selected
                          ? "border-accent/60 bg-accent/10"
                          : "border-white/10 bg-obsidian/50 hover:border-white/25"
                      }`}
                    >
                      <div className="flex items-start gap-2.5">
                        {p.id === "local_lan" ? (
                          <Wifi className="mt-0.5 h-4 w-4 text-accent" />
                        ) : (
                          <Globe className="mt-0.5 h-4 w-4 text-accent" />
                        )}
                        <div>
                          <div className="text-xs font-semibold text-ice">
                            {p.name}
                          </div>
                          {p.hint && (
                            <div className="mt-0.5 text-[11px] text-mutedMeta">
                              {p.hint}
                            </div>
                          )}
                        </div>
                      </div>
                      <span
                        className={`shrink-0 rounded-full px-2 py-0.5 text-[10px] font-medium ${
                          p.available
                            ? "bg-online/15 text-online"
                            : "bg-white/10 text-mutedMeta"
                        }`}
                      >
                        {p.available ? "Ready" : "Setup"}
                      </span>
                    </button>
                  );
                })}
              </div>
              {selectedProvider && !selectedProvider.available && (
                <p className="text-[11px] text-amber-300">
                  {selectedProvider.hint}
                </p>
              )}
            </div>

            {/* Expiry */}
            <div className="space-y-2">
              <label className="text-xs font-semibold text-ice">Expiry</label>
              <div className="flex gap-2">
                {EXPIRY_OPTIONS.map((opt) => (
                  <button
                    key={opt.hours}
                    type="button"
                    onClick={() => setExpiryHours(opt.hours)}
                    className={`rounded-full px-4 py-1.5 text-xs font-medium transition ${
                      expiryHours === opt.hours
                        ? "bg-accent text-accentInk"
                        : "border border-white/10 bg-obsidian text-mutedMeta hover:text-ice"
                    }`}
                  >
                    {opt.label}
                  </button>
                ))}
              </div>
            </div>

            {/* Allow download toggle (watch-only default) */}
            <label className="flex cursor-pointer items-center justify-between rounded-mx border border-white/10 bg-obsidian/50 p-3">
              <div className="flex items-center gap-2.5">
                <Download className="h-4 w-4 text-accent" />
                <div>
                  <div className="text-xs font-semibold text-ice">
                    Allow Download
                  </div>
                  <div className="text-[11px] text-mutedMeta">
                    Off by default (watch-only in browser).
                  </div>
                </div>
              </div>
              <input
                type="checkbox"
                checked={allowDownload}
                onChange={(e) => setAllowDownload(e.target.checked)}
                className="h-4 w-4 accent-current"
              />
            </label>

            {/* Optional PIN */}
            <div className="space-y-1.5">
              <label className="flex items-center gap-1.5 text-xs font-semibold text-ice">
                <Lock className="h-3.5 w-3.5 text-mutedMeta" />
                Optional PIN
              </label>
              <input
                value={pin}
                onChange={(e) => setPin(e.target.value.replace(/\D/g, "").slice(0, 8))}
                placeholder="Leave blank for link-only access"
                className="w-full rounded-full border border-white/10 bg-obsidian px-4 py-2 text-xs text-ice placeholder:text-mutedMeta focus:border-accent/50 focus:outline-none"
              />
            </div>

            {error && (
              <div className="rounded-mx border border-red-400/30 bg-red-950/40 p-3 text-xs text-red-200">
                {error}
              </div>
            )}

            <div className="flex items-center justify-end gap-2 pt-1">
              <button
                onClick={onClose}
                className="rounded-full border border-white/15 px-4 py-2 text-xs text-ice hover:bg-white/10"
              >
                Cancel
              </button>
              <button
                disabled={busy}
                onClick={() => void handleCreate()}
                className="inline-flex items-center gap-1.5 rounded-full bg-accent px-5 py-2 text-xs font-semibold text-accentInk hover:opacity-90 disabled:opacity-50"
              >
                <Link2 className="h-3.5 w-3.5" />
                {busy ? "Creating..." : "Create Share Link"}
              </button>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
