import type { ReactNode } from "react";
import { Search } from "lucide-react";
import type { SortOption } from "../../lib/types";
import CatalogFilter from "./CatalogFilter";

const sortTabs: { value: SortOption; label: string }[] = [
  { value: "downloads", label: "Popular" },
  { value: "updated", label: "Newest" },
  { value: "rating", label: "Top Rated" },
  { value: "name", label: "A-Z" },
];

interface ModSearchProps {
  label: string;
  query: string;
  onQuery: (query: string) => void;
  sort: SortOption;
  onSort: (sort: SortOption) => void;
  children?: ReactNode;
}

/** Search, order and source, above the lists of Browse Mods and Modpacks. */
export default function ModSearch({ label, query, onQuery, sort, onSort, children }: ModSearchProps) {
  return (
    <div className="bar">
      <label className="field flex-1 min-w-48">
        <Search size={16} className="shrink-0" />
        <input type="text" value={query} onChange={(e) => onQuery(e.target.value)} placeholder={`${label}...`} aria-label={label} />
      </label>
      <div className="flex items-center gap-1" role="group" aria-label="Sort by">
        {sortTabs.map((tab) => (
          <button key={tab.value} onClick={() => onSort(tab.value)} aria-pressed={sort === tab.value} className="sort">
            {tab.label}
          </button>
        ))}
      </div>
      <CatalogFilter />
      {children}
    </div>
  );
}
