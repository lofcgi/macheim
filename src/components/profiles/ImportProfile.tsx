import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { AlertTriangle, CheckCircle, FileDown, Loader2 } from "lucide-react";
import type { ProfileImportPreview, ProfileImportResult, UnavailableMod } from "../../lib/types";
import { cancelProfileImport, importProfile, previewProfileImport } from "../../lib/tauri";
import { formatSize, plural } from "../../lib/format";
import SidePanel, { listBox, noteBox, primaryButton, secondaryButton } from "../common/SidePanel";

const sourceName = { thunderstore: "Thunderstore", hexium: "Hexium" };
const input =
  "w-full px-3 py-2 rounded-md text-sm bg-[var(--color-bg-input)] border border-[var(--color-border-default)] text-[var(--color-text-primary)] placeholder:text-[var(--color-text-muted)] focus:outline-none focus:border-[var(--color-accent-primary)]";

function MissingMods({ title, mods }: { title: string; mods: UnavailableMod[] }) {
  return (
    <div className={noteBox}>
      <p className="flex gap-2 font-medium"><AlertTriangle size={16} className="mt-0.5 shrink-0 text-[var(--color-warning)]" /> {title}</p>
      <ul className="mt-2 max-h-48 space-y-1.5 overflow-y-auto">
        {mods.map((m) => (
          <li key={m.full_name} className="break-words">
            {m.full_name} {m.version}
            <span className="text-[var(--color-text-secondary)]">: {m.reason}</span>
            {m.needed_by.length > 0 && <span className="block text-xs text-[var(--color-text-secondary)]">Needed by {m.needed_by.join(", ")}</span>}
          </li>
        ))}
      </ul>
    </div>
  );
}

interface ImportProfileProps {
  onClose: () => void;
  onImported: () => Promise<void>;
  onSwitch: (name: string) => Promise<void>;
}

