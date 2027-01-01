import { useEffect, useMemo } from "react";
import ModSearch from "./ModSearch";
import ModShelf from "./ModShelf";
import { GridSkeleton } from "../common/LoadingSkeleton";
import Nothing from "../common/Nothing";
import { useModStore } from "../../store/modStore";
import { loadCatalog } from "../../lib/catalog";
import CatalogStatus from "./CatalogStatus";

export default function ModGrid() {
  const packages = useModStore((s) => s.packages);
  const isLoading = useModStore((s) => s.isLoadingPackages);
  const failed = useModStore((s) => s.packageError !== null);

  useEffect(() => {
    if (useModStore.getState().packages.length === 0) void loadCatalog();
  }, []);

  // Everything that changes the list is a dependency here, the order too.
  const searchQuery = useModStore((s) => s.searchQuery);
  const sourceFilter = useModStore((s) => s.sourceFilter);
  const sortBy = useModStore((s) => s.sortBy);
  const sortDirection = useModStore((s) => s.sortDirection);
  const filtered = useMemo(
    () => useModStore.getState().getFilteredPackages(),
    [packages, searchQuery, sourceFilter, sortBy, sortDirection]
  );

  return (
    <div>
      <ModSearch
        label="Search mods"
        query={searchQuery}
        onQuery={useModStore.getState().setSearchQuery}
        sort={sortBy}
        onSort={useModStore.getState().setSortBy}
      />
      <CatalogStatus />

      {isLoading && packages.length === 0 ? (
        <GridSkeleton count={20} />
      ) : filtered.length > 0 ? (
        <ModShelf mods={filtered} view={`${searchQuery}|${sourceFilter}|${sortBy}|${sortDirection}`} />
      ) : failed && packages.length === 0 ? null : (
        <Nothing title="No mods found">Try adjusting your search or refresh the package list.</Nothing>
      )}
    </div>
  );
}
