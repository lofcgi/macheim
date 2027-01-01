import { useModStore } from "../../store/modStore";

export default function CatalogFilter() {
  const source = useModStore(s => s.sourceFilter);
  const setSource = useModStore(s => s.setSourceFilter);
  return <>
    <div className="field w-max">
      <label htmlFor="catalog-filter" className="text-[13px]">Mod source</label>
      <select id="catalog-filter" value={source} onChange={e => setSource(e.target.value as typeof source)}>
        <option value="all">All sources</option>
        <option value="thunderstore">Thunderstore</option>
        <option value="hexium">Hexium</option>
      </select>
    </div>
    <details className="about">
      <summary>About sources</summary>
      <p>Both sources install into this profile. Updates keep each mod's original source. New dependencies prefer the selected mod's source; dependencies only available on the other source use that source. Conflicting versions stop installation.</p>
    </details>
  </>;
}
