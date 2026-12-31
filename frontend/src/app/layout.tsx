import type { Metadata } from "next";
import "@/styles/globals.css";

export const metadata: Metadata = {
  title: "Numera Video Sub Finder",
  description: "Local hardcoded subtitle extraction with GPU acceleration.",
};

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html
      lang="en"
      data-theme="dark"
      data-surface="dark"
      data-palette="graphite"
      data-accent="crimson"
    >
      <body>{children}</body>
    </html>
  );
}
