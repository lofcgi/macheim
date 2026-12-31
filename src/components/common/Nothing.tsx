import type { ReactNode } from "react";

/** The pack goat, where a list has nothing to show. */
export default function Nothing({ title, asleep = false, children }: { title: string; asleep?: boolean; children?: ReactNode }) {
  return (
    <div className="flex flex-col items-center py-14 px-6 text-center">
      <i className={`goat ${asleep ? "goat-sleep" : ""}`} aria-hidden="true" />
      <h3 className="mt-4 mb-1 text-[34px] leading-none font-carved">{title}</h3>
      <p className="max-w-md text-sm text-[var(--color-text-secondary)]">{children}</p>
    </div>
  );
}
