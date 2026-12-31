import { useModStore } from "../../store/modStore";
import { loadCatalog } from "../../lib/catalog";

export default function CatalogStatus() {
  const error = useModStore(s => s.packageError);
  const loading = useModStore(s => s.isLoadingPackages);
  const showing = useModStore(s => s.packages.length > 0);
  if (!error) return loading && showing ? <p role="status" className="px-5 py-2 text-[13px] text-[var(--color-text-muted)]">Showing the list from last time while the new one downloads…</p> : null;
  return <div role="alert" className="m-5 border border-[var(--color-error)] p-4 text-sm">
    <p>Could not refresh the mod catalog: {error}</p>
    <p>Your installed mods are unchanged. Check your connection, then retry.</p>
    <button disabled={loading} onClick={() => void loadCatalog(true)} className="plank plank-stone plank-small mt-3">Retry catalog download</button>
  </div>;
}
