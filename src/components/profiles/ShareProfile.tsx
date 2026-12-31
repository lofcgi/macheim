import { useEffect, useMemo, useState } from "react";
import { confirm, save } from "@tauri-apps/plugin-dialog";
import { AlertTriangle, ChevronDown, ChevronRight, Loader2 } from "lucide-react";
import type { Profile, ProfileExportPreview } from "../../lib/types";
import { createProfileCode, exportProfile, previewProfileExport } from "../../lib/tauri";
import { formatSize, plural } from "../../lib/format";
import { useAppStore } from "../../store/appStore";
import SidePanel, { listBox, noteBox, primaryButton, secondaryButton } from "../common/SidePanel";

type SharedFile = ProfileExportPreview["files"][number];

const MAIN_FOLDER = "Main settings folder";

/** Mods keep their files in a folder of their own, so folders are what people recognize. */
function groupByFolder(files: SharedFile[]): [string, SharedFile[]][] {
  const groups = new Map<string, SharedFile[]>();
  for (const file of files) {
    const folder = file.path.includes("/") ? file.path.split("/")[0] : MAIN_FOLDER;
    groups.set(folder, [...(groups.get(folder) ?? []), file]);
  }
  return [...groups].sort(([a], [b]) => Number(b === MAIN_FOLDER) - Number(a === MAIN_FOLDER) || a.localeCompare(b));
}

