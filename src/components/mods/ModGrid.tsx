import { memo, useEffect, useMemo, useState } from "react";
import { ChevronDown } from "lucide-react";
import ModCard from "./ModCard";
import ModSearch from "./ModSearch";
import { GridSkeleton } from "../common/LoadingSkeleton";
import { useModStore } from "../../store/modStore";
import { loadCatalog } from "../../lib/catalog";
import CatalogStatus from "./CatalogStatus";
import type { ThunderstorePackage } from "../../lib/types";

const PAGE_SIZE = 48;

/** One page of the list in a grid of its own, so the others are left alone when an icon or a new page loads. */
const Page = memo(function Page({ all, from }: { all: ThunderstorePackage[]; from: number }) {
  return (
    <div className="shelf">
      {all.slice(from, from + PAGE_SIZE).map((pkg) => (
        <ModCard key={`${pkg.source}:${pkg.full_name}`} pkg={pkg} />
      ))}
    </div>
  );
});

export default function ModGrid() {
  const packages = useModStore((s) => s.packages);
  const isLoading = useModStore((s) => s.isLoadingPackages);
  const failed = useModStore((s) => s.packageError !== null);
  const [displayCount, setDisplayCount] = useState(PAGE_SIZE);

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
  useEffect(() => {
    setDisplayCount(PAGE_SIZE);
  }, [searchQuery, sourceFilter, sortBy, sortDirection]);

  const pages = Array.from({ length: Math.ceil(Math.min(displayCount, filtered.length) / PAGE_SIZE) }, (_, i) => i * PAGE_SIZE);
  const hasMore = displayCount < filtered.length;
  const loadingFirst = isLoading && packages.length === 0;

  return (
    <div>
      <ModSearch />
      <CatalogStatus />

      {loadingFirst ? (
        <GridSkeleton count={20} />
      ) : failed && packages.length === 0 ? null : filtered.length === 0 ? (
        <div className="flex flex-col items-center py-16 px-6 text-center">
          <i className="goat" aria-hidden="true" />
          <h3 className="mt-4 mb-1 text-[34px] leading-none font-carved">No mods found</h3>
          <p className="text-sm text-[var(--color-text-secondary)]">
            Try adjusting your search or refresh the package list.
          </p>
        </div>
      ) : (
        <>
          {pages.map((from) => <Page key={from} all={filtered} from={from} />)}

          {hasMore && (
            <div className="flex justify-center py-5">
              <button onClick={() => setDisplayCount((c) => c + PAGE_SIZE)} className="plank plank-stone">
                <ChevronDown size={16} />
                Load More ({(filtered.length - displayCount).toLocaleString()} remaining)
              </button>
            </div>
          )}
        </>
      )}
    </div>
  );
}
