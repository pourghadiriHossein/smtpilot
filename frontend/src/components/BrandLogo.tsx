interface BrandLogoProps {
  size?: "sm" | "md" | "lg";
  className?: string;
}

const SIZE_CLASSES: Record<NonNullable<BrandLogoProps["size"]>, string> = {
  sm: "w-9 h-9",
  md: "w-10 h-10",
  lg: "w-12 h-12"
};

export function BrandLogo({ size = "md", className = "" }: BrandLogoProps) {
  return (
    <div
      role="img"
      aria-label="smtpilot"
      title="smtpilot"
      className={`inline-flex items-center justify-center rounded-2xl bg-emerald-500/12 dark:bg-emerald-500/15 border border-emerald-500/30 text-emerald-600 dark:text-emerald-400 shadow-sm shrink-0 ${SIZE_CLASSES[size]} ${className}`}
    >
      <svg
        viewBox="0 0 36 36"
        fill="none"
        xmlns="http://www.w3.org/2000/svg"
        className="w-6 h-6"
      >
        {/* Subtle autopilot glide arc */}
        <path
          d="M5.5 24.5C9.5 27.5 16.5 27.5 22.5 23.5"
          stroke="currentColor"
          strokeWidth="1.75"
          strokeLinecap="round"
          strokeDasharray="2.5 3.5"
          opacity="0.55"
        />
        {/* Minimal forward message wing */}
        <path
          d="M7 16.5L28.5 8.5L21 26.5L16.5 19.5L7 16.5Z"
          stroke="currentColor"
          strokeWidth="2"
          strokeLinejoin="round"
        />
        <path
          d="M28.5 8.5L16.5 19.5"
          stroke="currentColor"
          strokeWidth="2"
          strokeLinecap="round"
        />
        {/* Autopilot beacon dot */}
        <circle cx="29" cy="24.5" r="2" fill="currentColor" />
      </svg>
    </div>
  );
}
