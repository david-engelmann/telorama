import type { Metadata } from "next";
import "./globals.css";

export const metadata: Metadata = {
  title: "telorama · verdict studio",
  description:
    "Interactive verdict viewer over one recorded run of the telorama investigation layer, rendered deterministically in light and dark themes.",
};

export default function RootLayout({
  children,
}: {
  children: React.ReactNode;
}) {
  return (
    <html lang="en">
      <body>{children}</body>
    </html>
  );
}
