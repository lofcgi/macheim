import { useState, useEffect, useCallback } from "react";
import { Loader2, RotateCcw, Save } from "lucide-react";
import { useAppStore } from "../../store/appStore";
import Nothing from "../common/Nothing";
import { getConfigFiles, getConfig, saveConfig } from "../../lib/tauri";
import type {
  ConfigFile,
  ConfigFileSummary,
  ConfigEntry,
  ConfigSection,
} from "../../lib/types";

export default function ConfigEditor() {
  const addToast = useAppStore((s) => s.addToast);

  const [configFiles, setConfigFiles] = useState<ConfigFileSummary[]>([]);
  const [selectedFile, setSelectedFile] = useState<ConfigFile | null>(null);
  const [isLoadingFiles, setIsLoadingFiles] = useState(true);
  const [isLoadingConfig, setIsLoadingConfig] = useState(false);
  const [configError, setConfigError] = useState<string | null>(null);
  const [isSaving, setIsSaving] = useState(false);
  const [editedEntries, setEditedEntries] = useState<Map<string, string>>(
    new Map()
  );

  // Load config file list
  useEffect(() => {
    async function load() {
      setIsLoadingFiles(true);
      try {
        const files = await getConfigFiles();
        setConfigFiles(files);
      } catch {
        // Backend may not support this yet
        setConfigFiles([]);
      } finally {
        setIsLoadingFiles(false);
      }
    }
    load();
  }, []);

  const handleSelectFile = useCallback(
    async (file: ConfigFileSummary) => {
      setIsLoadingConfig(true);
      setSelectedFile(null);
      setConfigError(null);
      setEditedEntries(new Map());
      try {
        const detail = await getConfig(file.path);
        setSelectedFile(detail);
      } catch (err) {
        const message = err instanceof Error ? err.message : String(err);
        setConfigError(message);
        addToast({
          type: "error",
          message: `Failed to load config: ${message}`,
        });
      } finally {
        setIsLoadingConfig(false);
      }
    },
    [addToast]
  );

  const handleEntryChange = (
    sectionName: string,
    key: string,
    value: string
  ) => {
    const entryKey = `${sectionName}::${key}`;
    setEditedEntries((prev) => {
      const next = new Map(prev);
      next.set(entryKey, value);
      return next;
    });
  };

  const getEntryValue = (
    sectionName: string,
    entry: ConfigEntry
  ): string => {
    const key = `${sectionName}::${entry.key}`;
    return editedEntries.get(key) ?? entry.value;
  };

  const handleSave = async () => {
    if (!selectedFile) return;

    setIsSaving(true);
    try {
      const updatedConfig: ConfigFile = {
        ...selectedFile,
        sections: selectedFile.sections.map((section) => ({
          ...section,
          entries: section.entries.map((entry) => {
            const key = `${section.name}::${entry.key}`;
            const newVal = editedEntries.get(key);
            return {
              ...entry,
              value: newVal ?? entry.value,
            };
          }),
        })),
      };

      // Only the edited values: the file may have changed on disk since it was opened.
      await saveConfig({
        ...updatedConfig,
        sections: updatedConfig.sections.map((section) => ({
          ...section,
          entries: section.entries.filter((entry) => editedEntries.has(`${section.name}::${entry.key}`)),
        })),
      });
      setSelectedFile(updatedConfig);
      setEditedEntries(new Map());
      addToast({ type: "success", message: "Config saved." });
    } catch (err) {
      addToast({
        type: "error",
        message: `Failed to save config: ${err}`,
      });
    } finally {
      setIsSaving(false);
    }
  };

  const handleReset = () => {
    setEditedEntries(new Map());
  };

  const hasChanges = editedEntries.size > 0;

  const renderInput = (
    section: ConfigSection,
    entry: ConfigEntry
  ) => {
    const value = getEntryValue(section.name, entry);
    const settingType = entry.setting_type?.toLowerCase() ?? "";
    const acceptableValues = entry.acceptable_values
      ?.split(",")
      .map((item) => item.trim())
      .filter(Boolean);
    const rangeMatch = entry.acceptable_value_range?.match(
      /^from\s+(.+?)\s+to\s+(.+)$/i
    );
    const acceptableRange = rangeMatch
      ? ([rangeMatch[1].trim(), rangeMatch[2].trim()] as const)
      : null;

    const common = { "aria-label": entry.key, value };
    const change = (next: string) => handleEntryChange(section.name, entry.key, next);

    if (settingType === "boolean" || settingType === "bool") {
      const isTrue = value.toLowerCase() === "true";
      return <button role="switch" aria-checked={isTrue} aria-label={entry.key} onClick={() => change(isTrue ? "false" : "true")} className="bolt" />;
    }

    if (acceptableValues && acceptableValues.length > 0) {
      return (
        <select {...common} onChange={(e) => change(e.target.value)} className="input w-full">
          {acceptableValues.map((av) => <option key={av} value={av}>{av}</option>)}
        </select>
      );
    }

    if (["int", "float", "single", "double"].some((type) => settingType.includes(type))) {
      return (
        <>
          <input {...common} type="number" onChange={(e) => change(e.target.value)} min={acceptableRange?.[0]} max={acceptableRange?.[1]} className="input w-full" />
          {acceptableRange && <p className="mt-1 text-xs text-[var(--color-text-muted)]">[{acceptableRange[0]} - {acceptableRange[1]}]</p>}
        </>
      );
    }

    return <input {...common} type="text" onChange={(e) => change(e.target.value)} className="input w-full" />;
  };

  return (
    <div className="flex h-full">
      <div className="flex w-[clamp(200px,28%,300px)] shrink-0 flex-col border-r-2 border-[var(--color-border-subtle)]">
        <h3 className="flex h-12 shrink-0 items-center px-5 text-[13px] text-[var(--color-text-secondary)] border-b-2 border-[var(--color-border-subtle)]">Config Files</h3>
        <div className="flex-1 overflow-y-auto">
          {isLoadingFiles ? (
            <Loader2 size={20} className="mx-auto my-8 animate-spin text-[var(--color-text-muted)]" />
          ) : configFiles.length === 0 ? (
            <p className="px-5 py-4 text-[13px] text-[var(--color-text-secondary)]">No config files found. Install some mods first.</p>
          ) : (
            configFiles.map((file) => (
              <button
                key={file.filename}
                onClick={() => handleSelectFile(file)}
                aria-current={selectedFile?.filename === file.filename || undefined}
                title={file.filename}
                className="pick"
              >
                {file.filename}
              </button>
            ))
          )}
        </div>
      </div>

      <div className="flex min-w-0 flex-1 flex-col">
        {isLoadingConfig ? (
          <Loader2 size={24} className="m-auto animate-spin text-[var(--color-text-muted)]" />
        ) : configError ? (
          <div className="m-auto max-w-md px-6 text-center">
            <h3 className="mb-1 font-display text-[23px] font-semibold">Could not load config file</h3>
            <p className="problem text-sm">{configError}</p>
          </div>
        ) : !selectedFile ? (
          <div className="m-auto"><Nothing title="Select a config file" asleep>Choose a config file from the left to edit its settings.</Nothing></div>
        ) : (
          <>
            <div className="flex h-12 shrink-0 items-center gap-2 px-5 pb-1.5 border-b-2 border-[var(--color-border-subtle)]">
              <div className="min-w-0 flex-1">
                <h3 className="truncate font-display text-[20px] leading-tight font-semibold">{selectedFile.filename.replace(/\.cfg$/i, "")}</h3>
                <p className="truncate text-xs text-[var(--color-text-muted)]">{selectedFile.filename}</p>
              </div>
              <button onClick={handleReset} disabled={!hasChanges} className="plank plank-stone plank-small"><RotateCcw size={13} /> Reset</button>
              <button onClick={handleSave} disabled={!hasChanges || isSaving} className="plank plank-small">
                {isSaving ? <Loader2 size={13} className="animate-spin" /> : <Save size={13} />} Save
              </button>
            </div>

            <div className="flex-1 overflow-y-auto pb-6">
              {selectedFile.sections.length === 0 ? (
                <p className="px-5 py-10 text-center text-sm text-[var(--color-text-secondary)]">No editable settings found in this file.</p>
              ) : (
                selectedFile.sections.map((section) => (
                  <section key={section.name}>
                    <h4 className="px-5 pt-5 pb-1.5 font-display text-[18px] font-semibold text-[var(--color-accent-primary)]">{section.name}</h4>
                    {section.entries.map((entry) => (
                      <div key={`${section.name}-${entry.key}`} className="entry">
                        <div className="min-w-0">
                          <p className="font-semibold break-words text-[var(--color-text-primary)]">
                            {entry.key}
                            {entry.default_value && <span className="ml-2 text-xs font-normal text-[var(--color-text-muted)]">default: {entry.default_value}</span>}
                          </p>
                          {entry.description && <p className="text-[13px] leading-snug text-[var(--color-text-secondary)] whitespace-pre-line break-words">{entry.description}</p>}
                        </div>
                        <div>{renderInput(section, entry)}</div>
                      </div>
                    ))}
                  </section>
                ))
              )}
            </div>
          </>
        )}
      </div>
    </div>
  );
}
