import { Search } from "lucide-react";
import { useModStore } from "../../store/modStore";
import type { SortOption } from "../../lib/types";
import CatalogFilter from "./CatalogFilter";

const sortTabs: { value: SortOption; label: string }[] = [
  { value: "downloads", label: "Popular" },
  { value: "updated", label: "Newest" },
  { value: "rating", label: "Top Rated" },
  { value: "name", label: "A-Z" },
];

export default function ModSearch() {
  const sortBy = useModStore((s) => s.sortBy);
  const setSortBy = useModStore((s) => s.setSortBy);
  const searchQuery = useModStore((s) => s.searchQuery);
  const setSearchQuery = useModStore((s) => s.setSearchQuery);

  return (
    <div className="bar">
      <label className="field flex-1 min-w-48">
        <Search size={16} className="shrink-0" />
        <input
          type="text"
          value={searchQuery}
          onChange={(e) => setSearchQuery(e.target.value)}
          placeholder="Search mods..."
          aria-label="Search mods"
        />
      </label>
      <div className="flex items-center gap-1" role="group" aria-label="Sort by">
        {sortTabs.map((tab) => (
          <button key={tab.value} onClick={() => setSortBy(tab.value)} aria-pressed={sortBy === tab.value} className="sort">
            {tab.label}
          </button>
        ))}
      </div>
      <CatalogFilter />
    </div>
  );
}
