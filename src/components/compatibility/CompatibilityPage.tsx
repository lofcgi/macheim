import { ShaderHelperCard } from "./ShaderHelper";

export default function CompatibilityPage() {
  return (
    <div className="settings">
      <p className="px-5 pb-3 text-[13px] text-[var(--color-text-secondary)] border-b-2 border-[var(--color-border-subtle)]">What to do when modded items look wrong on a Mac.</p>
      <ShaderHelperCard />
      <section className="setting">
        <h3>Still pink?</h3>
        <p>Update ShaderHelperForMac and the mod first. If it stays pink, tell the author of ShaderHelperForMac which mod and which object it is.</p>
      </section>
    </div>
  );
}
