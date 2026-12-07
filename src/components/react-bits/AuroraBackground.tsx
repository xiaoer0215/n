import type { ReactNode } from "react";

export interface AuroraBackgroundProps {
  className?: string;
  children?: ReactNode;
}

export function AuroraBackground({
  className = "",
  children,
}: AuroraBackgroundProps) {
  return (
    <div
      className={`relative flex h-full min-h-0 flex-1 flex-col overflow-hidden bg-[Canvas] [color-scheme:light] dark:[color-scheme:dark] ${className}`}
    >
      {children}
    </div>
  );
}

export default AuroraBackground;
