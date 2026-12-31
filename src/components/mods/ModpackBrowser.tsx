import { useEffect, useMemo, useState } from "react";
import { GridSkeleton } from "../common/LoadingSkeleton";
import Nothing from "../common/Nothing";
import { useModStore } from "../../store/modStore";
import { loadCatalog } from "../../lib/catalog";
import CatalogStatus from "./CatalogStatus";
import ModSearch from "./ModSearch";
import ModShelf from "./ModShelf";
import type { SortOption, ThunderstorePackage } from "../../lib/types";

function isModpack(pkg: ThunderstorePackage): boolean {
  const name = pkg.name.toLowerCase();
  return (
    (pkg.categories ?? []).some((c) => c.toLowerCase() === "modpacks") ||
    name.includes("modpack") ||
    name.includes("mod pack") ||
    (pkg.description ?? "").toLowerCase().includes("modpack")
  );
}

const order: Record<SortOption, (a: ThunderstorePackage, b: ThunderstorePackage) => number> = {
  downloads: (a, b) => (b.downloads ?? 0) - (a.downloads ?? 0),
  updated: (a, b) => new Date(b.date_updated).getTime() - new Date(a.date_updated).getTime(),
  rating: (a, b) => b.rating_score - a.rating_score,
  name: (a, b) => a.name.localeCompare(b.name),
};

export default function ModpackBrowser() {
  const packages = useModStore((s) => s.packages);
  const sourceFilter = useModStore((s) => s.sourceFilter);
  const isLoading = useModStore((s) => s.isLoadingPackages);
  const failed = useModStore((s) => s.packageError !== null);
  const [search, setSearch] = useState("");
  const [sortBy, setSortBy] = useState<SortOption>("downloads");

  useEffect(() => {
    if (useModStore.getState().packages.length === 0) void loadCatalog();
  }, []);

  const modpacks = useMemo(
    () => packages.filter((pkg) => !pkg.is_deprecated && (sourceFilter === "all" || pkg.source === sourceFilter) && isModpack(pkg)),
    [packages, sourceFilter]
  );
  const shown = useMemo(() => {
    const q = search.trim() ? search.toLowerCase() : "";
    return modpacks
      .filter((pkg) => !q || [pkg.name, pkg.owner, pkg.description ?? ""].some((text) => text.toLowerCase().includes(q)))
      .sort(order[sortBy]);
  }, [modpacks, search, sortBy]);

  return (
    <div>
      <ModSearch label="Search modpacks" query={search} onQuery={setSearch} sort={sortBy} onSort={setSortBy}>
        <span className="ml-auto text-[13px] text-[var(--color-text-secondary)]">{shown.length.toLocaleString()} modpacks</span>
      </ModSearch>
      <CatalogStatus />

      {isLoading && packages.length === 0 ? (
        <GridSkeleton count={20} />
      ) : shown.length > 0 ? (
        <ModShelf mods={shown} view={`${search}|${sourceFilter}|${sortBy}`} pack />
      ) : failed && packages.length === 0 ? null : search ? (
        <Nothing title="No matching modpacks">Try a different search term.</Nothing>
      ) : (
        <Nothing title="No modpacks found">Modpacks will appear here when available on Thunderstore.</Nothing>
      )}
    </div>
  );
}
