import { useEffect, useState } from "react";
import { getDownloadCdn, setDownloadCdn, type DownloadCdn } from "../../lib/tauri";

export default function DownloadSettings() {
  const [cdn, setCdn] = useState<DownloadCdn>("automatic");
  const [busy, setBusy] = useState(true);
  const [error, setError] = useState("");
  const [saved, setSaved] = useState(false);
  useEffect(() => {
    let cancelled = false;
    getDownloadCdn().then(value => { if (!cancelled) setCdn(value); })
      .catch(e => { if (!cancelled) setError(String(e)); })
      .finally(() => { if (!cancelled) setBusy(false); });
    return () => { cancelled = true; };
  }, []);
  async function save(value: DownloadCdn) {
    setBusy(true); setError(""); setSaved(false);
    try { await setDownloadCdn(value); setCdn(value); setSaved(true); }
    catch (e) { setError(String(e)); }
    finally { setBusy(false); }
  }
  return (
    <section className="setting">
      <h3>Mod downloads</h3>
      <div className="space-y-3">
        <label className="flex flex-wrap items-center gap-x-3 gap-y-1.5 text-[var(--color-text-primary)]">
          Thunderstore download CDN
          <select aria-label="Thunderstore download CDN" value={cdn} disabled={busy} onChange={(e) => void save(e.target.value as DownloadCdn)} className="input">
            <option value="automatic">Automatic (server default)</option>
            <option value="cloudflare">Cloudflare (ccdn)</option>
            <option value="google">Google (gcdn)</option>
            <option value="hetzner">Hetzner (hcdn)</option>
          </select>
        </label>
        {error && <p role="alert" className="problem">{error}</p>}
        {saved && <p role="status">Download preference saved.</p>}
        <p className="small">If a download host is blocked, you can explicitly choose another Thunderstore CDN and retry. This does not disable security software or silently fall back to another host. The mod list from Thunderstore comes from the same server. Hexium has only one. Applies to new downloads.</p>
      </div>
    </section>
  );
}
