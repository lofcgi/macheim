interface ProgressBarProps {
  value: number;
  max?: number;
  label?: string;
  showPercentage?: boolean;
  indeterminate?: boolean;
  className?: string;
}

export default function ProgressBar({
  value,
  max = 100,
  label,
  showPercentage = true,
  indeterminate = false,
  className = "",
}: ProgressBarProps) {
  const percentage = Math.min(Math.round((value / max) * 100), 100);

  return (
    <div className={`w-full ${className}`}>
      {(label || showPercentage) && (
        <div className="flex items-center justify-between mb-1.5">
          {label && (
            <span className="text-sm text-[var(--color-text-secondary)]">
              {label}
            </span>
          )}
          {showPercentage && !indeterminate && (
            <span className="text-sm font-medium text-[var(--color-text-primary)]">
              {percentage}%
            </span>
          )}
        </div>
      )}
      <div className="h-2.5 overflow-hidden bg-[var(--color-bg-input)] shadow-[inset_0_0_0_1px_var(--color-border-default)]">
        {indeterminate ? (
          <div className="h-full w-2/5 bg-[var(--color-accent-primary)] animate-[indeterminate_1.5s_ease-in-out_infinite]" />
        ) : (
          <div className="h-full bg-[var(--color-accent-primary)] transition-[width] duration-300 ease-out" style={{ width: `${percentage}%` }} />
        )}
      </div>
    </div>
  );
}