export default function ShareProfile({ profile, onClose }: { profile: Profile; onClose: () => void }) {
  const addToast = useAppStore((s) => s.addToast);
  const [preview, setPreview] = useState<ProfileExportPreview | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [ticked, setTicked] = useState<Set<string>>(new Set());
  const [open, setOpen] = useState<string | null>(null);
  const [saving, setSaving] = useState<"file" | "code" | null>(null);
  const [code, setCode] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    let cancelled = false;
    previewProfileExport(profile.name).then(
      (data) => {
        if (cancelled) return;
        setPreview(data);
        setTicked(new Set(data.files.filter((f) => !f.warning).map((f) => f.path)));
      },
      (err) => { if (!cancelled) setError(String(err)); },
    );
    return () => { cancelled = true; };
  }, [profile.name]);

  const flagged = useMemo(() => preview?.files.filter((f) => f.warning) ?? [], [preview]);
  const groups = useMemo(() => groupByFolder(preview?.files.filter((f) => !f.warning) ?? []), [preview]);
  const size = preview?.files.filter((f) => ticked.has(f.path)).reduce((sum, f) => sum + f.size, 0) ?? 0;

  const tick = (files: SharedFile[], on: boolean) => {
    const next = new Set(ticked);
    for (const file of files) {
      if (on) next.add(file.path);
      else next.delete(file.path);
    }
    setTicked(next);
  };

  const handleSave = async () => {
    setError(null);
    try {
      const path = await save({
        title: "Save profile file",
        defaultPath: `${profile.name}.r2z`,
        filters: [{ name: "Mod profile", extensions: ["r2z"] }],
      });
      if (!path) return;
      setSaving("file");
      await exportProfile(profile.name, path, [...ticked]);
      addToast({ type: "success", message: `Saved ${path.split("/").pop()}. Your friend opens it with Import on this page.`, duration: 8000 });
      onClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setSaving(null);
    }
  };

  const handleCode = async () => {
    setError(null);
    try {
      const settings = ticked.size ? ` and ${plural(ticked.size, "settings file")}` : "";
      if (!await confirm(`Upload the mod list${settings} to thunderstore.io?\n\nAnyone who has the code can read them. You can't delete them later.`, { title: "Make a profile code", kind: "warning" })) return;
      setSaving("code");
      setCode(await createProfileCode(profile.name, [...ticked]));
    } catch (err) {
      setError(String(err));
    } finally {
      setSaving(null);
    }
  };

  const copyCode = async () => {
    try {
      await navigator.clipboard.writeText(code ?? "");
      setCopied(true);
    } catch (err) {
      setError(`Could not copy: ${err}`);
    }
  };

  if (code) {
    return (
      <SidePanel
        title={`Share "${profile.name}"`}
        onClose={onClose}
        footer={
          <>
            <button className={secondaryButton} onClick={onClose}>Close</button>
            <button className={primaryButton} onClick={() => void copyCode()}>{copied ? "Copied" : "Copy code"}</button>
          </>
        }
      >
        <p>Send this code to your friends. They enter it in Macheim, r2modman, Thunderstore Mod Manager or Gale, under Import.</p>
        <p className="select-text break-all rounded-lg bg-[var(--color-bg-input)] p-3 font-mono text-[var(--color-text-primary)]">{code}</p>
        <p>Codes stop working after some time. Save a file if you want to keep the profile.</p>
        {error && <p role="alert" className="text-[var(--color-error)] break-words">{error}</p>}
      </SidePanel>
    );
  }

  const fileRow = (file: SharedFile) => (
    <label key={file.path} className="flex items-start gap-2.5 px-3 py-2 cursor-pointer">
      <input type="checkbox" className="mt-0.5" checked={ticked.has(file.path)} onChange={(e) => tick([file], e.target.checked)} />
      <span className="min-w-0 flex-1">
        <span className="block break-all text-[var(--color-text-primary)]">{file.path}</span>
        {file.warning && <span className="block text-xs text-[var(--color-warning)]">{file.warning}</span>}
      </span>
      <span className="shrink-0 text-xs text-[var(--color-text-muted)]">{formatSize(file.size)}</span>
    </label>
  );

  return (
    <SidePanel
      title={`Share "${profile.name}"`}
      onClose={onClose}
      busy={saving !== null}
      footer={
        <>
          <button className={secondaryButton} onClick={onClose} disabled={saving !== null}>Cancel</button>
          <button className={secondaryButton} onClick={() => void handleCode()} disabled={!preview || preview.mods === 0 || saving !== null}>
            {saving === "code" && <Loader2 size={15} className="animate-spin" />}
            Make a code…
          </button>
          <button className={primaryButton} onClick={handleSave} disabled={!preview || preview.mods === 0 || saving !== null}>
            {saving === "file" && <Loader2 size={15} className="animate-spin" />}
            Save file…
          </button>
        </>
      }
    >
      <p>
        Makes one file with your mod list, the exact versions and the settings you choose below. The mods
        themselves are not in it: your friend's Macheim downloads them. The file is in the format of r2modman and
        Gale, so friends on Windows can use it too. A code does the same through Thunderstore's server.
      </p>
      {error && <p role="alert" className="text-[var(--color-error)] break-words">{error}</p>}
      {!preview && !error && <p className="flex items-center gap-2"><Loader2 size={15} className="animate-spin" /> Checking the settings files…</p>}
      {preview && (
        <>
          <p className="text-[var(--color-text-primary)]">
            {plural(preview.mods, "mod")} · {plural(ticked.size, "settings file")} ({formatSize(size)})
          </p>
          {preview.manual.length > 0 && (
            <p>
              <span className="text-[var(--color-text-primary)]">Installed by hand, so only the name goes in the file: </span>
              {preview.manual.join(", ")}
            </p>
          )}

          {preview.files.length > 0 && (
            <div className={noteBox}>
              <p className="flex gap-2 font-medium"><AlertTriangle size={16} className="mt-0.5 shrink-0 text-[var(--color-warning)]" /> Settings can hold private things</p>
              <p className="mt-1 text-[var(--color-text-secondary)]">
                Server passwords, keys or folder names from your Mac may be in these files, and anyone who gets the
                file can read them. Macheim looks for the common ones but can miss some. Untick what you don't want to share.
              </p>
            </div>
          )}

          {flagged.length > 0 && (
            <section>
              <h3 className="mb-2 font-medium text-[var(--color-text-primary)]">Check these first (not included unless you tick them)</h3>
              <div className={listBox}>{flagged.map(fileRow)}</div>
            </section>
          )}

          {groups.length > 0 && (
            <section>
              <div className="mb-2 flex items-center justify-between">
                <h3 className="font-medium text-[var(--color-text-primary)]">Settings</h3>
                <span className="flex gap-3 text-xs">
                  <button className="underline cursor-pointer" onClick={() => tick(groups.flatMap(([, files]) => files), true)}>Tick all</button>
                  <button className="underline cursor-pointer" onClick={() => setTicked(new Set())}>Untick all</button>
                </span>
              </div>
              <div className={listBox}>
                {groups.map(([folder, files]) => {
                  const count = files.filter((f) => ticked.has(f.path)).length;
                  const isOpen = open === folder;
                  return (
                    <div key={folder}>
                      <div className="flex items-center gap-2.5 px-3 py-2">
                        <input
                          type="checkbox"
                          aria-label={folder}
                          checked={count === files.length}
                          ref={(box) => { if (box) box.indeterminate = count > 0 && count < files.length; }}
                          onChange={(e) => tick(files, e.target.checked)}
                        />
                        <button className="flex min-w-0 flex-1 items-center gap-1.5 text-left cursor-pointer" aria-expanded={isOpen} onClick={() => setOpen(isOpen ? null : folder)}>
                          {isOpen ? <ChevronDown size={14} /> : <ChevronRight size={14} />}
                          <span className="truncate text-[var(--color-text-primary)]">{folder}</span>
                        </button>
                        <span className="shrink-0 text-xs text-[var(--color-text-muted)]">{count} of {plural(files.length, "file")}</span>
                      </div>
                      {isOpen && <div className="max-h-72 overflow-y-auto border-t border-[var(--color-border-subtle)] bg-[var(--color-bg-input)] pl-5">{files.map(fileRow)}</div>}
                    </div>
                  );
                })}
              </div>
            </section>
          )}

          {preview.left_out.length > 0 && (
            <details>
              <summary className="cursor-pointer">{plural(preview.left_out.length, "file")} always left out (programs, caches, loader settings)</summary>
              <ul className="mt-2 space-y-1 text-xs">
                {preview.left_out.map((f) => <li key={f.path} className="break-all">{f.path}: {f.reason}</li>)}
              </ul>
            </details>
          )}
        </>
      )}
    </SidePanel>
  );
}
