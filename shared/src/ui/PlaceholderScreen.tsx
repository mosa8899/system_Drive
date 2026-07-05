import type { CSSProperties, ReactNode } from "react";

export interface PlaceholderScreenProps {
  message?: ReactNode;
  ariaLabel?: string;
}

const screenStyle: CSSProperties = {
  minHeight: "100vh",
  display: "grid",
  placeItems: "center",
  background: "#ffffff",
  color: "#0f172a",
  fontFamily: "system-ui, sans-serif",
};

const textStyle: CSSProperties = {
  fontSize: "clamp(1.5rem, 3vw, 2.5rem)",
  fontWeight: 700,
  letterSpacing: "0.04em",
};

export function PlaceholderScreen({
  message = "قريباً",
  ariaLabel = "Coming soon",
}: PlaceholderScreenProps) {
  return (
    <main style={screenStyle} aria-label={ariaLabel}>
      <div style={textStyle}>{message}</div>
    </main>
  );
}

