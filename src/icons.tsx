interface IconProps {
  className?: string;
}

function iconClass(className: string | undefined, fallback: string): string {
  return `apix-icon ${className ?? fallback}`;
}

const baseProps = {
  viewBox: '0 0 24 24',
  fill: 'none',
  stroke: 'currentColor',
  strokeWidth: 1.75,
  strokeLinecap: 'round' as const,
  strokeLinejoin: 'round' as const,
};

export function RequestsIcon({ className }: IconProps) {
  return (
    <svg
      {...baseProps}
      aria-hidden="true"
      focusable="false"
      className={iconClass(className, 'icon-lg')}
    >
      <rect x="3" y="4" width="18" height="16" rx="2" />
      <path d="M3 9h18M9 9v11" />
    </svg>
  );
}

export function HistoryIcon({ className }: IconProps) {
  return (
    <svg
      {...baseProps}
      aria-hidden="true"
      focusable="false"
      className={iconClass(className, 'icon-lg')}
    >
      <path d="M3 12a9 9 0 1 0 3-6.7" />
      <path d="M3 4v5h5" />
      <path d="M12 7v5l3 2" />
    </svg>
  );
}

export function RefreshIcon({ className }: IconProps) {
  return (
    <svg
      {...baseProps}
      aria-hidden="true"
      focusable="false"
      className={iconClass(className, 'icon-md')}
    >
      <path d="M20 12a8 8 0 1 1-2.34-5.66" />
      <path d="M20 4v5h-5" />
    </svg>
  );
}

export function CloseIcon({ className }: IconProps) {
  return (
    <svg
      {...baseProps}
      aria-hidden="true"
      focusable="false"
      className={iconClass(className, 'icon-md')}
    >
      <path d="M6 6l12 12M18 6L6 18" />
    </svg>
  );
}

export function SuccessIcon({ className }: IconProps) {
  return (
    <svg
      {...baseProps}
      aria-hidden="true"
      focusable="false"
      className={iconClass(className, 'icon-md')}
    >
      <circle cx="12" cy="12" r="9" />
      <path d="M8 12l3 3 5-6" />
    </svg>
  );
}

export function ErrorIcon({ className }: IconProps) {
  return (
    <svg
      {...baseProps}
      aria-hidden="true"
      focusable="false"
      className={iconClass(className, 'icon-md')}
    >
      <circle cx="12" cy="12" r="9" />
      <path d="M12 8v5M12 16h.01" />
    </svg>
  );
}

export function InfoIcon({ className }: IconProps) {
  return (
    <svg
      {...baseProps}
      aria-hidden="true"
      focusable="false"
      className={iconClass(className, 'icon-md')}
    >
      <circle cx="12" cy="12" r="9" />
      <path d="M12 11v5M12 8h.01" />
    </svg>
  );
}

export function WarningIcon({ className }: IconProps) {
  return (
    <svg
      {...baseProps}
      aria-hidden="true"
      focusable="false"
      className={iconClass(className, 'icon-md')}
    >
      <path d="M12 4l9 16H3z" />
      <path d="M12 10v4M12 17h.01" />
    </svg>
  );
}

export function LockIcon({ className }: IconProps) {
  return (
    <svg
      {...baseProps}
      aria-hidden="true"
      focusable="false"
      className={iconClass(className, 'icon-sm')}
    >
      <rect x="5" y="11" width="14" height="9" rx="2" />
      <path d="M8 11V8a4 4 0 0 1 8 0v3" />
    </svg>
  );
}

export function SaveIcon({ className }: IconProps) {
  return (
    <svg
      {...baseProps}
      aria-hidden="true"
      focusable="false"
      className={iconClass(className, 'icon-md')}
    >
      <path d="M5 4h11l3 3v13H5z" />
      <path d="M8 4v5h7V4M8 20v-6h8v6" />
    </svg>
  );
}

export function PlusIcon({ className }: IconProps) {
  return (
    <svg
      {...baseProps}
      aria-hidden="true"
      focusable="false"
      className={iconClass(className, 'icon-md')}
    >
      <path d="M12 5v14M5 12h14" />
    </svg>
  );
}

export function FolderIcon({ className }: IconProps) {
  return (
    <svg
      {...baseProps}
      aria-hidden="true"
      focusable="false"
      className={iconClass(className, 'icon-md')}
    >
      <path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />
    </svg>
  );
}

export function ChevronIcon({ className }: IconProps) {
  return (
    <svg
      {...baseProps}
      aria-hidden="true"
      focusable="false"
      className={iconClass(className, 'icon-sm')}
    >
      <path d="M9 6l6 6-6 6" />
    </svg>
  );
}

export function MoreIcon({ className }: IconProps) {
  return (
    <svg
      {...baseProps}
      aria-hidden="true"
      focusable="false"
      className={iconClass(className, 'icon-sm')}
    >
      <circle cx="5" cy="12" r="1.25" fill="currentColor" stroke="none" />
      <circle cx="12" cy="12" r="1.25" fill="currentColor" stroke="none" />
      <circle cx="19" cy="12" r="1.25" fill="currentColor" stroke="none" />
    </svg>
  );
}
