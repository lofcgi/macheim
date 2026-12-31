interface SkeletonProps {
  className?: string;
}

function Skeleton({ className = "" }: SkeletonProps) {
  return (
    <div
      className={`rounded bg-[var(--color-bg-elevated)] animate-pulse ${className}`}
    />
  );
}

export function ListSkeleton({ rows = 5 }: { rows?: number }) {
  return (
    <div className="ledger">
      {Array.from({ length: rows }).map((_, i) => (
        <div key={i} className="row">
          <Skeleton className="w-7 h-7" />
          <Skeleton className="what h-4 w-1/2" />
          <Skeleton className="h-3 w-16" />
          <Skeleton className="who h-3 w-2/3" />
          <Skeleton className="w-9 h-5" />
        </div>
      ))}
    </div>
  );
}

export function GridSkeleton({ count = 6 }: { count?: number }) {
  return (
    <div className="shelf">
      {Array.from({ length: count }).map((_, i) => (
        <div key={i} className="row">
          <Skeleton className="w-11 h-11 shrink-0" />
          <div className="flex-1 min-w-0 space-y-2">
            <Skeleton className="h-4 w-1/3" />
            <Skeleton className="h-3 w-5/6" />
          </div>
        </div>
      ))}
    </div>
  );
}

export default Skeleton;
