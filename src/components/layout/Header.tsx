import { RefreshCw } from "lucide-react";
import { useAppStore } from "../../store/appStore";

const pageTitles: Record<string, string> = {
  browse: "Browse Mods",
  installed: "Installed Mods",
  modpacks: "Modpacks",
  config: "Config Editor",
  compatibility: "Mac Compatibility",
  profiles: "Profiles",
  settings: "Settings",
  setup: "Setup",
};

interface HeaderProps {
  onRefresh?: () => void;
  isRefreshing?: boolean;
}

export default function Header({ onRefresh, isRefreshing }: HeaderProps) {
  const currentPage = useAppStore((s) => s.currentPage);

  return (
    <header className="h-13 shrink-0 flex items-center gap-4 px-5 bg-[var(--color-bg-primary)]">
      <h2 className="font-display text-[27px] font-semibold leading-none whitespace-nowrap">
        {pageTitles[currentPage] ?? "Macheim"}
      </h2>

      <div className="flex-1" />
      {(currentPage === "browse" || currentPage === "modpacks") && <span className="text-xs text-[var(--color-text-muted)]">Thunderstore + Hexium</span>}

      {onRefresh && (
        <button
          onClick={onRefresh}
          disabled={isRefreshing}
          className="plank plank-stone plank-small"
          title="Refresh"
        >
          <RefreshCw
            size={14}
            className={isRefreshing ? "animate-spin" : ""}
          />
          {isRefreshing ? "Refreshing..." : "Refresh"}
        </button>
      )}
    </header>
  );
}
