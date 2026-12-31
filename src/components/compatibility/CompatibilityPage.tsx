import { Shield } from "lucide-react";
import { ShaderHelperCard } from "./ShaderHelper";

export default function CompatibilityPage() {
  return (
    <div className="max-w-3xl space-y-5">
      <div>
        <h3 className="text-lg font-semibold flex items-center gap-2"><Shield size={20} /> Mac Compatibility</h3>
        <p className="text-sm text-[var(--color-text-secondary)] mt-1">What to do when modded items look wrong on a Mac.</p>
      </div>
      <ShaderHelperCard />
      <section className="rounded-xl border border-[var(--color-border-default)] bg-[var(--color-bg-card)] p-5 space-y-2 text-sm text-[var(--color-text-secondary)]">
        <h4 className="font-semibold text-[var(--color-text-primary)]">Still pink?</h4>
        <p>Update ShaderHelperForMac and the mod first. If it stays pink, tell the author of ShaderHelperForMac which mod and which object it is.</p>
      </section>
    </div>
  );
}
