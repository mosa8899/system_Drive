interface SystemDriveAdminOperationalCollectionCardProps<T> {
  title: string;
  description: string;
  items: T[];
  isPending: boolean;
  error?: Error;
  emptyLabel: string;
  renderItem: (item: T) => React.ReactNode;
}

/** Renders a compact operational collection with explicit loading/error/empty states. */
export function SystemDriveAdminOperationalCollectionCard<T>({
  title,
  description,
  items,
  isPending,
  error,
  emptyLabel,
  renderItem,
}: SystemDriveAdminOperationalCollectionCardProps<T>) {
  return (
    <section className="admin-card" aria-labelledby={`${title}-heading`}>
      <div className="admin-card-heading">
        <div>
          <h2 id={`${title}-heading`}>{title}</h2>
          <p>{description}</p>
        </div>
        <span className="admin-card-count">{isPending ? '…' : items.length}</span>
      </div>
      {isPending && <p className="admin-muted">جارِ تحميل الحقيقة من الخادم…</p>}
      {!isPending && error && <p className="admin-error">تعذر تحميل هذا القسم: {error.message}</p>}
      {!isPending && !error && items.length === 0 && <p className="admin-muted">{emptyLabel}</p>}
      {!isPending && !error && items.length > 0 && <div className="admin-card-list">{items.slice(0, 5).map(renderItem)}</div>}
    </section>
  );
}