export default function ImportProfile({ onClose, onImported, onSwitch }: ImportProfileProps) {
  const [code, setCode] = useState("");
  const [preview, setPreview] = useState<ProfileImportPreview | null>(null);
  const [name, setName] = useState("");
  const [withConfigs, setWithConfigs] = useState(true);
  const [result, setResult] = useState<ProfileImportResult | null>(null);
  const [busy, setBusy] = useState<"reading" | "importing" | null>(null);
  const [error, setError] = useState<string | null>(null);

  // The app keeps the checked file in memory until it is imported or put away.
  useEffect(() => {
    if (!preview) return;
    return () => { void cancelProfileImport(preview.id).catch(() => undefined); };
  }, [preview]);

  const read = async (from: { path: string } | { code: string }) => {
    setBusy("reading");
    setError(null);
    try {
      const data = await previewProfileImport(from);
      setPreview(data);
      setName(data.name);
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(null);
    }
  };

  const chooseFile = async () => {
    const path = await open({ title: "Open profile file", multiple: false, directory: false, filters: [{ name: "Mod profile", extensions: ["r2z"] }] });
    if (path) await read({ path });
  };

  const handleImport = async () => {
    if (!preview) return;
    setBusy("importing");
    setError(null);
    try {
      const done = await importProfile(preview.id, name.trim(), withConfigs);
      setResult(done);
      await onImported().catch(() => undefined);
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(null);
    }
  };

  const alert = error && <p role="alert" className="text-[var(--color-error)] break-words">{error}</p>;

  if (result) {
    const created = result.profile.name;
    const missing = [...(preview?.unavailable ?? []), ...result.failed];
    return (
      <SidePanel
        title="Import a profile"
        onClose={onClose}
        footer={
          <>
            <button className={secondaryButton} onClick={onClose}>Stay on the current profile</button>
            <button className={primaryButton} onClick={async () => { onClose(); await onSwitch(created); }}>Switch to it now</button>
          </>
        }
      >
        <p className="flex gap-2 text-[var(--color-text-primary)]">
          <CheckCircle size={18} className="shrink-0 text-[var(--color-success)]" />
          <span>Created "{created}" with {plural(result.profile.mods.length, "mod")} and {plural(result.config_files, "settings file")}.</span>
        </p>
        <p>Your current profile and your other profiles were not changed.</p>
        {missing.length > 0 && <MissingMods title={`${plural(missing.length, "mod")} could not be installed`} mods={missing} />}
        {preview && preview.manual.length > 0 && <p>Ask your friend for the mods installed by hand: {preview.manual.join(", ")}</p>}
      </SidePanel>
    );
  }

  if (preview) {
    return (
      <SidePanel
        title="Import a profile"
        onClose={onClose}
        busy={busy !== null}
        footer={
          <>
            <button className={secondaryButton} onClick={() => { setPreview(null); setError(null); }} disabled={busy !== null}>Back</button>
            <button className={primaryButton} onClick={handleImport} disabled={busy !== null || !name.trim() || preview.mods.length === 0}>
              {busy && <Loader2 size={15} className="animate-spin" />}
              {busy ? "Downloading mods…" : `Create profile with ${plural(preview.mods.length, "mod")}`}
            </button>
          </>
        }
      >
        <label className="block">
          <span className="mb-1.5 block font-medium text-[var(--color-text-primary)]">Name of the new profile</span>
          <input className={input} value={name} onChange={(e) => setName(e.target.value)} disabled={busy !== null} />
        </label>
        {alert}
        <p>
          Macheim makes a new profile and downloads the same versions from Thunderstore and Hexium. Your current
          profile stays as it is. Mods are programs, so import only from people you trust.
        </p>
        {preview.unavailable.length > 0 && <MissingMods title={`${plural(preview.unavailable.length, "mod")} cannot be downloaded`} mods={preview.unavailable} />}
        {preview.manual.length > 0 && (
          <div className={noteBox}>
            <p className="font-medium">Your friend installed these by hand</p>
            <p className="mt-1 text-[var(--color-text-secondary)] break-words">Macheim cannot download them: {preview.manual.join(", ")}</p>
          </div>
        )}
        <section>
          <h3 className="mb-2 font-medium text-[var(--color-text-primary)]">{plural(preview.mods.length, "mod")} to download</h3>
          <ul className={`${listBox} max-h-72 overflow-y-auto`}>
            {preview.mods.map((m) => (
              <li key={m.full_name} className="flex items-baseline gap-2 px-3 py-2">
                <span className="min-w-0 flex-1 truncate text-[var(--color-text-primary)]">{m.full_name}</span>
                {!m.enabled && <span className="shrink-0 text-xs text-[var(--color-text-muted)]">off</span>}
                {m.keep_version && <span className="shrink-0 text-xs text-[var(--color-text-muted)]">version kept</span>}
                <span className={`shrink-0 text-xs ${m.other_source ? "text-[var(--color-warning)]" : "text-[var(--color-text-muted)]"}`}>
                  {m.other_source ? `from ${sourceName[m.source]} instead` : sourceName[m.source]}
                </span>
                <span className="shrink-0 tabular-nums">{m.version}</span>
              </li>
            ))}
          </ul>
        </section>
        {preview.config_files.length > 0 && (
          <section>
            <label className="flex items-center gap-2.5 cursor-pointer">
              <input type="checkbox" checked={withConfigs} onChange={(e) => setWithConfigs(e.target.checked)} disabled={busy !== null} />
              <span className="text-[var(--color-text-primary)]">Use the settings from the file</span>
              <span className="text-xs text-[var(--color-text-muted)]">{plural(preview.config_files.length, "file")}, {formatSize(preview.config_bytes)}</span>
            </label>
            <details className="mt-2">
              <summary className="cursor-pointer text-xs">Show the files</summary>
              <ul className="mt-2 max-h-48 space-y-1 overflow-y-auto text-xs">{preview.config_files.map((f) => <li key={f} className="break-all">{f}</li>)}</ul>
            </details>
          </section>
        )}
        {preview.left_out.length > 0 && (
          <details>
            <summary className="cursor-pointer text-xs">{plural(preview.left_out.length, "file")} in the shared file will not be used</summary>
            <ul className="mt-2 max-h-48 space-y-1 overflow-y-auto text-xs">{preview.left_out.map((f) => <li key={f.path} className="break-all">{f.path}: {f.reason}</li>)}</ul>
          </details>
        )}
      </SidePanel>
    );
  }

  return (
    <SidePanel title="Import a profile" onClose={onClose} busy={busy !== null}>
      <p>Get the mods, versions and settings a friend shared, as a new profile. You see the whole list before anything is downloaded.</p>
      {alert}
      <section>
        <h3 className="mb-2 font-medium text-[var(--color-text-primary)]">From a file</h3>
        <button className={primaryButton} onClick={chooseFile} disabled={busy !== null}>
          <FileDown size={16} /> Choose file…
        </button>
        <p className="mt-2 text-xs">A .r2z file from Macheim, r2modman, Thunderstore Mod Manager or Gale.</p>
      </section>
      <section>
        <h3 className="mb-2 font-medium text-[var(--color-text-primary)]">From a profile code</h3>
        <form className="flex gap-2" onSubmit={(e) => { e.preventDefault(); if (code.trim()) void read({ code: code.trim() }); }}>
          <input className={input} aria-label="Profile code" placeholder="01234567-89ab-cdef-0123-456789abcdef" value={code} onChange={(e) => setCode(e.target.value)} disabled={busy !== null} />
          <button type="submit" className={secondaryButton} disabled={busy !== null || !code.trim()}>Look up</button>
        </form>
        <p className="mt-2 text-xs">Made with "Export profile as code" in those apps. Macheim itself makes files only.</p>
      </section>
      {busy && <p className="flex items-center gap-2"><Loader2 size={15} className="animate-spin" /> Checking the list against Thunderstore and Hexium…</p>}
    </SidePanel>
  );
}
