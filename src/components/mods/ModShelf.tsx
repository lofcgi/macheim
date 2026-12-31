import { memo, useEffect, useState } from "react";
import { ChevronDown } from "lucide-react";
import ModCard from "./ModCard";
import type { ThunderstorePackage } from "../../lib/types";

const PAGE_SIZE = 48;

interface PageProps {
  mods: ThunderstorePackage[];
  from: number;
  pack: boolean;
}

/** One page of the list in a grid of its own, so the others are left alone when an icon or a new page loads. */
const Page = memo(function Page({ mods, from, pack }: PageProps) {
  return (
    <div className="shelf">
      {mods.slice(from, from + PAGE_SIZE).map((pkg) => (
        <ModCard key={`${pkg.source}:${pkg.full_name}`} pkg={pkg} pack={pack} />
      ))}
    </div>
  );
});

interface ModShelfProps {
  mods: ThunderstorePackage[];
  /** Search and order: the list starts again from its first page when this changes. */
  view: string;
  pack?: boolean;
}

/** The catalog list of Browse Mods and Modpacks. */
export default function ModShelf({ mods, view, pack = false }: ModShelfProps) {
  const [count, setCount] = useState(PAGE_SIZE);
  useEffect(() => setCount(PAGE_SIZE), [view]);

  const pages = Array.from({ length: Math.ceil(Math.min(count, mods.length) / PAGE_SIZE) }, (_, i) => i * PAGE_SIZE);
  return (
    <>
      {pages.map((from) => <Page key={from} mods={mods} from={from} pack={pack} />)}
      {count < mods.length && (
        <div className="flex justify-center py-5">
          <button onClick={() => setCount((c) => c + PAGE_SIZE)} className="plank plank-stone">
            <ChevronDown size={16} />
            Load More ({(mods.length - count).toLocaleString()} remaining)
          </button>
        </div>
      )}
    </>
  );
}
